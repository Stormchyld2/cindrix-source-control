//! Service-level tests: the same operation surface the app and UI use, against real temp repositories.
mod common;
use cindrix_core::*;
use cindrix_credentials::MemoryStore;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

struct T { _d: tempfile::TempDir, data: PathBuf, work: PathBuf }
fn t() -> T { let d = tempfile::tempdir().unwrap(); let root = cindrix_git::simplify_path(&fs::canonicalize(d.path()).unwrap()); let data = root.join("data"); let work = root.join("work"); fs::create_dir_all(&work).unwrap(); T { _d: d, data, work } }
fn svc(t: &T, gh: Option<&str>) -> Service {
    Service::new(ServiceConfig { data_dir: t.data.clone(), askpass_exe: PathBuf::from("askpass"), creds: Box::new(MemoryStore::default()),
        github_base: gh.map(|b| (b.to_string(), b.to_string())), app_version: "test".into() })
}
fn ok(s: &Service, op: &str, a: Value) -> Value { s.call(op, a, None).unwrap_or_else(|e| panic!("{op} failed: {e:?}")) }
fn err(s: &Service, op: &str, a: Value) -> ApiError { s.call(op, a, None).unwrap_err() }
fn ident(p: &Path) { for (k, v) in [("user.name", "T"), ("user.email", "t@example.invalid"), ("commit.gpgsign", "false")] { assert!(std::process::Command::new("git").args(["-C"]).arg(p).args(["config", k, v]).status().unwrap().success()); } }

#[test]
fn full_local_workflow_through_the_service_and_restart_persistence() {
    let t = t(); let s = svc(&t, None);
    let dir = t.work.join("proj");
    let m = ok(&s, "mapping.init", json!({ "path": dir.to_string_lossy() }));
    let id = m["mapping"]["id"].as_str().unwrap().to_string();
    ident(&dir);
    fs::write(dir.join("a.txt"), "hello\n").unwrap(); fs::write(dir.join("b.txt"), "other\n").unwrap();
    let st = ok(&s, "repo.status", json!({ "repo": id }));
    assert_eq!(st["changes"].as_array().unwrap().len(), 2); assert_eq!(st["branch"], "main");
    assert_eq!(err(&s, "repo.commit", json!({ "repo": id, "message": "x" })).kind, "nothing_staged");
    ok(&s, "repo.stage", json!({ "repo": id, "paths": ["a.txt"] }));
    let c = ok(&s, "repo.commit", json!({ "repo": id, "message": "first" }));
    assert_eq!(c["subject"], "first");
    let st = ok(&s, "repo.status", json!({ "repo": id }));
    assert_eq!(st["changes"].as_array().unwrap().len(), 1, "b.txt stays uncommitted");
    // listing shows live state
    let l = ok(&s, "mapping.list", json!({}));
    let m0 = &l["mappings"][0];
    assert_eq!(m0["branch"], "main"); assert_eq!(m0["changes"], 1); assert_eq!(m0["counts_stale"], true); assert_eq!(m0["last_commit"]["subject"], "first");
    // duplicate mapping refused, forgetting keeps files
    assert_eq!(err(&s, "mapping.open_local", json!({ "path": dir.to_string_lossy() })).kind, "store");
    ok(&s, "mapping.set_active", json!({ "id": id }));
    // restart: new service over same data dir
    let s2 = svc(&t, None);
    let l2 = ok(&s2, "mapping.list", json!({}));
    assert_eq!(l2["active"], id); assert_eq!(l2["mappings"][0]["display_name"], "proj");
    ok(&s2, "mapping.remove", json!({ "id": id }));
    assert!(dir.join("a.txt").exists() && dir.join(".git").exists(), "forget never deletes local files");
    // settings file contains no secrets
    assert!(!fs::read_to_string(t.data.join("settings.json")).unwrap().to_lowercase().contains("ghp_"));
}

#[test]
fn clone_open_and_no_automatic_publication() {
    let t = t(); let s = svc(&t, None);
    let bare = t.work.join("o.git");
    let o = std::process::Command::new("git").args(["init", "--bare", "--initial-branch=main"]).arg(&bare).output().unwrap();
    assert!(o.status.success(), "git init --bare failed: {} / {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    let dest = t.work.join("clone");
    let m = ok(&s, "mapping.clone", json!({ "url": bare.to_string_lossy(), "dest": dest.to_string_lossy() }));
    let id = m["mapping"]["id"].as_str().unwrap();
    ident(&dest);
    fs::write(dest.join("f"), "1").unwrap();
    ok(&s, "repo.stage", json!({ "repo": id, "all": true }));
    ok(&s, "repo.commit", json!({ "repo": id, "message": "local" }));
    let out = std::process::Command::new("git").args(["-C"]).arg(&bare).args(["rev-list", "--all", "--count"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "0", "commit must not publish");
    ok(&s, "repo.push", json!({ "repo": id, "set_upstream": true }));
    let out = std::process::Command::new("git").args(["-C"]).arg(&bare).args(["rev-list", "--all", "--count"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "1");
    // cloning into a non-empty folder refuses and keeps files
    let e = err(&s, "mapping.clone", json!({ "url": bare.to_string_lossy(), "dest": dest.to_string_lossy() }));
    assert_eq!(e.kind, "destination_not_empty");
    assert_eq!(err(&s, "repo.status", json!({ "path": t.work.join("nope").to_string_lossy() })).kind, "not_a_repository");
}

#[test]
fn destructive_ops_require_confirmation_through_the_service() {
    let t = t(); let s = svc(&t, None);
    let dir = t.work.join("p"); let m = ok(&s, "mapping.init", json!({ "path": dir.to_string_lossy() })); let id = m["mapping"]["id"].as_str().unwrap().to_string();
    ident(&dir); fs::write(dir.join("a"), "1\n").unwrap();
    ok(&s, "repo.stage", json!({ "repo": id, "all": true })); ok(&s, "repo.commit", json!({ "repo": id, "message": "c" }));
    fs::write(dir.join("a"), "2\n").unwrap();
    assert_eq!(err(&s, "repo.discard", json!({ "repo": id, "paths": ["a"] })).kind, "confirmation_required");
    assert_eq!(fs::read_to_string(dir.join("a")).unwrap(), "2\n");
    assert_eq!(err(&s, "repo.delete_branch", json!({ "repo": id, "name": "main" })).kind, "confirmation_required");
    assert_eq!(err(&s, "repo.set_remote_url", json!({ "repo": id, "name": "origin", "url": "https://github.com/a/b" })).kind, "confirmation_required");
    assert_eq!(err(&s, "releases.create", json!({ "repo": id, "tag_name": "v1" })).kind, "no_github_remote");
    assert_eq!(err(&s, "bogus.op", json!({})).kind, "invalid");
}

#[test]
fn github_connect_stale_cache_disconnect_and_secret_handling() {
    let t = t();
    let srv = common::serve(|r, base| match r.path.as_str() {
        "/user" => { let (c, mut h, b) = common::j(json!({"login":"me","id":1,"name":"Me","avatar_url":null})); h.push(("X-OAuth-Scopes".into(), "repo, workflow".into())); (c, h, b) }
        p if p.starts_with("/user/repos") => { let _ = base; common::j(json!([{"id":1,"name":"priv","full_name":"me/priv","private":true,"is_template":false,"default_branch":"main","html_url":"u","clone_url":"c","description":null,"pushed_at":null,"owner":{"login":"me"},"permissions":{"push":true}}])) }
        _ => (404, vec![], b"{}".to_vec()),
    });
    let s = svc(&t, Some(&srv.base));
    assert_eq!(ok(&s, "github.status", json!({}))["state"], "disconnected");
    // Not connected: listing degrades to (empty) stale cache with a typed reason rather than failing.
    let r = ok(&s, "remote_repos.list", json!({ "refresh": true }));
    assert_eq!(r["stale"], true); assert_eq!(r["error"]["kind"], "not_connected");
    let st = ok(&s, "github.connect", json!({ "token": "ghp_SECRETVALUE1234" }));
    assert_eq!(st["state"], "connected"); assert_eq!(st["account"]["login"], "me");
    let r = ok(&s, "remote_repos.list", json!({ "refresh": true }));
    assert_eq!(r["stale"], false); assert_eq!(r["repos"][0]["private"], true);
    // nothing secret on disk or in any returned value
    let disk = fs::read_to_string(t.data.join("settings.json")).unwrap();
    assert!(!disk.contains("SECRETVALUE"), "token must never be written to JSON");
    assert!(!st.to_string().contains("SECRETVALUE"));
    // server goes away: cached repositories are returned and clearly marked stale
    drop(srv);
    let s2 = Service::new(ServiceConfig { data_dir: t.data.clone(), askpass_exe: PathBuf::from("a"), creds: Box::new(MemoryStore::default()), github_base: Some(("http://127.0.0.1:9".into(), "http://127.0.0.1:9".into())), app_version: "t".into() });
    let r = ok(&s2, "remote_repos.list", json!({ "refresh": true }));
    assert_eq!(r["stale"], true); assert_eq!(r["repos"][0]["full_name"], "me/priv");
    let d = ok(&s, "github.disconnect", json!({}));
    assert_eq!(d["connected"], false);
    assert_eq!(ok(&s, "github.status", json!({}))["state"], "disconnected");
}

/// Donor defect 7: the donor exposed an arbitrary-command "integrated terminal". The spec forbids it.
#[test]
fn donor_regression_no_arbitrary_command_operation_exists() {
    let t = t(); let s = svc(&t, None);
    for op in ["terminal.run", "run_project_terminal_command", "exec", "shell"] {
        let e = err(&s, op, json!({ "command": "echo pwned" }));
        assert!(e.message.contains("unknown operation"), "{op}: {e:?}");
    }
    for op in ["repo.run", "repo.raw", "git.raw", "repo.terminal"] {
        assert!(s.call(op, json!({ "command": "echo pwned" }), None).is_err(), "{op} must not succeed");
    }
}
