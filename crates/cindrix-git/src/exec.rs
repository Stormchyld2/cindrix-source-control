use crate::error::{GitError, Result};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Cooperative cancellation shared between the host and a running Git process.
#[derive(Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);
impl CancelToken {
    pub fn new() -> Self { Self::default() }
    pub fn cancel(&self) { self.0.store(true, Ordering::SeqCst) }
    pub fn is_cancelled(&self) -> bool { self.0.load(Ordering::SeqCst) }
}

/// Token authentication for Git transport. The secret travels only through the child's
/// environment and an askpass helper — never through argv or any log.
#[derive(Clone)]
pub struct GitAuth {
    pub username: String,
    pub secret: String,
    /// Executable invoked by Git as GIT_ASKPASS. It must print the username or secret.
    pub askpass_exe: PathBuf,
}
impl std::fmt::Debug for GitAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GitAuth").field("username", &self.username).field("secret", &"<redacted>").finish()
    }
}

#[derive(Debug, Clone)]
pub struct Output {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: String,
}
impl Output {
    pub fn out(&self) -> String { String::from_utf8_lossy(&self.stdout).into_owned() }
    pub fn ok(&self) -> bool { self.code == 0 }
}

/// Runs the native git executable.
#[derive(Clone)]
pub struct GitRunner {
    pub exe: PathBuf,
    pub auth: Option<GitAuth>,
    pub cancel: CancelToken,
    pub timeout: Duration,
    /// Extra environment for every invocation (non-secret; tests and host policy).
    pub env: Vec<(String, String)>,
}

pub struct Call<'a> {
    pub args: Vec<String>,
    pub stdin: Option<&'a [u8]>,
    pub dir: Option<&'a Path>,
    pub optional_locks: bool,
    pub timeout: Option<Duration>,
    pub extra_env: Vec<(String, String)>,
}

/// Number of times Git discovery actually probed for an executable (diagnostics and regression tests).
pub static DISCOVER_PROBES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Every subprocess this application starts must go through this: on Windows a GUI application that launches a
/// console program without CREATE_NO_WINDOW makes a console window flash and take keyboard focus.
pub fn hide_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(not(windows))]
    { let _ = cmd; }
}

impl GitRunner {
    pub fn new(exe: impl Into<PathBuf>) -> Self {
        GitRunner { exe: exe.into(), auth: None, cancel: CancelToken::new(), timeout: Duration::from_secs(600), env: vec![] }
    }
    /// Locate Git. The result is cached for the life of the process (a missing Git is re-checked at most every
    /// 30 s) so routine operations and polling never launch extra probe processes. Probes never show a console.
    pub fn discover() -> Result<Self> {
        static CACHE: std::sync::Mutex<Option<(std::time::Instant, Option<PathBuf>)>> = std::sync::Mutex::new(None);
        let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        match &*g {
            Some((_, Some(p))) => return Ok(Self::new(p.clone())),
            Some((at, None)) if at.elapsed() < Duration::from_secs(30) => return Err(GitError::GitMissing("git executable not found on PATH or in standard install locations".into())),
            _ => {}
        }
        DISCOVER_PROBES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        for c in candidate_paths() {
            let mut probe = Command::new(&c);
            probe.arg("--version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            hide_console(&mut probe);
            if probe.status().map(|s| s.success()).unwrap_or(false) {
                *g = Some((std::time::Instant::now(), Some(c.clone())));
                return Ok(Self::new(c));
            }
        }
        *g = Some((std::time::Instant::now(), None));
        Err(GitError::GitMissing("git executable not found on PATH or in standard install locations".into()))
    }
    pub fn version(&self) -> Result<String> {
        let o = self.run(Call::new(["--version"]))?;
        let s = o.out().trim().to_string();
        Ok(s.trim_start_matches("git version ").to_string())
    }
    pub fn with_auth(&self, auth: Option<GitAuth>) -> Self { let mut r = self.clone(); r.auth = auth; r }
    pub fn with_env(&self, k: &str, v: &str) -> Self { let mut r = self.clone(); r.env.push((k.into(), v.into())); r }
    pub fn with_cancel(&self, c: CancelToken) -> Self { let mut r = self.clone(); r.cancel = c; r }

    /// Run a call; returns the raw output even on non-zero exit (callers interpret).
    pub fn run(&self, call: Call<'_>) -> Result<Output> {
        let mut cmd = Command::new(&self.exe);
        // Hardening: a hostile repository config must not run helpers behind the user's back.
        cmd.args(["-c", "core.fsmonitor=false", "-c", "core.quotepath=false", "-c", "protocol.ext.allow=never", "-c", "color.ui=false"]);
        cmd.args(&call.args);
        if let Some(d) = call.dir { cmd.current_dir(d); }
        cmd.env("GIT_TERMINAL_PROMPT", "0")
            .env("GCM_INTERACTIVE", "never")
            .env("LC_ALL", "C")
            .env("LANGUAGE", "C")
            .env("GIT_PAGER", "cat")
            .env("GIT_EDITOR", "true")
            .env("GIT_MERGE_AUTOEDIT", "no");
        if !call.optional_locks { cmd.env("GIT_OPTIONAL_LOCKS", "0"); }
        if let Some(a) = &self.auth {
            cmd.env("GIT_ASKPASS", &a.askpass_exe)
                .env("SSH_ASKPASS", &a.askpass_exe)
                .env("CINDRIX_ASKPASS_USER", &a.username)
                .env("CINDRIX_ASKPASS_SECRET", &a.secret)
                .env("GIT_CONFIG_COUNT", "1")
                .env("GIT_CONFIG_KEY_0", "credential.helper")
                .env("GIT_CONFIG_VALUE_0", "");
        }
        for (k, v) in self.env.iter().chain(call.extra_env.iter()) { cmd.env(k, v); }
        cmd.stdin(if call.stdin.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        hide_console(&mut cmd);
        let mut child = cmd.spawn().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound { GitError::GitMissing(self.exe.display().to_string()) } else { e.into() }
        })?;
        let stdin_thread = call.stdin.map(|data| {
            let mut si = child.stdin.take().unwrap();
            let data = data.to_vec();
            std::thread::spawn(move || { let _ = si.write_all(&data); })
        });
        let mut so = child.stdout.take().unwrap();
        let mut se = child.stderr.take().unwrap();
        let t_out = std::thread::spawn(move || { let mut v = Vec::new(); let _ = so.read_to_end(&mut v); v });
        let t_err = std::thread::spawn(move || { let mut v = Vec::new(); let _ = se.read_to_end(&mut v); v });
        let limit = call.timeout.unwrap_or(self.timeout);
        let start = Instant::now();
        let status = loop {
            if let Some(s) = child.try_wait()? { break s; }
            if self.cancel.is_cancelled() { let _ = child.kill(); let _ = child.wait(); return Err(GitError::Cancelled); }
            if start.elapsed() > limit { let _ = child.kill(); let _ = child.wait(); return Err(GitError::Timeout(limit.as_secs())); }
            std::thread::sleep(Duration::from_millis(15));
        };
        if let Some(t) = stdin_thread { let _ = t.join(); }
        let stdout = t_out.join().unwrap_or_default();
        let stderr = String::from_utf8_lossy(&t_err.join().unwrap_or_default()).into_owned();
        let mut stderr = redact(&stderr);
        if let Some(a) = &self.auth { stderr = stderr.replace(&a.secret, "<redacted>"); }
        Ok(Output { code: status.code().unwrap_or(-1), stdout, stderr })
    }
}

impl<'a> Call<'a> {
    pub fn new<I, S>(args: I) -> Self where I: IntoIterator<Item = S>, S: Into<String> {
        Call { args: args.into_iter().map(Into::into).collect(), stdin: None, dir: None, optional_locks: false, timeout: None, extra_env: vec![] }
    }
    pub fn dir(mut self, d: &'a Path) -> Self { self.dir = Some(d); self }
    pub fn stdin(mut self, s: &'a [u8]) -> Self { self.stdin = Some(s); self }
    pub fn timeout(mut self, t: Duration) -> Self { self.timeout = Some(t); self }
    pub fn locks(mut self) -> Self { self.optional_locks = true; self }
}

fn candidate_paths() -> Vec<PathBuf> {
    let mut v = vec![PathBuf::from("git")];
    if cfg!(windows) {
        for base in ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"] {
            if let Ok(b) = std::env::var(base) {
                v.push(Path::new(&b).join("Git").join("cmd").join("git.exe"));
                v.push(Path::new(&b).join("Programs").join("Git").join("cmd").join("git.exe"));
            }
        }
    }
    v
}

/// Remove credentials embedded in URLs (`https://user:secret@host`) and obvious token shapes.
pub fn redact(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("://") {
        out.push_str(&rest[..i + 3]);
        rest = &rest[i + 3..];
        let end = rest.find(|c: char| c.is_whitespace() || c == '/' || c == '\'' || c == '"').unwrap_or(rest.len());
        let authority = &rest[..end];
        if let Some(at) = authority.rfind('@') {
            out.push_str("<redacted>@");
            out.push_str(&authority[at + 1..]);
        } else {
            out.push_str(authority);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    redact_tokens(&out)
}

fn redact_tokens(s: &str) -> String {
    // GitHub token prefixes: ghp_, gho_, ghu_, ghs_, ghr_, github_pat_
    let mut out = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let tail = &s[i..];
        let is_tok = ["ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_"].iter().any(|p| tail.starts_with(p));
        if is_tok && (i == 0 || !b[i - 1].is_ascii_alphanumeric()) {
            let len = tail.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(tail.len());
            out.push_str("<redacted-token>");
            i += len;
        } else {
            let ch = tail.chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redacts_url_credentials() {
        assert_eq!(redact("fatal: https://me:s3cret@github.com/a/b.git failed"), "fatal: https://<redacted>@github.com/a/b.git failed");
        assert_eq!(redact("https://github.com/a/b"), "https://github.com/a/b");
    }
    #[test]
    fn redacts_tokens() {
        assert!(!redact("token ghp_abcDEF123456 used").contains("abcDEF"));
        assert!(!redact("github_pat_11AAA_bbb x").contains("11AAA"));
    }
}
