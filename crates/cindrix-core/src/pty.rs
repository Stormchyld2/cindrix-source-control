//! Interactive terminal sessions on a real pseudo-terminal (ConPTY on Windows, a Unix pty elsewhere), so full-screen and
//! interactive programs work, the window can be resized and ANSI output is delivered untouched to the terminal widget.
//! Sessions are owned here (not by the UI): hiding, floating or moving a panel and switching pages never ends a session.
use crate::error::ApiError;
use base64::Engine as _;
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_BUFFER: usize = 2 * 1024 * 1024;

#[derive(Default)]
struct St { chunks: VecDeque<(u64, Vec<u8>)>, bytes: usize, next: u64, exit: Option<i32>, exited: bool, dropped: u64 }
struct Session {
    id: String, label: String, shell: String, repo: Option<String>, cwd_rel: String, started: Instant,
    st: Mutex<St>, master: Mutex<Option<Box<dyn MasterPty + Send>>>, writer: Mutex<Option<Box<dyn Write + Send>>>, killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    size: Mutex<(u16, u16)>,
}
#[derive(Default)]
pub struct PtyManager { sessions: Mutex<HashMap<String, Arc<Session>>>, seq: AtomicU64 }

pub struct PtySpec { pub repo: Option<String>, pub cwd: PathBuf, pub cwd_rel: String, pub shell: String, pub shell_path: PathBuf, pub cols: u16, pub rows: u16, pub env: Vec<(String, String)>, pub label: String }

fn shell_args(shell: &str) -> Vec<&'static str> {
    match shell { "powershell" | "pwsh" => vec!["-NoLogo"], "gitbash" => vec!["--login", "-i"], "sh" => vec!["-i"], "cmd" => vec![], _ => vec![] }
}

impl PtyManager {
    pub fn start(&self, s: PtySpec) -> Result<Value, ApiError> {
        let (cols, rows) = (s.cols.clamp(10, 500), s.rows.clamp(3, 200));
        let pair = native_pty_system().openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }).map_err(|e| ApiError::new("pty_failed", format!("A terminal could not be created: {e}")))?;
        let mut cmd = CommandBuilder::new(&s.shell_path);
        for a in shell_args(&s.shell) { cmd.arg(a); }
        cmd.cwd(&s.cwd);
        cmd.env("PATH", crate::process::effective_path());
        cmd.env("TERM", "xterm-256color"); cmd.env("COLORTERM", "truecolor");
        // The terminal must never silently reuse the application's GitHub credentials.
        for k in ["GIT_ASKPASS", "SSH_ASKPASS", "CINDRIX_ASKPASS_USER", "CINDRIX_ASKPASS_SECRET"] { cmd.env_remove(k); }
        for (k, v) in &s.env { cmd.env(k, v); }
        let mut child = pair.slave.spawn_command(cmd).map_err(|e| ApiError::new("spawn_failed", format!("The shell could not be started: {e}")))?;
        drop(pair.slave);
        let reader = pair.master.try_clone_reader().map_err(|e| ApiError::new("pty_failed", e.to_string()))?;
        let writer = pair.master.take_writer().map_err(|e| ApiError::new("pty_failed", e.to_string()))?;
        let id = format!("t{}", self.seq.fetch_add(1, Ordering::SeqCst) + 1);
        let sess = Arc::new(Session { id: id.clone(), label: s.label, shell: s.shell, repo: s.repo, cwd_rel: s.cwd_rel, started: Instant::now(), st: Mutex::new(St::default()), master: Mutex::new(Some(pair.master)), writer: Mutex::new(Some(writer)), killer: Mutex::new(child.clone_killer()), size: Mutex::new((cols, rows)) });
        let s1 = sess.clone();
        std::thread::spawn(move || {
            let mut r = reader; let mut buf = [0u8; 16 * 1024]; let mut dsr_pending = cfg!(windows); let started = Instant::now();
            loop {
                match r.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(mut n) => {
                        // ConPTY asks the terminal for the cursor position (ESC[6n) at start-up and waits for the answer before it runs the
                        // shell. Answer that one startup query here, so the shell starts even when no widget is attached yet, and hide it from
                        // the widget so the widget does not answer a second time (the stray reply would be typed into the shell).
                        if dsr_pending && started.elapsed() < Duration::from_secs(5) {
                            if let Some(rest) = strip_startup_dsr(&buf[..n]) { dsr_pending = false; if let Some(w) = s1.writer.lock().unwrap().as_mut() { let _ = w.write_all(b"\x1b[1;1R"); let _ = w.flush(); } n = rest.len(); buf[..n].copy_from_slice(&rest); if n == 0 { continue; } }
                        } else { dsr_pending = false; }
                        let mut st = s1.st.lock().unwrap(); let seq = st.next; st.next += 1; st.bytes += n; st.chunks.push_back((seq, buf[..n].to_vec()));
                        while st.bytes > MAX_BUFFER { if let Some((_, c)) = st.chunks.pop_front() { st.bytes -= c.len(); st.dropped += 1; } else { break; } } }
                }
            }
        });
        let s2 = sess.clone();
        std::thread::spawn(move || {
            let code = child.wait().ok().map(|c| c.exit_code() as i32).unwrap_or(-1);
            // Give the reader a moment to drain the final output before reporting the exit.
            std::thread::sleep(std::time::Duration::from_millis(150));
            let mut st = s2.st.lock().unwrap(); st.exit = Some(code); st.exited = true;
            *s2.writer.lock().unwrap() = None;
        });
        self.sessions.lock().unwrap().insert(id.clone(), sess);
        Ok(json!({ "id": id, "cols": cols, "rows": rows }))
    }
    fn get(&self, id: &str) -> Result<Arc<Session>, ApiError> { self.sessions.lock().unwrap().get(id).cloned().ok_or_else(|| ApiError::new("not_found", "That terminal session no longer exists.")) }
    pub fn write(&self, id: &str, data: &[u8]) -> Result<Value, ApiError> {
        let s = self.get(id)?; let mut g = s.writer.lock().unwrap();
        let Some(w) = g.as_mut() else { return Err(ApiError::new("session_ended", "This terminal session has ended. Start a new session.")); };
        w.write_all(data).and_then(|_| w.flush()).map_err(|e| ApiError::new("write_failed", format!("The terminal did not accept the input: {e}")))?; Ok(json!({ "ok": true }))
    }
    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<Value, ApiError> {
        let s = self.get(id)?; let (cols, rows) = (cols.clamp(10, 500), rows.clamp(3, 200));
        if let Some(m) = s.master.lock().unwrap().as_ref() { m.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }).map_err(|e| ApiError::new("pty_failed", e.to_string()))?; }
        *s.size.lock().unwrap() = (cols, rows); Ok(json!({ "cols": cols, "rows": rows }))
    }
    pub fn poll(&self, id: &str, since: u64) -> Result<Value, ApiError> {
        let s = self.get(id)?; let st = s.st.lock().unwrap(); let b64 = base64::engine::general_purpose::STANDARD;
        let chunks: Vec<Value> = st.chunks.iter().filter(|(q, _)| *q >= since).map(|(q, c)| json!({ "seq": q, "data": b64.encode(c) })).collect();
        let (cols, rows) = *s.size.lock().unwrap();
        Ok(json!({ "chunks": chunks, "next": st.next, "exited": st.exited, "exit_code": st.exit, "dropped": st.dropped, "cols": cols, "rows": rows }))
    }
    /// Ends the shell (and, because its pseudo-console closes, everything it started). Already-made system changes are not undone.
    pub fn kill(&self, id: &str) -> Result<Value, ApiError> {
        let s = self.get(id)?; let _ = s.killer.lock().unwrap().kill(); *s.writer.lock().unwrap() = None; *s.master.lock().unwrap() = None; Ok(json!({ "ok": true }))
    }
    pub fn remove(&self, id: &str) -> Value { let g = self.sessions.lock().unwrap().get(id).cloned(); if let Some(s) = g { if s.st.lock().unwrap().exited { self.sessions.lock().unwrap().remove(id); return json!({ "removed": true }); } } json!({ "removed": false }) }
    pub fn list(&self, repo: Option<&str>) -> Value {
        let mut v: Vec<Arc<Session>> = self.sessions.lock().unwrap().values().filter(|s| repo.map(|r| s.repo.as_deref() == Some(r)).unwrap_or(true)).cloned().collect();
        v.sort_by_key(|s| s.started);
        json!(v.iter().map(|s| { let st = s.st.lock().unwrap(); let (c, r) = *s.size.lock().unwrap(); json!({ "id": s.id, "label": s.label, "shell": s.shell, "repo": s.repo, "cwd": s.cwd_rel, "exited": st.exited, "exit_code": st.exit, "cols": c, "rows": r, "elapsed_ms": s.started.elapsed().as_millis() as u64 }) }).collect::<Vec<_>>())
    }
    pub fn kill_all(&self) { let all: Vec<_> = self.sessions.lock().unwrap().values().cloned().collect(); for s in all { let _ = s.killer.lock().unwrap().kill(); *s.master.lock().unwrap() = None; } }
}

/// Remove the first `ESC [ 6 n` (device status report request) from a chunk; `None` when there is none.
pub(crate) fn strip_startup_dsr(chunk: &[u8]) -> Option<Vec<u8>> {
    let q = b"\x1b[6n"; let i = chunk.windows(q.len()).position(|w| w == q)?;
    let mut v = chunk[..i].to_vec(); v.extend_from_slice(&chunk[i + q.len()..]); Some(v)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_cursor_query_is_found_and_removed_once() {
        assert_eq!(strip_startup_dsr(b"\x1b[6n").unwrap(), b""); assert_eq!(strip_startup_dsr(b"ab\x1b[6ncd\x1b[6n").unwrap(), b"abcd\x1b[6n");
        assert!(strip_startup_dsr(b"plain \x1b[31mred").is_none());
    }
}
