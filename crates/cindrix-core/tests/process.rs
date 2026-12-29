//! Shared process service (directive §11): capture, exit codes, masking, cancellation, confirmation gate, confinement. Real child processes.
use cindrix_core::*;
use cindrix_credentials::MemoryStore;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

struct T { _d: tempfile::TempDir, s: Service, id: String }
fn t() -> T {
    let d = tempfile::tempdir().unwrap(); let r = cindrix_git::simplify_path(&std::fs::canonicalize(d.path()).unwrap());
    let s = Service::new(ServiceConfig { data_dir: r.join("data"), askpass_exe: PathBuf::from("a"), creds: Box::new(MemoryStore::default()), github_base: None, app_version: "t".into() });
    let root = r.join("proj"); std::fs::create_dir_all(root.join("sub")).unwrap();
    let m = s.call("mapping.init", json!({"path": root.to_string_lossy()}), None).unwrap();
    T { id: m["mapping"]["id"].as_str().unwrap().into(), _d: d, s }
}
impl T {
    fn c(&self, op: &str, mut a: Value) -> Result<Value, ApiError> { a["repo"] = json!(self.id); self.s.call(op, a, None) }
    fn run(&self, cmd: &str) -> String { self.c("proc.start", json!({ "shell": SH, "command": cmd })).unwrap()["id"].as_str().unwrap().into() }
    fn wait(&self, id: &str) -> (String, Value) {
        let t0 = Instant::now(); let mut text = String::new(); let mut since = 0;
        loop {
            let p = self.c("proc.poll", json!({ "id": id, "since": since })).unwrap(); since = p["next"].as_u64().unwrap();
            for c in p["chunks"].as_array().unwrap() { text.push_str(c["text"].as_str().unwrap()); }
            if p["exited"] == json!(true) { return (text, p); }
            assert!(t0.elapsed() < Duration::from_secs(20), "process did not finish: {text}"); std::thread::sleep(Duration::from_millis(40));
        }
    }
}
#[cfg(windows)] const SH: &str = "cmd";
#[cfg(not(windows))] const SH: &str = "sh";

#[test]
fn captures_output_and_exit_code() {
    let t = t(); let id = t.run("echo hello && echo oops 1>&2 && exit 3"); let (text, p) = t.wait(&id);
    assert!(text.contains("hello") && text.contains("oops"), "{text}"); assert_eq!(p["exit_code"], json!(3)); assert_eq!(p["running"], json!(false));
    let list = t.c("proc.list", json!({})).unwrap(); assert_eq!(list["processes"][0]["exit_code"], json!(3));
}
#[test]
fn credentials_in_output_are_hidden() {
    let t = t(); let tok = format!("ghp_{}", "A1b2C3d4E5".repeat(4));
    #[cfg(windows)] let cmd = format!("echo {tok} && echo MY_API_TOKEN=supersecretvalue && echo Authorization: Bearer abcdef123456");
    #[cfg(not(windows))] let cmd = format!("echo {tok}; echo MY_API_TOKEN=supersecretvalue; echo 'Authorization: Bearer abcdef123456'");
    let (text, _) = t.wait(&t.run(&cmd));
    assert!(!text.contains(&tok) && !text.contains("supersecretvalue") && !text.contains("abcdef123456"), "{text}"); assert!(text.contains("[hidden"), "{text}");
}
#[test]
fn cancel_ends_a_long_running_process() {
    let t = t();
    #[cfg(windows)] let cmd = "ping -n 30 127.0.0.1"; #[cfg(not(windows))] let cmd = "sleep 30";
    let id = t.run(cmd); std::thread::sleep(Duration::from_millis(300));
    let t0 = Instant::now(); t.c("proc.cancel", json!({ "id": id })).unwrap(); let (_, p) = t.wait(&id);
    assert!(t0.elapsed() < Duration::from_secs(10)); assert_eq!(p["cancelled"], json!(true)); assert_ne!(p["exit_code"], json!(0));
}
#[test]
fn commands_that_modify_things_need_confirmation_and_never_start_without_it() {
    let t = t();
    let e = t.c("proc.start", json!({ "shell": SH, "command": "echo hi > created.txt", "modifies": true })).unwrap_err(); assert_eq!(e.kind, "confirmation_required");
    assert!(t.c("proc.list", json!({})).unwrap()["processes"].as_array().unwrap().is_empty(), "nothing started");
    let id = t.c("proc.start", json!({ "shell": SH, "command": "echo hi > created.txt", "modifies": true, "confirmed": true })).unwrap()["id"].as_str().unwrap().to_string(); t.wait(&id);
}
#[test]
fn working_folder_is_confined_and_used() {
    let t = t();
    for bad in ["../x", "/tmp", ".git"] { assert_eq!(t.c("proc.start", json!({ "shell": SH, "command": "echo x", "cwd": bad })).unwrap_err().kind, "invalid_path", "{bad}"); }
    #[cfg(windows)] let cmd = "cd"; #[cfg(not(windows))] let cmd = "pwd";
    let id = t.c("proc.start", json!({ "shell": SH, "command": cmd, "cwd": "sub" })).unwrap()["id"].as_str().unwrap().to_string(); let (text, _) = t.wait(&id); assert!(text.trim().ends_with("sub"), "{text}");
}
#[test]
fn missing_programs_and_unknown_shells_report_clearly() {
    let t = t();
    assert_eq!(t.c("proc.start", json!({ "program": "definitely-not-a-real-program-xyz", "args": [] })).unwrap_err().kind, "program_not_found");
    assert_eq!(t.c("proc.start", json!({ "shell": "fish9", "command": "echo" })).unwrap_err().kind, "invalid");
    assert_eq!(t.c("proc.start", json!({ "shell": SH, "command": "  " })).unwrap_err().kind, "invalid");
}
#[cfg(unix)]
#[test]
fn interactive_session_accepts_input_and_survives_until_cancelled() {
    let t = t(); let id = t.c("proc.start", json!({ "shell": "sh", "interactive": true })).unwrap()["id"].as_str().unwrap().to_string();
    t.c("proc.write", json!({ "id": id, "text": "echo from-session\n" })).unwrap(); std::thread::sleep(Duration::from_millis(500));
    let p = t.c("proc.poll", json!({ "id": id, "since": 0 })).unwrap(); assert_eq!(p["running"], json!(true));
    assert!(p["chunks"].as_array().unwrap().iter().any(|c| c["text"].as_str().unwrap().contains("from-session")));
    t.c("proc.cancel", json!({ "id": id })).unwrap(); t.wait(&id);
}
#[test]
fn program_runs_without_a_shell_and_arguments_are_not_interpreted() {
    let t = t();
    #[cfg(windows)] let (prog, args) = ("cmd.exe", vec!["/C", "echo", "a&b"]); #[cfg(not(windows))] let (prog, args) = ("echo", vec!["a;touch pwned", "&&", "b"]);
    let id = t.c("proc.start", json!({ "program": prog, "args": args })).unwrap()["id"].as_str().unwrap().to_string(); let (text, p) = t.wait(&id);
    assert_eq!(p["exit_code"], json!(0), "{text}"); #[cfg(not(windows))] { assert!(text.contains("touch pwned"), "{text}"); }
}
