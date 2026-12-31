//! Environment detection and declarative tasks (directive §9, §10). Real files; detection never executes anything.
use cindrix_core::*;
use cindrix_credentials::MemoryStore;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

struct T { _d: tempfile::TempDir, s: Service, id: String, root: PathBuf }
fn t() -> T {
    let d = tempfile::tempdir().unwrap(); let r = cindrix_git::simplify_path(&fs::canonicalize(d.path()).unwrap());
    let s = Service::new(ServiceConfig { data_dir: r.join("data"), askpass_exe: PathBuf::from("a"), creds: Box::new(MemoryStore::default()), github_base: None, app_version: "t".into() });
    let root = r.join("proj"); fs::create_dir_all(&root).unwrap();
    let m = s.call("mapping.init", json!({"path": root.to_string_lossy()}), None).unwrap();
    T { id: m["mapping"]["id"].as_str().unwrap().into(), _d: d, s, root }
}
impl T { fn c(&self, op: &str, mut a: Value) -> Result<Value, ApiError> { a["repo"] = json!(self.id); self.s.call(op, a, None) } }

#[test]
fn detects_node_rust_and_python_projects_without_running_anything() {
    let t = t();
    fs::write(t.root.join("package.json"), r#"{"name":"web","packageManager":"pnpm@9.1.0","scripts":{"test":"vitest run","build":"vite build"},"dependencies":{"svelte":"^5.0.0"},"devDependencies":{"vite":"^8.0.0"}}"#).unwrap();
    fs::write(t.root.join("pnpm-lock.yaml"), "lockfileVersion: '9.0'\n\nimporters:\n\n  .:\n    dependencies:\n      svelte:\n        specifier: ^5.0.0\n        version: 5.1.2\n    devDependencies:\n      vite:\n        specifier: ^8.0.0\n        version: 8.0.3(@types/node@22.0.0)\n\npackages:\n  foo@1:\n    resolution: {}\n").unwrap();
    fs::create_dir_all(t.root.join("node_modules/svelte")).unwrap(); fs::write(t.root.join("node_modules/svelte/package.json"), r#"{"version":"5.1.2"}"#).unwrap();
    fs::create_dir_all(t.root.join("src-tauri")).unwrap();
    fs::write(t.root.join("src-tauri/Cargo.toml"), "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nserde = { version = \"1\", features = [\"derive\"] }\nanyhow = \"1\"\n\n[dev-dependencies]\ntempfile = \"3\"\n").unwrap();
    fs::write(t.root.join("src-tauri/Cargo.lock"), "[[package]]\nname = \"serde\"\nversion = \"1.0.200\"\n\n[[package]]\nname = \"anyhow\"\nversion = \"1.0.80\"\n").unwrap();
    fs::write(t.root.join("src-tauri/tauri.conf.json"), "{}").unwrap();
    fs::create_dir_all(t.root.join("tools")).unwrap(); fs::write(t.root.join("tools/requirements.txt"), "requests==2.31.0\npytest>=7\n# c\n").unwrap();
    fs::create_dir_all(t.root.join("node_modules/ignored")).unwrap(); fs::write(t.root.join("node_modules/ignored/package.json"), "{}").unwrap();
    let r = t.c("env.scan", json!({})).unwrap(); let ps = r["projects"].as_array().unwrap();
    assert_eq!(ps.len(), 3, "{ps:?}"); let root = &ps[0]; assert_eq!(root["dir"], json!("")); assert_eq!(root["node"]["package_manager"], json!("pnpm"));
    let svelte = root["node"]["deps"].as_array().unwrap().iter().find(|d| d["name"] == "svelte").unwrap(); assert_eq!(svelte["locked"], json!("5.1.2")); assert_eq!(svelte["installed"], json!("5.1.2"));
    let vite = root["node"]["deps"].as_array().unwrap().iter().find(|d| d["name"] == "vite").unwrap(); assert_eq!(vite["locked"], json!("8.0.3")); assert_eq!(vite["installed"], Value::Null, "declared and locked but not installed");
    assert_eq!(root["node"]["scripts"].as_array().unwrap().len(), 2);
    let rust = ps.iter().find(|p| p["dir"] == "src-tauri").unwrap(); assert_eq!(rust["tauri"], json!(true)); let deps = rust["rust"]["deps"].as_array().unwrap();
    assert!(deps.iter().any(|d| d["name"] == "serde" && d["range"] == "1" && d["locked"] == "1.0.200") && deps.iter().any(|d| d["name"] == "tempfile" && d["dev"] == true), "{deps:?}");
    let py = ps.iter().find(|p| p["dir"] == "tools").unwrap(); assert!(py["python"]["pytest"] == json!(true));
}
#[test]
fn a_broken_manifest_is_reported_not_fatal() {
    let t = t(); fs::write(t.root.join("package.json"), "{ not json").unwrap();
    let r = t.c("env.scan", json!({})).unwrap(); assert!(r["projects"][0]["node"]["error"].as_str().unwrap().contains("package.json"));
}
#[test]
fn check_tools_reports_git_and_missing_tools_with_a_fix() {
    let t = t(); fs::write(t.root.join("Cargo.toml"), "[package]\nname=\"x\"\n").unwrap();
    let r = t.c("env.check_tools", json!({})).unwrap(); let tools = r["tools"].as_array().unwrap();
    let git = tools.iter().find(|x| x["id"] == "git").unwrap(); assert_eq!(git["found"], json!(true), "{git:?}"); assert!(git["version"].as_str().unwrap().contains("git version"));
    assert!(tools.iter().any(|x| x["id"] == "cargo"));
}
#[test]
fn tasks_and_sequences_round_trip_and_are_validated() {
    let t = t();
    assert_eq!(t.c("tasks.get", json!({})).unwrap()["tasks"], json!([]));
    let tasks = json!([{ "id": "tc", "name": "Type check", "program": "pnpm", "args": ["check"] }, { "id": "ts", "name": "Tests", "command": "pnpm test", "shell": "powershell", "cwd": "src-tauri" }]);
    let seqs = json!([{ "id": "rel", "name": "Pre-release validation", "steps": ["tc", "ts"], "stop_on_failure": true }]);
    t.c("tasks.set", json!({ "tasks": tasks, "sequences": seqs })).unwrap(); let got = t.c("tasks.get", json!({})).unwrap(); assert_eq!(got["tasks"], tasks); assert_eq!(got["sequences"], seqs);
    for (bad, why) in [(json!([{ "id": "a b", "name": "x", "command": "c" }]), "id"), (json!([{ "id": "a", "name": "", "command": "c" }]), "name"), (json!([{ "id": "a", "name": "x" }]), "nothing to run"), (json!([{ "id": "a", "name": "x", "command": "c", "cwd": "../out" }]), "outside"), (json!([{ "id": "a", "name": "x", "command": "c" }, { "id": "a", "name": "y", "command": "c" }]), "share")] {
        let e = t.c("tasks.set", json!({ "tasks": bad, "sequences": [] })).unwrap_err(); assert_eq!(e.kind, "invalid", "{why}: {e:?}");
    }
    assert_eq!(t.c("tasks.set", json!({ "tasks": tasks, "sequences": [{ "name": "s", "steps": ["missing"] }] })).unwrap_err().kind, "invalid");
}

/// Owner finding §8 against a real Cargo workspace plus a pnpm project (this repository's own layout, reproduced in a temp dir).
#[test]
fn deps_graph_handles_workspace_lockfiles_pnpm_and_lazy_children() {
    let t = t();
    fs::write(t.root.join("Cargo.toml"), "[workspace]\nmembers=[\"crates/*\"]\n").unwrap();
    fs::create_dir_all(t.root.join("crates/one")).unwrap(); fs::create_dir_all(t.root.join("crates/two")).unwrap();
    fs::write(t.root.join("crates/one/Cargo.toml"), "[package]\nname=\"one\"\nversion=\"0.1.0\"\n[dependencies]\nthiserror=\"2\"\n").unwrap();
    fs::write(t.root.join("crates/two/Cargo.toml"), "[package]\nname=\"two\"\nversion=\"0.1.0\"\n[dependencies]\nthiserror=\"1\"\n").unwrap();
    fs::write(t.root.join("Cargo.lock"), "version = 4\n[[package]]\nname=\"one\"\nversion=\"0.1.0\"\ndependencies=[\"thiserror 2.0.1\"]\n[[package]]\nname=\"two\"\nversion=\"0.1.0\"\ndependencies=[\"thiserror 1.0.69\"]\n[[package]]\nname=\"thiserror\"\nversion=\"1.0.69\"\nsource=\"registry+https://github.com/rust-lang/crates.io-index\"\n[[package]]\nname=\"thiserror\"\nversion=\"2.0.1\"\nsource=\"registry+https://github.com/rust-lang/crates.io-index\"\n").unwrap();
    fs::write(t.root.join("package.json"), r#"{"name":"web","dependencies":{"svelte":"^5.0.0"},"devDependencies":{"vite":"^8.0.0"}}"#).unwrap();
    fs::write(t.root.join("pnpm-lock.yaml"), "lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n      svelte:\n        specifier: ^5.0.0\n        version: 5.1.2\n    devDependencies:\n      vite:\n        specifier: ^8.0.0\n        version: 8.0.1(@types/node@20.0.0)\nsnapshots:\n  svelte@5.1.2:\n    dependencies:\n      acorn: 8.1.0\n  acorn@8.1.0: {}\n  vite@8.0.1(@types/node@20.0.0): {}\n").unwrap();
    let r = t.c("env.deps", json!({})).unwrap();
    let ws = &r["cargo"]["workspaces"][0];
    assert_eq!(ws["kind"], "workspace"); assert_eq!(ws["lockfile"], "Cargo.lock"); assert_eq!(ws["packages"].as_array().unwrap().len(), 2);
    for p in ws["packages"].as_array().unwrap() { assert_eq!(p["in_lock"], true, "no member-level lockfile is demanded"); }
    let one = ws["packages"].as_array().unwrap().iter().find(|p| p["name"] == "one").unwrap();
    assert_eq!(one["deps"][0]["resolved"], "2.0.1"); assert_eq!(one["deps"][0]["compat"], "compatible");
    let node = &r["node"]["projects"][0]; let d = |n: &str| node["deps"].as_array().unwrap().iter().find(|x| x["name"] == n).unwrap().clone();
    assert_eq!(d("svelte")["resolved"], "5.1.2"); assert_eq!(d("vite")["resolved"], "8.0.1"); assert_eq!(d("vite")["kind"], "dev"); assert_eq!(d("svelte")["presence"], "not_installed");
    let k = t.c("env.deps_children", json!({"kind":"node","dir":".","id":"svelte@5.1.2"})).unwrap(); assert_eq!(k["children"][0]["name"], "acorn");
    assert_eq!(t.c("env.deps_children", json!({"kind":"cargo","dir":"..","id":"x 1"})).unwrap_err().kind, "invalid");
}
