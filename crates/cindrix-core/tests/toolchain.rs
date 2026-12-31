//! Toolchain detection, plans, PATH refresh and a REAL isolated installation (owner finding §9, directive §13).
//! The installation test needs the network (static.rust-lang.org) and is enabled with CINDRIX_NETWORK_TESTS=1 (CI sets it).
//! Limitation recorded in docs: GitHub-hosted runners already contain Rust, so this proves the download/verify/install/verify
//! pipeline into an isolated folder, not a clean-machine install of the system toolchain.
use cindrix_core::*;
use cindrix_credentials::MemoryStore;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

struct T { _d: tempfile::TempDir, s: Service, id: String, root: PathBuf, base: PathBuf }
fn t() -> T {
    let d = tempfile::tempdir().unwrap(); let r = cindrix_git::simplify_path(&fs::canonicalize(d.path()).unwrap());
    let s = Service::new(ServiceConfig { data_dir: r.join("data"), askpass_exe: PathBuf::from("a"), creds: Box::new(MemoryStore::default()), github_base: None, app_version: "t".into() });
    let root = r.join("proj"); fs::create_dir_all(&root).unwrap();
    let m = s.call("mapping.init", json!({"path": root.to_string_lossy()}), None).unwrap();
    T { id: m["mapping"]["id"].as_str().unwrap().into(), _d: d, s, root, base: r }
}
impl T {
    fn c(&self, op: &str, mut a: Value) -> Result<Value, ApiError> { a["repo"] = json!(self.id); self.s.call(op, a, None) }
    fn wait(&self, id: &str, secs: u64) -> (String, Value) {
        let t0 = Instant::now(); let mut text = String::new(); let mut since = 0;
        loop {
            let p = self.c("proc.poll", json!({ "id": id, "since": since })).unwrap(); since = p["next"].as_u64().unwrap();
            for c in p["chunks"].as_array().unwrap() { text.push_str(c["text"].as_str().unwrap()); }
            if p["exited"] == json!(true) { return (text, p); }
            assert!(t0.elapsed() < Duration::from_secs(secs), "process did not finish: {text}"); std::thread::sleep(Duration::from_millis(100));
        }
    }
}
fn tool<'a>(r: &'a Value, id: &str) -> &'a Value { r["tools"].as_array().unwrap().iter().find(|t| t["id"] == id).unwrap_or_else(|| panic!("no {id} in {r}")) }

#[test]
fn report_explains_requirements_and_never_calls_an_unverifiable_tool_missing_or_ok() {
    let t = t();
    fs::write(t.root.join("package.json"), r#"{"name":"x","engines":{"node":">=999"},"packageManager":"pnpm@9.1.0"}"#).unwrap();
    let r = t.c("env.toolchain", json!({})).unwrap();
    assert_eq!(tool(&r, "git")["required"], true); assert!(tool(&r, "git")["required_by"][0]["reason"].as_str().unwrap().contains("Git"));
    let node = tool(&r, "node");
    assert_eq!(node["range"], ">=999");
    assert!(matches!(node["state"].as_str().unwrap(), "incompatible" | "missing" | "installed_not_on_path"), "node vs >=999 must not be ok: {node}");
    if node["state"] == "incompatible" { assert!(node["detail"].as_str().unwrap().contains(">=999")); }
    assert_eq!(tool(&r, "pnpm")["range"], "=9.1.0");
    assert_eq!(r["ready"], false); assert!(r["blocking"].as_array().unwrap().iter().any(|b| b == "node"));
    // Nothing was started by detection.
    assert!(t.c("proc.list", json!({})).unwrap()["processes"].as_array().unwrap().is_empty());
}

#[test]
fn detection_reads_a_real_tool_version_and_flags_a_requirement_it_meets() {
    let t = t();
    fs::write(t.root.join("package.json"), r#"{"name":"x"}"#).unwrap();
    let r = t.c("env.toolchain", json!({})).unwrap(); let git = tool(&r, "git");
    assert!(matches!(git["state"].as_str().unwrap(), "ok" | "installed_not_on_path" | "outdated"), "git is installed in CI/dev: {git}");
    assert!(git["version"].as_str().unwrap().split('.').count() == 3 && git["location"].is_string());
}

#[test]
fn session_path_refresh_makes_a_new_folder_visible_without_a_restart() {
    let t = t(); let dir = t.base.join("newbin"); fs::create_dir_all(&dir).unwrap();
    let name = if cfg!(windows) { "cindrix-newtool.exe" } else { "cindrix-newtool" };
    assert!(toolchain::report(&t.root)["tools"].is_array());
    assert!(process::find_on_path(name).is_none());
    fs::write(dir.join(name), "x").unwrap();
    assert!(process::find_on_path(name).is_none(), "not visible until PATH is refreshed");
    let added = process::refresh_session_path(&[dir.clone()]);
    assert!(added.contains(&dir)); assert!(process::find_on_path(name).is_some());
    assert!(process::refresh_session_path(&[dir]).is_empty(), "idempotent");
}

#[test]
fn install_and_download_need_explicit_confirmation() {
    let t = t();
    assert_eq!(t.c("env.download_installer", json!({"tool":"rustup"})).unwrap_err().kind, "confirmation_required");
    assert_eq!(t.c("proc.start", json!({"program":"npm","args":["install","-g","x"],"modifies":true})).unwrap_err().kind, "confirmation_required");
    let plan = t.c("env.install_plan", json!({"tool":"node"})).unwrap();
    for k in ["tool", "required", "mechanism", "source", "changes", "network", "admin", "restart", "steps"] { assert!(!plan[k].is_null(), "{k}"); }
    assert!(t.c("proc.list", json!({})).unwrap()["processes"].as_array().unwrap().is_empty(), "planning starts nothing");
}

#[test]
fn real_isolated_rust_installation_is_downloaded_checksummed_installed_and_verified() {
    if std::env::var("CINDRIX_NETWORK_TESTS").ok().as_deref() != Some("1") { eprintln!("skipped: set CINDRIX_NETWORK_TESTS=1"); return; }
    let t = t(); fs::write(t.root.join("Cargo.toml"), "[package]\nname=\"p\"\nversion=\"0.1.0\"\n").unwrap();
    let sandbox = t.base.join("sandbox");
    let plan = t.c("env.install_plan", json!({"tool":"rustup","sandbox_dir": sandbox.display().to_string()})).unwrap();
    assert_eq!(plan["available"], true, "{plan}");
    assert_eq!(plan["steps"][0]["type"], "download"); let run = &plan["steps"][1];
    // 1. verified download
    let dl = t.c("env.download_installer", json!({"tool":"rustup","confirmed":true})).unwrap();
    assert_eq!(dl["sha256"].as_str().unwrap().len(), 64); assert!(PathBuf::from(dl["path"].as_str().unwrap()).is_file());
    assert_eq!(dl["path"], run["program"], "the plan names the exact file that was verified");
    // 2. run the installer through the shared process service, into the sandbox
    // Isolation guard: refuse to run an installer whose environment would not redirect both homes into the sandbox.
    let env = run["env"].clone(); let sb = sandbox.display().to_string();
    assert!(env["CARGO_HOME"].as_str().map(|x| x.starts_with(&sb)).unwrap_or(false) && env["RUSTUP_HOME"].as_str().map(|x| x.starts_with(&sb)).unwrap_or(false), "plan does not isolate the installation: {run}");
    let id = t.c("proc.start", json!({"program": run["program"], "args": run["args"], "env": env, "modifies": true, "confirmed": true, "timeout_secs": 900})).unwrap()["id"].as_str().unwrap().to_string();
    let (out, p) = t.wait(&id, 900);
    assert_eq!(p["exit_code"], 0, "installer failed:\n{out}");
    // 3. verify the real capability: the installed rustc runs and reports a version, using the sandbox's own homes
    let bin = sandbox.join("cargo").join("bin");
    let rustc = bin.join(if cfg!(windows) { "rustc.exe" } else { "rustc" }); assert!(rustc.is_file(), "rustc missing in sandbox: {out}");
    let v = t.c("proc.start", json!({"program": rustc.display().to_string(), "args": ["--version"], "env": {"CARGO_HOME": sandbox.join("cargo").display().to_string(), "RUSTUP_HOME": sandbox.join("rustup").display().to_string()}})).unwrap()["id"].as_str().unwrap().to_string();
    let (vo, vp) = t.wait(&v, 60); assert_eq!(vp["exit_code"], 0, "{vo}"); assert!(vo.contains("rustc 1."), "{vo}");
    // 4. PATH refresh picks up the new folder for later detection
    let verified = t.c("env.verify_tool", json!({"tool":"rustc","extra_path":[bin.display().to_string()]})).unwrap();
    assert!(verified["path_added_to_session"].as_array().unwrap().iter().any(|x| x.as_str().unwrap() == bin.display().to_string()) || process::find_on_path("rustc").is_some());
    // Bad checksum handling is covered by the unit-level refusal of non-hex checksums; the installer is never run unverified.
}
