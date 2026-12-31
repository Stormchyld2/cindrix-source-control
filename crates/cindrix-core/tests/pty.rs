//! Interactive terminal on a REAL pseudo-terminal (owner finding §11.1): the shell sees a TTY, accepts keystrokes, is resizable,
//! keeps ANSI output, can be ended, and survives independently of any UI. Native Windows run uses ConPTY with PowerShell and cmd.
use base64::Engine as _;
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
    fn send(&self, id: &str, text: &str) { self.c("pty.write", json!({"id": id, "data_b64": base64::engine::general_purpose::STANDARD.encode(text)})).unwrap(); }
    /// Poll until `pred(all output so far)` or time out; returns all output.
    fn until(&self, id: &str, secs: u64, pred: impl Fn(&str) -> bool) -> String {
        let t0 = Instant::now(); let mut since = 0; let mut all = Vec::new();
        loop {
            let p = self.c("pty.poll", json!({"id": id, "since": since})).unwrap(); since = p["next"].as_u64().unwrap();
            for c in p["chunks"].as_array().unwrap() { all.extend(base64::engine::general_purpose::STANDARD.decode(c["data"].as_str().unwrap()).unwrap()); }
            let text = String::from_utf8_lossy(&all).to_string();
            if pred(&text) || p["exited"] == json!(true) && pred(&text) { return text; }
            if t0.elapsed() > Duration::from_secs(secs) { panic!("timed out waiting; output so far: {text:?}"); }
            std::thread::sleep(Duration::from_millis(60));
        }
    }
}
#[cfg(windows)] const SHELLS: &[&str] = &["powershell", "cmd"];
#[cfg(not(windows))] const SHELLS: &[&str] = &["sh"];
#[cfg(windows)] fn compute(sh: &str) -> (String, &'static str) { if sh == "cmd" { ("set /a 20+22\r\n".into(), "42") } else { ("Write-Output ('mk-' + (20+22))\r\n".into(), "mk-42") } }
#[cfg(not(windows))] fn compute(_: &str) -> (String, &'static str) { ("echo mk-$((20+22))\n".into(), "mk-42") }

#[test]
fn shells_run_on_a_real_terminal_and_take_typed_input() {
    let t = t();
    for sh in SHELLS {
        let id = t.c("pty.start", json!({"shell": sh, "cols": 90, "rows": 24})).unwrap()["id"].as_str().unwrap().to_string();
        let (cmd, want) = compute(sh); t.send(&id, &cmd);
        let out = t.until(&id, 30, |o| o.contains(want) && o.matches(want).count() >= 1 && (cmd.starts_with("set") || o.matches(want).count() >= 1));
        assert!(out.contains(want), "{sh}: {out:?}");
        #[cfg(not(windows))] { t.send(&id, "tty\n"); let o = t.until(&id, 10, |o| o.contains("/dev/")); assert!(o.contains("/dev/pts") || o.contains("/dev/tty"), "stdin must be a terminal: {o:?}"); }
        t.c("pty.kill", json!({"id": id})).unwrap();
        t.until(&id, 15, |_| true); // ends
        let mut ended = false; for _ in 0..100 { if t.c("pty.poll", json!({"id": id, "since": 0})).unwrap()["exited"] == json!(true) { ended = true; break; } std::thread::sleep(Duration::from_millis(100)); }
        assert!(ended, "{sh} session must end after kill");
        assert_eq!(t.c("pty.write", json!({"id": id, "data_b64": "eA=="})).unwrap_err().kind, "session_ended");
    }
}

#[test]
fn resize_working_directory_ansi_and_session_listing() {
    let t = t(); let sh = SHELLS[0];
    let id = t.c("pty.start", json!({"shell": sh, "cwd": "sub", "label": "build shell"})).unwrap()["id"].as_str().unwrap().to_string();
    let r = t.c("pty.resize", json!({"id": id, "cols": 132, "rows": 40})).unwrap(); assert_eq!(r["cols"], 132);
    let l = t.c("pty.list", json!({})).unwrap(); let s = &l["sessions"][0]; assert_eq!(s["cwd"], "sub"); assert_eq!(s["label"], "build shell"); assert_eq!(s["cols"], 132); assert_eq!(s["exited"], false);
    #[cfg(not(windows))] { t.send(&id, "printf '\\033[31mred\\033[0m\\n'; pwd; stty size\n"); let o = t.until(&id, 15, |o| o.contains("40 132")); assert!(o.contains("\u{1b}[31mred"), "ANSI must pass through untouched: {o:?}"); assert!(o.contains("/sub"), "{o:?}"); }
    #[cfg(windows)] { t.send(&id, "(Get-Location).Path; $Host.UI.RawUI.WindowSize.Width\r\n"); let o = t.until(&id, 20, |o| o.contains("sub") && o.contains("132")); assert!(o.contains("sub")); }
    assert_eq!(t.c("pty.start", json!({"shell": sh, "cwd": "../x"})).unwrap_err().kind, "invalid_path", "working folder is confined to the repository");
    assert_eq!(t.c("pty.start", json!({"shell": "nonexistent"})).unwrap_err().kind, "shell_not_found");
    t.c("pty.kill", json!({"id": id})).unwrap();
}
