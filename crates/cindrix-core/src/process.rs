//! Shared native process-execution service (directive §6, §11). One implementation behind Terminal, Output,
//! Problems, Environment and Code Testing. Processes live here, in the backend, so hiding or undocking a panel
//! never affects them. Nothing is ever started without an explicit request, output is masked for secrets, and
//! cancellation ends the whole process tree.
use crate::error::ApiError;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
#[allow(unused_imports)]
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const MAX_BUFFER: usize = 2 * 1024 * 1024;
const PARTIAL_FLUSH: Duration = Duration::from_millis(350);

#[derive(Clone)]
pub struct Chunk { pub seq: u64, pub stream: &'static str, pub text: String, pub t_ms: u64 }
#[derive(Default)]
struct PState {
    chunks: VecDeque<Chunk>, next_seq: u64, bytes: usize, dropped: u64,
    pending: [Vec<u8>; 2], pending_since: [Option<Instant>; 2],
    exit: Option<Option<i32>>, cancelled: bool, timed_out: bool, ended_ms: Option<u64>, readers_done: u8,
}
pub struct Proc {
    pub id: String, pub label: String, pub shell: String, pub command: String, pub cwd: String, pub repo: Option<String>, pub modifies: bool,
    started: Instant, started_at: String,
    state: Mutex<PState>, stdin: Mutex<Option<ChildStdin>>, child: Mutex<Option<Child>>, pid: u32,
}
#[derive(Default)]
pub struct ProcManager { procs: Mutex<HashMap<String, Arc<Proc>>>, seq: AtomicU64 }

fn re(cell: &'static OnceLock<Vec<(Regex, &'static str)>>) -> &'static Vec<(Regex, &'static str)> {
    cell.get_or_init(|| vec![
        (Regex::new(r"gh[pousr]_[A-Za-z0-9]{20,}").unwrap(), "[hidden token]"),
        (Regex::new(r"github_pat_[A-Za-z0-9_]{20,}").unwrap(), "[hidden token]"),
        (Regex::new(r"(?i)(authorization:\s*(?:bearer|token|basic)\s+)\S+").unwrap(), "${1}[hidden]"),
        (Regex::new(r"(?i)(https?://[^/\s:@]+:)[^@\s/]+(@)").unwrap(), "${1}[hidden]${2}"),
        (Regex::new(r"(?i)\b([A-Z0-9_]*(?:TOKEN|SECRET|PASSWORD|PASSWD|API_?KEY|PRIVATE_?KEY)[A-Z0-9_]*)\s*[=:]\s*(\S+)").unwrap(), "${1}=[hidden]"),
        (Regex::new(r"npm_[A-Za-z0-9]{30,}").unwrap(), "[hidden token]"),
    ])
}
static MASKS: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
static ANSI: OnceLock<Regex> = OnceLock::new();
/// Remove terminal control sequences (the panels show plain text) and hide anything that looks like a credential.
pub fn clean_output(s: &str) -> String {
    let ansi = ANSI.get_or_init(|| Regex::new(r"\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[()][A-Za-z0-9]").unwrap());
    let mut out = ansi.replace_all(s, "").into_owned().replace('\r', "");
    for (r, to) in re(&MASKS) { out = r.replace_all(&out, *to).into_owned(); }
    out
}

fn iso_now() -> String { let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0); format!("{d}") }

impl Proc {
    fn push(&self, st: &mut PState, stream: &'static str, text: String) {
        if text.is_empty() { return; }
        let t_ms = self.started.elapsed().as_millis() as u64; let seq = st.next_seq; st.next_seq += 1; st.bytes += text.len();
        st.chunks.push_back(Chunk { seq, stream, text, t_ms });
        while st.bytes > MAX_BUFFER { if let Some(c) = st.chunks.pop_front() { st.bytes -= c.text.len(); st.dropped += 1; } else { break; } }
    }
    fn flush(&self, st: &mut PState, i: usize, all: bool) {
        let stream = if i == 0 { "stdout" } else { "stderr" };
        loop {
            let pos = st.pending[i].iter().position(|b| *b == b'\n');
            match pos {
                Some(p) => { let line: Vec<u8> = st.pending[i].drain(..=p).collect(); let t = clean_output(&String::from_utf8_lossy(&line)); self.push(st, stream, t); }
                None => break,
            }
        }
        let due = st.pending_since[i].map(|t| t.elapsed() >= PARTIAL_FLUSH).unwrap_or(false);
        if !st.pending[i].is_empty() && (all || due) { let line = std::mem::take(&mut st.pending[i]); let t = clean_output(&String::from_utf8_lossy(&line)); self.push(st, stream, t); }
        st.pending_since[i] = if st.pending[i].is_empty() { None } else { st.pending_since[i].or(Some(Instant::now())) };
    }
}

fn spawn_reader(p: Arc<Proc>, mut r: impl Read + Send + 'static, i: usize) {
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        loop {
            match r.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => { let mut st = p.state.lock().unwrap(); st.pending[i].extend_from_slice(&buf[..n]); if st.pending_since[i].is_none() { st.pending_since[i] = Some(Instant::now()); } p.flush(&mut st, i, false); }
            }
        }
        let mut st = p.state.lock().unwrap(); p.flush(&mut st, i, true); st.readers_done += 1;
    });
}

pub struct StartSpec {
    pub repo: Option<String>, pub root: PathBuf, pub cwd: PathBuf, pub cwd_rel: String, pub shell: String, pub command: String,
    pub program: Option<String>, pub args: Vec<String>, pub label: String, pub interactive: bool, pub modifies: bool, pub timeout_secs: Option<u64>,
    pub git_bash: Option<String>, pub env: Vec<(String, String)>,
}

/// PATH as this application sees it. After an installer changes the system or user PATH, `refresh_session_path` makes the
/// new entries visible to every program this app starts without restarting Windows or the app.
static SESSION_PATH: Mutex<Option<std::ffi::OsString>> = Mutex::new(None);
pub fn effective_path() -> std::ffi::OsString { SESSION_PATH.lock().unwrap().clone().unwrap_or_else(|| std::env::var_os("PATH").unwrap_or_default()) }
/// Put `dirs` first (if not already present) and, on Windows, merge the machine and user PATH from the registry. Returns the directories added.
pub fn refresh_session_path(extra: &[PathBuf]) -> Vec<PathBuf> {
    let cur = effective_path(); let mut parts: Vec<PathBuf> = std::env::split_paths(&cur).collect(); let mut added = vec![];
    #[allow(unused_mut)]
    let mut want: Vec<PathBuf> = extra.to_vec();
    #[cfg(windows)]
    for key in ["HKLM\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment", "HKCU\\Environment"] {
        if let Some(v) = crate::toolchain::reg_value(key, "Path") { for p in v.split(';').filter(|x| !x.trim().is_empty()) { want.push(PathBuf::from(crate::toolchain::expand_env(p))); } }
    }
    for w in want { if !parts.iter().any(|p| p.to_string_lossy().eq_ignore_ascii_case(&w.to_string_lossy())) { parts.push(w.clone()); added.push(w); } }
    if let Ok(j) = std::env::join_paths(parts) { *SESSION_PATH.lock().unwrap() = Some(j); }
    added
}

#[cfg(windows)]
pub fn find_on_path(name: &str) -> Option<PathBuf> {
    let exts: Vec<String> = std::env::var("PATHEXT").unwrap_or(".COM;.EXE;.BAT;.CMD".into()).split(';').map(|s| s.to_string()).collect();
    let has_ext = Path::new(name).extension().is_some();
    for dir in std::env::split_paths(&effective_path()) {
        if has_ext { let c = dir.join(name); if c.is_file() { return Some(c); } }
        for e in &exts { let c = dir.join(format!("{name}{e}")); if c.is_file() { return Some(c); } }
    }
    None
}
#[cfg(not(windows))]
pub fn find_on_path(name: &str) -> Option<PathBuf> {
    if name.contains('/') { return Some(PathBuf::from(name)); }
    for dir in std::env::split_paths(&effective_path()) { let c = dir.join(name); if c.is_file() { return Some(c); } }
    None
}

pub fn git_bash_path() -> Option<String> {
    #[cfg(windows)]
    {
        for base in ["C:\\Program Files\\Git\\bin\\bash.exe", "C:\\Program Files (x86)\\Git\\bin\\bash.exe"] { if Path::new(base).is_file() { return Some(base.into()); } }
        if let Some(g) = find_on_path("git") { if let Some(root) = g.parent().and_then(|p| p.parent()) { let b = root.join("bin").join("bash.exe"); if b.is_file() { return Some(b.to_string_lossy().into()); } } }
        None
    }
    #[cfg(not(windows))]
    { find_on_path("bash").map(|p| p.to_string_lossy().into()) }
}

pub fn available_shells() -> Value {
    let mut v = vec![];
    #[cfg(windows)]
    {
        if let Some(p) = find_on_path("powershell.exe") { v.push(json!({ "id": "powershell", "label": "Windows PowerShell", "path": p })); }
        if let Some(p) = find_on_path("pwsh.exe") { v.push(json!({ "id": "pwsh", "label": "PowerShell 7", "path": p })); }
        if let Some(p) = find_on_path("cmd.exe") { v.push(json!({ "id": "cmd", "label": "Command Prompt", "path": p })); }
    }
    #[cfg(not(windows))]
    { if let Some(p) = find_on_path("sh") { v.push(json!({ "id": "sh", "label": "sh", "path": p })); } }
    if let Some(p) = git_bash_path() { v.push(json!({ "id": "gitbash", "label": "Git Bash", "path": p })); }
    json!(v)
}

/// The one place a child process is created: it never opens a console window.
fn mk(exe: impl AsRef<std::ffi::OsStr>) -> Command { let mut c = Command::new(exe); cindrix_git::hide_console(&mut c); c }

/// cmd.exe does its own quote handling, so its command line must reach it unescaped.
#[cfg(windows)]
fn raw(c: &mut Command, line: &str) { use std::os::windows::process::CommandExt; c.raw_arg(line); }
#[cfg(not(windows))]
fn raw(c: &mut Command, line: &str) { c.arg(line); }

fn build_command(s: &StartSpec) -> Result<Command, ApiError> {
    let mut c;
    if let Some(prog) = &s.program {
        let resolved = find_on_path(prog).ok_or_else(|| ApiError::new("program_not_found", format!("'{prog}' was not found on this computer's PATH. Install it, or fix PATH, then try again.")))?;
        let ext = resolved.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if cfg!(windows) && (ext == "cmd" || ext == "bat") {
            c = mk("cmd.exe"); c.arg("/D").arg("/S").arg("/C");
            let mut line = format!("\"{}\"", resolved.display()); for a in &s.args { if a.contains('"') { return Err(ApiError::invalid("Arguments containing quotation marks are not supported for .cmd programs.")); } if a.contains(' ') { line.push_str(&format!(" \"{a}\"")); } else { line.push(' '); line.push_str(a); } }
            raw(&mut c, &format!("\"{line}\""));
        } else { c = mk(&resolved); c.args(&s.args); }
    } else {
        match s.shell.as_str() {
            "powershell" | "pwsh" => { let exe = find_on_path(if s.shell == "pwsh" { "pwsh.exe" } else { "powershell.exe" }).ok_or_else(|| ApiError::new("shell_not_found", "PowerShell was not found on this computer."))?; c = mk(exe); c.args(["-NoLogo", "-NoProfile", "-NonInteractive"]); if s.interactive { c.args(["-Command", "-"]); } else { c.arg("-Command").arg(&s.command); } }
            "cmd" => { let exe = find_on_path("cmd.exe").ok_or_else(|| ApiError::new("shell_not_found", "Command Prompt was not found on this computer."))?; c = mk(exe); if s.interactive { c.args(["/D", "/Q"]); } else { c.args(["/D", "/S", "/C"]); raw(&mut c, &format!("\"{}\"", s.command)); } }
            "gitbash" => { let exe = s.git_bash.clone().or_else(git_bash_path).ok_or_else(|| ApiError::new("shell_not_found", "Git Bash was not found. Install Git for Windows or choose another shell."))?; c = mk(exe); if s.interactive { c.arg("-s"); } else { c.arg("-c").arg(&s.command); } }
            "sh" => { let exe = find_on_path("sh").ok_or_else(|| ApiError::new("shell_not_found", "sh was not found."))?; c = mk(exe); if s.interactive { c.arg("-s"); } else { c.arg("-c").arg(&s.command); } }
            other => return Err(ApiError::invalid(format!("Unknown shell '{other}'."))),
        }
    }
    c.current_dir(&s.cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // Never inherit Git credential plumbing; terminals must not silently reuse the app's token.
    for k in ["GIT_ASKPASS", "SSH_ASKPASS", "CINDRIX_ASKPASS_USER", "CINDRIX_ASKPASS_SECRET"] { c.env_remove(k); }
    c.env("PATH", effective_path());
    c.env("GIT_TERMINAL_PROMPT", "0").env("NO_COLOR", "1").env("FORCE_COLOR", "0").env("TERM", "dumb").env("CI", "");
    for (k, v) in &s.env { c.env(k, v); }
    cindrix_git::hide_console(&mut c);
    Ok(c)
}

impl ProcManager {
    pub fn start(&self, s: StartSpec) -> Result<Value, ApiError> {
        let mut cmd = build_command(&s)?;
        let mut child = cmd.spawn().map_err(|e| ApiError::new("spawn_failed", format!("The process could not be started: {e}")))?;
        let id = format!("p{}", self.seq.fetch_add(1, Ordering::SeqCst) + 1);
        let stdout = child.stdout.take(); let stderr = child.stderr.take(); let stdin = child.stdin.take(); let pid = child.id();
        let shown = s.program.as_ref().map(|p| format!("{p} {}", s.args.join(" "))).unwrap_or_else(|| s.command.clone());
        let p = Arc::new(Proc { id: id.clone(), label: s.label.clone(), shell: s.program.as_ref().map(|_| "direct".to_string()).unwrap_or(s.shell.clone()), command: if s.interactive { String::new() } else { shown }, cwd: s.cwd_rel.clone(), repo: s.repo.clone(), modifies: s.modifies,
            started: Instant::now(), started_at: iso_now(), state: Mutex::new(PState::default()), stdin: Mutex::new(if s.interactive { stdin } else { drop(stdin); None }), child: Mutex::new(Some(child)), pid });
        if let Some(o) = stdout { spawn_reader(p.clone(), o, 0); } if let Some(e) = stderr { spawn_reader(p.clone(), e, 1); }
        let w = p.clone(); let timeout = s.timeout_secs.map(Duration::from_secs);
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(40));
                let status = { let mut g = w.child.lock().unwrap(); match g.as_mut().map(|c| c.try_wait()) { Some(Ok(Some(st))) => Some(st), Some(Err(_)) | None => break, _ => None } };
                if let Some(st) = status {
                    let waited = Instant::now(); while w.state.lock().unwrap().readers_done < 2 && waited.elapsed() < Duration::from_millis(800) { std::thread::sleep(Duration::from_millis(20)); }
                    let mut state = w.state.lock().unwrap(); w.flush(&mut state, 0, true); w.flush(&mut state, 1, true);
                    state.exit = Some(st.code()); state.ended_ms = Some(w.started.elapsed().as_millis() as u64); *w.stdin.lock().unwrap() = None; return;
                }
                if let Some(t) = timeout { if w.started.elapsed() > t && !w.state.lock().unwrap().timed_out { w.state.lock().unwrap().timed_out = true; kill_tree(&w); } }
            }
        });
        self.procs.lock().unwrap().insert(id.clone(), p);
        Ok(json!({ "id": id }))
    }
    fn get(&self, id: &str) -> Result<Arc<Proc>, ApiError> { self.procs.lock().unwrap().get(id).cloned().ok_or_else(|| ApiError::new("unknown_process", "That process is no longer in the list.")) }
    pub fn poll(&self, id: &str, since: u64) -> Result<Value, ApiError> {
        let p = self.get(id)?; let mut st = p.state.lock().unwrap();
        if st.exit.is_none() { p.flush(&mut st, 0, false); p.flush(&mut st, 1, false); }
        let chunks: Vec<Value> = st.chunks.iter().filter(|c| c.seq >= since).map(|c| json!({ "seq": c.seq, "stream": c.stream, "text": c.text, "t_ms": c.t_ms })).collect();
        let elapsed = st.ended_ms.unwrap_or_else(|| p.started.elapsed().as_millis() as u64);
        Ok(json!({ "chunks": chunks, "next": st.next_seq, "running": st.exit.is_none(), "exit_code": st.exit.flatten(), "exited": st.exit.is_some(), "cancelled": st.cancelled, "timed_out": st.timed_out, "elapsed_ms": elapsed, "dropped": st.dropped }))
    }
    pub fn write(&self, id: &str, text: &str) -> Result<Value, ApiError> {
        let p = self.get(id)?; let mut g = p.stdin.lock().unwrap();
        let Some(w) = g.as_mut() else { return Err(ApiError::new("not_interactive", "This process is not accepting input.")); };
        w.write_all(text.as_bytes()).and_then(|_| w.flush()).map_err(|e| ApiError::new("write_failed", format!("The process did not accept the input: {e}")))?; Ok(json!({ "ok": true }))
    }
    pub fn cancel(&self, id: &str) -> Result<Value, ApiError> { let p = self.get(id)?; { let mut st = p.state.lock().unwrap(); if st.exit.is_some() { return Ok(json!({ "ok": true, "already_finished": true })); } st.cancelled = true; } kill_tree(&p); Ok(json!({ "ok": true })) }
    pub fn list(&self, repo: Option<&str>) -> Value {
        let mut v: Vec<Arc<Proc>> = self.procs.lock().unwrap().values().filter(|p| repo.map(|r| p.repo.as_deref() == Some(r)).unwrap_or(true)).cloned().collect();
        v.sort_by_key(|p| p.id[1..].parse::<u64>().unwrap_or(0));
        json!(v.iter().map(|p| { let st = p.state.lock().unwrap(); json!({ "id": p.id, "label": p.label, "shell": p.shell, "command": p.command, "cwd": p.cwd, "repo": p.repo, "modifies": p.modifies, "running": st.exit.is_none(), "exit_code": st.exit.flatten(), "cancelled": st.cancelled, "timed_out": st.timed_out, "elapsed_ms": st.ended_ms.unwrap_or_else(|| p.started.elapsed().as_millis() as u64), "started_at": p.started_at }) }).collect::<Vec<_>>())
    }
    pub fn remove_finished(&self, id: Option<&str>) -> usize {
        let mut m = self.procs.lock().unwrap(); let before = m.len();
        m.retain(|k, p| { let fin = p.state.lock().unwrap().exit.is_some(); !(fin && id.map(|i| i == k).unwrap_or(true)) }); before - m.len()
    }
    /// Stop everything (application exit). Only processes this app started.
    pub fn kill_all(&self) { for p in self.procs.lock().unwrap().values() { if p.state.lock().unwrap().exit.is_none() { kill_tree(p); } } }
}

fn kill_tree(p: &Proc) {
    #[cfg(windows)]
    { let mut c = mk("taskkill"); c.args(["/PID", &p.pid.to_string(), "/T", "/F"]).stdout(Stdio::null()).stderr(Stdio::null()); cindrix_git::hide_console(&mut c); let _ = c.status(); }
    #[cfg(not(windows))]
    { let mut c = mk("pkill"); c.args(["-KILL", "-P", &p.pid.to_string()]).stdout(Stdio::null()).stderr(Stdio::null()); let _ = c.status(); }
    if let Some(ch) = p.child.lock().unwrap().as_mut() { let _ = ch.kill(); }
}

pub struct Probe { pub found: bool, pub ok: bool, pub output: String, pub full: String }
/// Run a short, read-only query such as `node --version`, with a time limit. Only used from an explicit "Check tools" action.
pub fn probe(root: &Path, program: &str, args: &[&str], secs: u64) -> Probe {
    let spec = StartSpec { repo: None, root: root.to_path_buf(), cwd: root.to_path_buf(), cwd_rel: String::new(), shell: String::new(), command: String::new(), program: Some(program.into()), args: args.iter().map(|s| s.to_string()).collect(), label: "probe".into(), interactive: false, modifies: false, timeout_secs: None, git_bash: None, env: vec![] };
    let Ok(mut cmd) = build_command(&spec) else { return Probe { found: false, ok: false, output: String::new(), full: String::new() } };
    let Ok(mut child) = cmd.spawn() else { return Probe { found: false, ok: false, output: String::new(), full: String::new() } };
    drop(child.stdin.take());
    let (mut so, mut se) = (child.stdout.take(), child.stderr.take());
    let h1 = std::thread::spawn(move || { let mut b = String::new(); if let Some(s) = so.as_mut() { let _ = s.take(64 * 1024).read_to_string(&mut b); } b });
    let h2 = std::thread::spawn(move || { let mut b = String::new(); if let Some(s) = se.as_mut() { let _ = s.take(64 * 1024).read_to_string(&mut b); } b });
    let t0 = Instant::now(); let mut ok = false;
    loop {
        match child.try_wait() { Ok(Some(st)) => { ok = st.success(); break; } Ok(None) => { if t0.elapsed() > Duration::from_secs(secs) { let _ = child.kill(); break; } std::thread::sleep(Duration::from_millis(30)); } Err(_) => break }
    }
    let out = h1.join().unwrap_or_default(); let err = h2.join().unwrap_or_default();
    let text = clean_output(if out.trim().is_empty() { &err } else { &out }); Probe { found: true, ok, output: text.lines().next().unwrap_or("").chars().take(200).collect(), full: text.chars().take(8000).collect() }
}
