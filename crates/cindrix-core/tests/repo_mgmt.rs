//! Repository management (directive §5): unified creation, visibility change and branch rename, against a stateful local
//! mock of GitHub's REST shapes plus real Git. These prove request shapes, confirmation gates and local safety; they do not
//! replace verification against real GitHub (see docs/ACCEPTANCE-MATRIX.md).
mod common;
use cindrix_core::*;
use cindrix_credentials::MemoryStore;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

type Repos = Arc<Mutex<HashMap<String, bool>>>; // name -> private
fn repo_json(n: &str, private: bool) -> Value { json!({"id":1,"name":n,"full_name":format!("me/{n}"),"private":private,"is_template":false,"default_branch":"main","html_url":format!("https://github.com/me/{n}"),"clone_url":format!("https://github.com/me/{n}.git"),"description":null,"pushed_at":null,"owner":{"login":"me"},"permissions":{"push":true,"admin":true}}) }

struct E { patched: Arc<Mutex<bool>>, _d: tempfile::TempDir, data: PathBuf, work: PathBuf, srv: common::Server, repos: Repos, log: Arc<Mutex<Vec<String>>>, lie: Arc<Mutex<bool>> }
fn env() -> E {
    let d = tempfile::tempdir().unwrap(); let root = cindrix_git::simplify_path(&fs::canonicalize(d.path()).unwrap());
    let (data, work) = (root.join("data"), root.join("work")); fs::create_dir_all(&work).unwrap();
    let patched = Arc::new(Mutex::new(false)); let p2 = patched.clone(); let repos: Repos = Default::default(); let log = Arc::new(Mutex::new(vec![])); let lie = Arc::new(Mutex::new(false));
    let (r2, l2, lie2) = (repos.clone(), log.clone(), lie.clone());
    let srv = common::serve(move |r, _| {
        l2.lock().unwrap().push(format!("{} {} {}", r.method, r.path, String::from_utf8_lossy(&r.body)));
        let body: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
        match (r.method.as_str(), r.path.as_str()) {
            ("GET", "/user") => common::j(json!({"login":"me","id":1,"name":"Me","avatar_url":null})),
            ("POST", "/user/repos") => { let n = body["name"].as_str().unwrap().to_string(); let p = body["private"].as_bool().unwrap(); r2.lock().unwrap().insert(n.clone(), p); let mut v = repo_json(&n, p); if *lie2.lock().unwrap() { v["private"] = json!(!p); *p2.lock().unwrap() = true; } common::j(v) }
            ("PATCH", p) if p.starts_with("/repos/me/") => { let n = p.trim_start_matches("/repos/me/").to_string(); if let Some(pr) = body["private"].as_bool() { r2.lock().unwrap().insert(n.clone(), pr); *p2.lock().unwrap() = true; } common::j(repo_json(&n, r2.lock().unwrap()[&n])) }
            ("GET", p) if p.starts_with("/repos/me/") => { let n = p.trim_start_matches("/repos/me/").to_string(); match r2.lock().unwrap().get(&n).copied() { Some(pr) => { let mut v = repo_json(&n, pr); if *lie2.lock().unwrap() && (*p2.lock().unwrap() || r.path.is_empty()) { v["private"] = json!(!pr); } common::j(v) } None => (404, vec![], br#"{"message":"Not Found"}"#.to_vec()) } }
            ("POST", p) if p.ends_with("/rename") => common::j(json!({"name": body["new_name"]})),
            _ => (404, vec![], br#"{"message":"Not Found"}"#.to_vec()),
        }
    });
    E { patched, _d: d, data, work, srv, repos, log, lie }
}
fn svc(e: &E) -> Service {
    let s = Service::new(ServiceConfig { data_dir: e.data.clone(), askpass_exe: PathBuf::from("askpass"), creds: Box::new(MemoryStore::default()), github_base: Some((e.srv.base.clone(), e.srv.base.clone())), app_version: "t".into() });
    s.call("github.connect", json!({"token":"github_pat_x"}), None).unwrap(); s
}
fn git(p: &std::path::Path, a: &[&str]) -> String { String::from_utf8(std::process::Command::new("git").arg("-C").arg(p).args(a).output().unwrap().stdout).unwrap().trim().to_string() }

#[test]
fn local_only_creation_makes_a_real_repo_with_readme_and_commit_and_no_network() {
    let e = env(); let s = svc(&e); e.log.lock().unwrap().clear();
    s.call("settings.update", json!({"preferences": {"git_user_name":"T","git_user_email":"t@example.invalid"}}), None).unwrap();
    let r = s.call("repo_mgmt.create", json!({"mode":"local","name":"alpha","description":"Tabletop notes","parent_path": e.work.to_string_lossy(), "readme": true, "gitignore":"Node", "branch":"trunk"}), None).unwrap();
    let p = e.work.join("alpha");
    assert!(p.join(".git").exists() && p.join("README.md").exists() && p.join(".gitignore").exists());
    assert_eq!(git(&p, &["rev-parse", "--abbrev-ref", "HEAD"]), "trunk"); assert_eq!(git(&p, &["log", "--format=%s"]), "Initial commit");
    assert_eq!(git(&p, &["remote"]), "", "no remote for a local-only repository");
    assert!(r["mapping"]["mapping"]["id"].is_string());
    assert!(e.log.lock().unwrap().is_empty(), "local-only creation must not contact GitHub: {:?}", e.log.lock().unwrap());
    // refuses an existing non-empty destination and changes nothing
    let err = s.call("repo_mgmt.create", json!({"mode":"local","name":"alpha","parent_path": e.work.to_string_lossy()}), None).unwrap_err();
    assert_eq!(err.kind, "destination_not_empty");
    // invalid names are rejected before anything happens
    for bad in ["", "a b", "../x", ".hidden", "x.git"] { assert_eq!(s.call("repo_mgmt.create", json!({"mode":"local","name":bad,"parent_path": e.work.to_string_lossy()}), None).unwrap_err().kind, "invalid"); }
}

#[test]
fn combined_creation_links_origin_private_by_default_and_never_pushes_unless_asked() {
    let e = env(); let s = svc(&e);
    s.call("settings.update", json!({"preferences": {"git_user_name":"T","git_user_email":"t@example.invalid"}}), None).unwrap();
    let r = s.call("repo_mgmt.create", json!({"mode":"both","name":"beta","parent_path": e.work.to_string_lossy(), "readme": true}), None).unwrap();
    assert_eq!(e.repos.lock().unwrap()["beta"], true, "private is the default");
    let p = e.work.join("beta");
    assert_eq!(git(&p, &["remote", "get-url", "origin"]), "https://github.com/me/beta.git");
    let posts: Vec<String> = e.log.lock().unwrap().iter().filter(|l| l.starts_with("POST /user/repos")).cloned().collect();
    assert!(posts[0].contains("\"auto_init\":false"), "combined creation keeps the remote empty so local history is the only history: {}", posts[0]);
    assert!(r["steps"].as_array().unwrap().iter().any(|x| x.as_str().unwrap().contains("Nothing has been pushed")));
    assert_eq!(r["repo"]["private"], true);
}

#[test]
fn github_only_can_initialize_on_github_and_mismatched_visibility_is_reported() {
    let e = env(); let s = svc(&e);
    s.call("repo_mgmt.create", json!({"mode":"github","name":"gamma","private":false,"readme":true,"gitignore":"Rust","license":"mit"}), None).unwrap();
    let post = e.log.lock().unwrap().iter().find(|l| l.starts_with("POST /user/repos")).cloned().unwrap();
    for k in ["\"auto_init\":true", "\"gitignore_template\":\"Rust\"", "\"license_template\":\"mit\"", "\"private\":false"] { assert!(post.contains(k), "{k} in {post}"); }
    assert!(!e.work.join("gamma").exists(), "GitHub-only creates no local folder");
    *e.lie.lock().unwrap() = true;
    let err = s.call("repo_mgmt.create", json!({"mode":"github","name":"delta"}), None).unwrap_err();
    assert_eq!(err.kind, "verification_failed", "{err:?}");
}

#[test]
fn visibility_change_needs_confirmation_is_read_back_and_explains_consequences() {
    let e = env(); let s = svc(&e);
    s.call("repo_mgmt.create", json!({"mode":"github","name":"vis","private":false}), None).unwrap();
    let cur = s.call("remote_repos.visibility", json!({"owner":"me","name":"vis"}), None).unwrap(); assert_eq!(cur["private"], false);
    assert_eq!(s.call("remote_repos.set_visibility", json!({"owner":"me","name":"vis","private":true}), None).unwrap_err().kind, "confirmation_required");
    assert_eq!(e.repos.lock().unwrap()["vis"], false, "nothing changed without confirmation");
    let r = s.call("remote_repos.set_visibility", json!({"owner":"me","name":"vis","private":true,"confirmed":true}), None).unwrap();
    assert_eq!(r["verified"], true); assert_eq!(r["private"], true); assert!(r["note"].as_str().unwrap().contains("does not undo"));
    let same = s.call("remote_repos.set_visibility", json!({"owner":"me","name":"vis","private":true,"confirmed":true}), None).unwrap(); assert_eq!(same["changed"], false);
    *e.patched.lock().unwrap() = false; *e.lie.lock().unwrap() = true;
    assert_eq!(s.call("remote_repos.set_visibility", json!({"owner":"me","name":"vis","private":false,"confirmed":true}), None).unwrap_err().kind, "verification_failed");
}

#[test]
fn branch_rename_is_local_first_and_remote_rename_is_a_separate_confirmed_step() {
    let e = env(); let s = svc(&e);
    s.call("settings.update", json!({"preferences": {"git_user_name":"T","git_user_email":"t@example.invalid"}}), None).unwrap();
    s.call("repo_mgmt.create", json!({"mode":"both","name":"ren","parent_path": e.work.to_string_lossy(), "readme": true}), None).unwrap();
    let p = e.work.join("ren"); let id = s.call("mapping.list", json!({}), None).unwrap()["mappings"][0]["id"].as_str().unwrap().to_string();
    e.log.lock().unwrap().clear();
    s.call("repo.rename_branch", json!({"repo": id, "old":"main", "new":"trunk"}), None).unwrap();
    assert_eq!(git(&p, &["rev-parse", "--abbrev-ref", "HEAD"]), "trunk");
    assert!(e.log.lock().unwrap().is_empty(), "a local rename never contacts GitHub");
    assert_eq!(s.call("repo.rename_branch_remote", json!({"repo": id, "old":"main", "new":"trunk"}), None).unwrap_err().kind, "confirmation_required");
    assert!(e.log.lock().unwrap().is_empty());
}

/// Owner finding (§4.1): a repository cloned into a custom-named folder must be associated with its remote by the
/// remote URL, and a stored mapping with no/stale identity is reconciled from the live remote on listing.
#[test]
fn custom_named_folder_is_reconciled_to_remote_identity() {
    let e = env(); let s = svc(&e);
    let a = e.work.join("totally-different-name");
    fs::create_dir_all(&a).unwrap();
    git(&a, &["init", "-q", "-b", "main"]);
    git(&a, &["remote", "add", "origin", "https://github.com/me/Template-Made.git"]);
    let b = e.work.join("second-copy");
    fs::create_dir_all(&b).unwrap();
    git(&b, &["init", "-q", "-b", "main"]);
    git(&b, &["remote", "add", "origin", "git@github.com:me/Template-Made.git"]);
    for p in [&a, &b] { s.call("mapping.open_local", json!({"path": p.display().to_string()}), None).unwrap(); }
    // Simulate an older mapping that lost its identity.
    let sf = e.data.join("settings.json");
    let mut v: Value = serde_json::from_slice(&fs::read(&sf).unwrap()).unwrap();
    for m in v["mappings"].as_array_mut().unwrap() { m["remote_full_name"] = Value::Null; }
    fs::write(&sf, serde_json::to_vec(&v).unwrap()).unwrap();
    let svc2 = Service::new(ServiceConfig { data_dir: e.data.clone(), askpass_exe: PathBuf::from("askpass"), creds: Box::new(MemoryStore::default()), github_base: Some((e.srv.base.clone(), e.srv.base.clone())), app_version: "t".into() });
    let l = svc2.call("mapping.list", json!({}), None).unwrap();
    let ms = l["mappings"].as_array().unwrap();
    assert_eq!(ms.len(), 2, "both workspaces are kept");
    for m in ms { assert_eq!(m["remote_full_name"], json!("me/Template-Made")); }
    // Persisted: a fresh service reads the reconciled identity without relisting.
    let again: Value = serde_json::from_slice(&fs::read(&sf).unwrap()).unwrap();
    assert!(again["mappings"].as_array().unwrap().iter().all(|m| m["remote_full_name"] == json!("me/Template-Made")));
}
