//! Toolchain detection, project requirement resolution and installation plans (owner finding §9).
//!
//! Detection never relies on PATH alone: it also looks in each tool's well-known install locations and (on Windows) the
//! registry, and reports *why* a tool is or is not usable. Nothing here installs anything. `install_plan` only describes
//! exactly what would run; the UI shows that description and runs it only after an explicit confirmation, through the
//! shared process service. `verify` then checks the real capability (the tool runs and satisfies the requirement).
use crate::process::{self, Probe};
use regex::Regex;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(windows)]
pub const WINDOWS: bool = true;
#[cfg(not(windows))]
pub const WINDOWS: bool = false;

// ─────────── registry helpers (Windows only; harmless elsewhere) ───────────
/// `reg query KEY /v VALUE` → the value's data. `None` when the key/value does not exist.
pub fn reg_value(key: &str, value: &str) -> Option<String> {
    if !WINDOWS { return None; }
    let p = process::probe(Path::new("."), "reg", &["query", key, "/v", value], 8);
    if !p.ok { return None; }
    for l in p.full.lines() {
        let t = l.trim(); if !t.to_ascii_lowercase().starts_with(&value.to_ascii_lowercase()) { continue; }
        let mut it = t.splitn(3, char::is_whitespace).filter(|x| !x.is_empty()); let _name = it.next(); let _ty = it.next();
        let rest = t.splitn(2, "REG_").nth(1).map(|r| r.split_once(char::is_whitespace).map(|x| x.1.trim().to_string()).unwrap_or_default());
        if let Some(v) = rest { if !v.is_empty() { return Some(v); } }
    }
    None
}
pub fn expand_env(s: &str) -> String {
    let re = Regex::new(r"%([^%]+)%").unwrap();
    re.replace_all(s, |c: &regex::Captures| std::env::var(&c[1]).unwrap_or_else(|_| c[0].to_string())).to_string()
}

fn env_dir(k: &str) -> Option<PathBuf> { std::env::var_os(k).map(PathBuf::from).filter(|p| !p.as_os_str().is_empty()) }
fn home() -> Option<PathBuf> { env_dir(if WINDOWS { "USERPROFILE" } else { "HOME" }) }
fn exe(n: &str) -> String { if WINDOWS { format!("{n}.exe") } else { n.to_string() } }

/// Directories where a tool's executable is normally installed, independent of PATH.
fn known_dirs(id: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = vec![];
    let pf = [env_dir("ProgramFiles"), env_dir("ProgramFiles(x86)"), env_dir("ProgramW6432")];
    let (local, roaming) = (env_dir("LOCALAPPDATA"), env_dir("APPDATA"));
    match id {
        "git" => { for p in pf.iter().flatten() { v.push(p.join("Git").join("cmd")); } if let Some(l) = &local { v.push(l.join("Programs").join("Git").join("cmd")); } if !WINDOWS { v.extend(["/usr/bin", "/usr/local/bin"].map(PathBuf::from)); } }
        "node" | "npm" => { for p in pf.iter().flatten() { v.push(p.join("nodejs")); } if let Some(l) = &local { v.push(l.join("Programs").join("nodejs")); } if let Some(r) = &roaming { v.push(r.join("npm")); } if !WINDOWS { v.extend(["/usr/local/bin", "/usr/bin"].map(PathBuf::from)); } }
        "pnpm" | "yarn" => { if let Some(h) = env_dir("PNPM_HOME") { v.push(h); } if let Some(l) = &local { v.push(l.join("pnpm")); } if let Some(r) = &roaming { v.push(r.join("npm")); } for p in pf.iter().flatten() { v.push(p.join("nodejs")); } if let Some(h) = home() { v.push(h.join(".local").join("share").join("pnpm")); } }
        "cargo" | "rustc" | "rustup" => { if let Some(c) = env_dir("CARGO_HOME") { v.push(c.join("bin")); } if let Some(h) = home() { v.push(h.join(".cargo").join("bin")); } }
        "python" => { if let Some(l) = &local { if let Ok(rd) = fs::read_dir(l.join("Programs").join("Python")) { for e in rd.flatten() { v.push(e.path()); } } } for p in pf.iter().flatten() { if let Ok(rd) = fs::read_dir(p) { for e in rd.flatten() { if e.file_name().to_string_lossy().starts_with("Python3") { v.push(e.path()); } } } } if let Some(w) = env_dir("SystemRoot") { v.push(w); } if !WINDOWS { v.extend(["/usr/bin", "/usr/local/bin"].map(PathBuf::from)); } }
        _ => {}
    }
    v
}
fn names_for(id: &str) -> Vec<String> {
    match id {
        "python" => if WINDOWS { vec!["python.exe".into(), "py.exe".into()] } else { vec!["python3".into(), "python".into()] },
        "npm" | "pnpm" | "yarn" => if WINDOWS { vec![format!("{id}.cmd"), format!("{id}.exe")] } else { vec![id.into()] },
        other => vec![exe(other)],
    }
}
/// (path, on_path) for the first usable executable.
fn locate(id: &str) -> Option<(PathBuf, bool)> {
    for n in names_for(id) { if let Some(p) = process::find_on_path(&n) { if !is_store_stub(&p) { return Some((p, true)); } } }
    for d in known_dirs(id) { for n in names_for(id) { let c = d.join(&n); if c.is_file() { return Some((c, false)); } } }
    None
}
/// The Microsoft Store "python.exe" alias in WindowsApps is a stub that opens the Store, not a real Python.
fn is_store_stub(p: &Path) -> bool { WINDOWS && p.to_string_lossy().to_ascii_lowercase().contains("\\windowsapps\\") }

fn version_of(text: &str) -> Option<String> { Regex::new(r"(\d+)\.(\d+)(?:\.(\d+))?").unwrap().captures(text).map(|c| format!("{}.{}.{}", &c[1], &c[2], c.get(3).map(|m| m.as_str()).unwrap_or("0"))) }
fn probe_args(id: &str) -> Vec<&'static str> { match id { "python" => vec!["--version"], _ => vec!["--version"] } }

// ─────────── project requirements ───────────
#[derive(Clone)]
struct Req { tool: &'static str, range: Option<String>, reason: String, source: String }
fn read(p: &Path) -> Option<String> { fs::read_to_string(p).ok() }

fn requirements(root: &Path) -> Vec<Req> {
    let mut out: Vec<Req> = vec![Req { tool: "git", range: None, reason: "Every repository operation uses Git.".into(), source: "Source Control".into() }];
    let mut dirs = vec![]; crate::deps::find_dirs(root, root, "package.json", 0, &mut dirs);
    let mut tauri = false;
    for d in &dirs {
        let rel = d.strip_prefix(root).unwrap_or(d).to_string_lossy().replace('\\', "/"); let at = |f: &str| if rel.is_empty() { f.to_string() } else { format!("{rel}/{f}") };
        let Some(pj) = read(&d.join("package.json")).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        let mut node_range = pj["engines"]["node"].as_str().map(String::from); let mut src = at("package.json (engines.node)");
        for f in [".nvmrc", ".node-version"] { if node_range.is_none() { if let Some(t) = read(&d.join(f)) { let t = t.trim().trim_start_matches('v').to_string(); if !t.is_empty() && t.chars().next().unwrap().is_ascii_digit() { node_range = Some(if t.matches('.').count() >= 2 { format!("={t}") } else { format!("{}.x", t) }); src = at(f); } } } }
        out.push(Req { tool: "node", range: node_range, reason: "package.json projects run on Node.js.".into(), source: src });
        let pm_field = pj["packageManager"].as_str().unwrap_or(""); let pm = pm_field.split('@').next().unwrap_or("");
        let lock_pm = if d.join("pnpm-lock.yaml").is_file() { "pnpm" } else if d.join("yarn.lock").is_file() { "yarn" } else { "npm" };
        let pm = if ["pnpm", "yarn", "npm"].contains(&pm) { pm } else { lock_pm };
        let (range, src) = match (pm_field.split_once('@'), pj["engines"][pm].as_str()) { (Some((n, v)), _) if n == pm => (Some(format!("={}", v.split('+').next().unwrap_or(v))), at("package.json (packageManager)")), (_, Some(e)) => (Some(e.to_string()), at(&format!("package.json (engines.{pm})"))), _ => (None, at("lockfile / default")) };
        out.push(Req { tool: match pm { "pnpm" => "pnpm", "yarn" => "yarn", _ => "npm" }, range, reason: format!("{pm} installs this project's JavaScript dependencies."), source: src });
        if d.join("src-tauri").join("tauri.conf.json").is_file() || d.join("tauri.conf.json").is_file() { tauri = true; }
    }
    let mut cdirs = vec![]; crate::deps::find_dirs(root, root, "Cargo.toml", 0, &mut cdirs);
    if !cdirs.is_empty() {
        let mut rng: Option<(String, String)> = None; let mut chan: Option<(String, String)> = None;
        for d in &cdirs { if let Some(t) = read(&d.join("Cargo.toml")).and_then(|t| toml::from_str::<toml::Table>(&t).ok()) { if let Some(rv) = t.get("package").and_then(|p| p.get("rust-version")).and_then(|v| v.as_str()) { rng = Some((format!(">={rv}"), "Cargo.toml (rust-version)".into())); } } }
        for base in std::iter::once(root.to_path_buf()).chain(cdirs.iter().cloned()) { for f in ["rust-toolchain.toml", "rust-toolchain"] { if let Some(t) = read(&base.join(f)) { let ch = toml::from_str::<toml::Table>(&t).ok().and_then(|x| x.get("toolchain").and_then(|y| y.get("channel")).and_then(|c| c.as_str().map(String::from))).unwrap_or_else(|| t.trim().to_string()); if !ch.is_empty() { chan = Some((ch, f.to_string())); } } } }
        let (range, src) = match (&rng, &chan) { (_, Some((c, f))) if c.chars().next().unwrap().is_ascii_digit() => (Some(format!("={}", if c.matches('.').count() == 1 { format!("{c}.0") } else { c.clone() })), f.clone()), (Some((r, s)), _) => (Some(r.clone()), s.clone()), _ => (None, "Cargo.toml".into()) };
        for (t, why) in [("rustup", "rustup installs and selects Rust toolchains."), ("rustc", "The Rust compiler builds the Rust crates."), ("cargo", "Cargo builds and tests Rust crates.")] { out.push(Req { tool: t, range: if t == "rustup" { None } else { range.clone() }, reason: why.into(), source: src.clone() }); }
        if let Some((c, f)) = &chan { if !c.chars().next().unwrap().is_ascii_digit() { out.push(Req { tool: "rust_channel", range: Some(c.clone()), reason: format!("{f} pins the toolchain channel."), source: f.clone() }); } }
        if WINDOWS { out.push(Req { tool: "msvc", range: None, reason: "The default Rust target on Windows links with the Microsoft C++ build tools.".into(), source: "Cargo.toml projects on Windows".into() }); out.push(Req { tool: "winsdk", range: None, reason: "The MSVC linker needs the Windows SDK libraries.".into(), source: "Cargo.toml projects on Windows".into() }); }
    }
    if tauri { out.push(Req { tool: "rust_channel_dummy", range: None, reason: String::new(), source: String::new() }); if WINDOWS { out.push(Req { tool: "webview2", range: None, reason: "Tauri apps render with Microsoft Edge WebView2.".into(), source: "tauri.conf.json".into() }); } }
    out.retain(|r| r.tool != "rust_channel_dummy");
    if dirs_have(root, "requirements.txt") || dirs_have(root, "pyproject.toml") {
        let range = ["pyproject.toml"].iter().find_map(|f| read(&root.join(f))).and_then(|t| toml::from_str::<toml::Table>(&t).ok()).and_then(|t| t.get("project").and_then(|p| p.get("requires-python")).and_then(|v| v.as_str().map(String::from)));
        out.push(Req { tool: "python", range, reason: "Python manifests were found.".into(), source: "pyproject.toml / requirements.txt".into() });
    }
    out
}
fn dirs_have(root: &Path, f: &str) -> bool { let mut v = vec![]; crate::deps::find_dirs(root, root, f, 0, &mut v); !v.is_empty() }

fn label(id: &str) -> &'static str { match id { "git" => "Git", "node" => "Node.js", "npm" => "npm", "pnpm" => "pnpm", "yarn" => "Yarn", "cargo" => "Cargo", "rustc" => "Rust compiler (rustc)", "rustup" => "rustup", "python" => "Python", "msvc" => "Microsoft C++ Build Tools", "winsdk" => "Windows SDK", "webview2" => "Microsoft Edge WebView2 Runtime", "winget" => "Windows Package Manager (winget)", _ => "Tool" } }

/// Does `ver` satisfy `range`? None when the range form is not evaluable.
fn satisfies(id: &str, range: &str, ver: &str) -> Option<bool> {
    if id == "python" { let v = semver::Version::parse(ver).ok()?; let r = semver::VersionReq::parse(&range.replace(' ', "").replace("~=", "^")).ok()?; return Some(r.matches(&v)); }
    if matches!(id, "cargo" | "rustc") { let v = semver::Version::parse(ver).ok()?; let r = semver::VersionReq::parse(range).ok()?; return Some(r.matches(&v)); }
    crate::deps::npm_req_ok(range, ver)
}
const MIN_SUPPORTED: &[(&str, &str)] = &[("node", "18.0.0"), ("git", "2.30.0"), ("python", "3.9.0")];

// ─────────── detection ───────────
fn detect_one(root: &Path, id: &str, reqs: &[&Req]) -> Value {
    let range = reqs.iter().find_map(|r| r.range.clone());
    let required_by: Vec<Value> = reqs.iter().map(|r| json!({ "reason": r.reason, "source": r.source, "range": r.range })).collect();
    let mut v = json!({ "id": id, "label": label(id), "required": !reqs.is_empty(), "range": range, "required_by": required_by, "state": "missing", "version": null, "location": null, "on_path": null, "detail": "" });
    let set = |v: &mut Value, state: &str, detail: String| { v["state"] = json!(state); v["detail"] = json!(detail); };
    match id {
        "msvc" | "winsdk" | "webview2" | "winget" => {
            if !WINDOWS { set(&mut v, "not_required", format!("{} applies to Windows only.", label(id))); return v; }
            let (found, ver, loc) = win_component(id);
            match found { Some(true) => { v["version"] = json!(ver); v["location"] = json!(loc); set(&mut v, "ok", "Detected from the installer metadata.".into()); } Some(false) => set(&mut v, "missing", "No installation was found in the registry or the standard folders.".into()), None => set(&mut v, "detection_failed", "The detection command could not run.".into()) }
            return v;
        }
        "rust_channel" => return v,
        _ => {}
    }
    let Some((path, on_path)) = locate(id) else { set(&mut v, "missing", format!("{} was not found on PATH or in its standard install folders.", label(id))); return v; };
    v["location"] = json!(path.display().to_string()); v["on_path"] = json!(on_path);
    let args = probe_args(id); let p: Probe = process::probe(root, &path.to_string_lossy(), &args, 12);
    if !p.found { set(&mut v, "detection_failed", "The executable was found but could not be started.".into()); return v; }
    let low = p.full.to_ascii_lowercase();
    if !p.ok {
        if matches!(id, "cargo" | "rustc") && (low.contains("no default toolchain") || low.contains("no installed toolchain") || low.contains("rustup could not choose") || low.contains("is not installed")) {
            set(&mut v, "installed_unconfigured", format!("{} is the rustup launcher, but no Rust toolchain is installed or selected. Install a toolchain (rustup default stable). Output: {}", label(id), p.output));
        } else { set(&mut v, "detection_failed", format!("`{} --version` failed: {}", id, p.output)); }
        return v;
    }
    let Some(ver) = version_of(&p.output).or_else(|| version_of(&p.full)) else { set(&mut v, "version_unknown", format!("It runs, but its version could not be read from: {}", p.output)); return v; };
    v["version"] = json!(ver);
    let mut state = "ok"; let mut detail = format!("{} {}", label(id), ver);
    if let Some(r) = &range { match satisfies(id, r, &ver) { Some(true) => detail.push_str(&format!(" satisfies {r}.")), Some(false) => { state = "incompatible"; detail = format!("{ver} does not satisfy the project requirement {r}."); } None => detail.push_str(&format!(" (the requirement {r} could not be evaluated offline).")) } }
    if state == "ok" { if let Some((_, min)) = MIN_SUPPORTED.iter().find(|(t, _)| *t == id) { if let (Ok(a), Ok(b)) = (semver::Version::parse(&ver), semver::Version::parse(min)) { if a < b { state = "outdated"; detail = format!("{ver} works but is older than the oldest version this app recommends ({min})."); } } } }
    if state == "ok" && !on_path { state = "installed_not_on_path"; detail = format!("{} {ver} is installed at {} but its folder is not on PATH, so other programs (and a plain terminal) cannot find it.", label(id), path.display()); }
    set(&mut v, state, detail); v
}

/// (found?, version, location) for Windows-only components.
fn win_component(id: &str) -> (Option<bool>, String, String) {
    match id {
        "webview2" => {
            const G: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
            for key in [format!("HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{G}"), format!("HKLM\\SOFTWARE\\Microsoft\\EdgeUpdate\\Clients\\{G}"), format!("HKCU\\Software\\Microsoft\\EdgeUpdate\\Clients\\{G}")] {
                if let Some(pv) = reg_value(&key, "pv") { let pv = pv.trim().to_string(); if !pv.is_empty() && pv != "0.0.0.0" { return (Some(true), pv, key); } }
            }
            for b in [env_dir("ProgramFiles(x86)"), env_dir("ProgramFiles")].into_iter().flatten() { let d = b.join("Microsoft").join("EdgeWebView").join("Application"); if let Ok(rd) = fs::read_dir(&d) { for e in rd.flatten() { if e.path().join("msedgewebview2.exe").is_file() { return (Some(true), e.file_name().to_string_lossy().to_string(), d.display().to_string()); } } } }
            (Some(false), String::new(), String::new())
        }
        "msvc" => {
            let vw = env_dir("ProgramFiles(x86)").map(|p| p.join("Microsoft Visual Studio").join("Installer").join("vswhere.exe")).filter(|p| p.is_file());
            let Some(vw) = vw else { return (Some(false), String::new(), String::new()) };
            let p = process::probe(Path::new("."), &vw.to_string_lossy(), &["-products", "*", "-latest", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"], 20);
            if p.ok && !p.output.trim().is_empty() { let v = process::probe(Path::new("."), &vw.to_string_lossy(), &["-products", "*", "-latest", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationVersion"], 20); (Some(true), v.output, p.output) } else if p.found { (Some(false), String::new(), String::new()) } else { (None, String::new(), String::new()) }
        }
        "winsdk" => {
            for key in ["HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Microsoft SDKs\\Windows\\v10.0", "HKLM\\SOFTWARE\\Microsoft\\Microsoft SDKs\\Windows\\v10.0"] { if let Some(dir) = reg_value(key, "InstallationFolder") { let ver = reg_value(key, "ProductVersion").unwrap_or_default(); if Path::new(&dir).is_dir() { return (Some(true), ver, dir); } } }
            if let Some(b) = env_dir("ProgramFiles(x86)") { let inc = b.join("Windows Kits").join("10").join("Include"); if let Ok(rd) = fs::read_dir(&inc) { if let Some(e) = rd.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("10.")).max_by_key(|e| e.file_name()) { return (Some(true), e.file_name().to_string_lossy().to_string(), inc.display().to_string()); } } }
            (Some(false), String::new(), String::new())
        }
        "winget" => match process::find_on_path("winget.exe").or_else(|| env_dir("LOCALAPPDATA").map(|l| l.join("Microsoft").join("WindowsApps").join("winget.exe")).filter(|p| p.is_file())) { Some(p) => (Some(true), String::new(), p.display().to_string()), None => (Some(false), String::new(), String::new()) },
        _ => (None, String::new(), String::new()),
    }
}

/// Whole-repository environment report: every tool the projects need, in dependency order.
pub fn report(root: &Path) -> Value {
    let reqs = requirements(root);
    let order = ["git", "node", "npm", "pnpm", "yarn", "rustup", "rustc", "cargo", "python", "msvc", "winsdk", "webview2"];
    let mut tools = vec![];
    for id in order { let rs: Vec<&Req> = reqs.iter().filter(|r| r.tool == id).collect(); if rs.is_empty() { continue; } tools.push(detect_one(root, id, &rs)); }
    if let Some(ch) = reqs.iter().find(|r| r.tool == "rust_channel") { if let Some(t) = tools.iter_mut().find(|t| t["id"] == "rustc") { t["detail"] = json!(format!("{} {}", t["detail"].as_str().unwrap_or(""), format!("The project pins the channel '{}' ({}).", ch.range.clone().unwrap_or_default(), ch.source)).trim().to_string()); } }
    let winget = detect_one(root, "winget", &[]);
    let mut v = json!({ "tools": tools, "winget": winget, "platform": if WINDOWS { "windows" } else { std::env::consts::OS }, "ready": true, "blocking": [], "setup_order": [] });
    let bad: Vec<String> = v["tools"].as_array().unwrap().iter().filter(|t| !matches!(t["state"].as_str(), Some("ok" | "not_required" | "outdated"))).map(|t| t["id"].as_str().unwrap_or("").to_string()).collect();
    v["ready"] = json!(bad.is_empty()); v["blocking"] = json!(bad);
    v["setup_order"] = json!(order.iter().filter(|id| bad.iter().any(|b| b == *id)).collect::<Vec<_>>());
    v
}

/// Re-detect a single tool after an installation, with PATH refreshed first. Reports what the installer really achieved.
pub fn verify(root: &Path, id: &str, extra_dirs: &[PathBuf]) -> Value {
    let mut dirs: Vec<PathBuf> = extra_dirs.to_vec(); for d in known_dirs(id) { if d.is_dir() { dirs.push(d); } }
    let added = process::refresh_session_path(&dirs);
    let reqs = requirements(root); let rs: Vec<&Req> = reqs.iter().filter(|r| r.tool == id).collect();
    let mut t = detect_one(root, id, &rs);
    let state = t["state"].as_str().unwrap_or("").to_string();
    let note = match state.as_str() {
        "ok" => "Verified: the tool runs and meets the requirement.".to_string(),
        "installed_not_on_path" => "The tool is installed but its folder is not on the system PATH. Use 'Add to PATH' (with confirmation) or restart the app after the installer updated PATH.".to_string(),
        "missing" => "The installer finished but the tool is still not found. If Windows asked for permission and it was declined, or the installer needs a restart, run Rescan after restarting.".to_string(),
        "incompatible" => "The tool is installed but does not meet the project requirement.".to_string(),
        _ => "See the detail for what could not be verified.".to_string(),
    };
    t["note"] = json!(note); t["path_added_to_session"] = json!(added.iter().map(|p| p.display().to_string()).collect::<Vec<_>>());
    t["restart_needed"] = json!(state != "ok" && WINDOWS && state != "incompatible");
    t
}

// ─────────── installation plans ───────────
fn rust_triple() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) { ("windows", "x86_64") => "x86_64-pc-windows-msvc", ("windows", "aarch64") => "aarch64-pc-windows-msvc", ("macos", "aarch64") => "aarch64-apple-darwin", ("macos", _) => "x86_64-apple-darwin", (_, "aarch64") => "aarch64-unknown-linux-gnu", _ => "x86_64-unknown-linux-gnu" }
}
pub fn rustup_url() -> String { format!("https://static.rust-lang.org/rustup/dist/{}/rustup-init{}", rust_triple(), if WINDOWS { ".exe" } else { "" }) }

/// Describe exactly what installing `id` would do. `data_dir` is where verified installers are stored; `sandbox` (tests only)
/// redirects Rust's CARGO_HOME/RUSTUP_HOME into an isolated folder so the real installation can be exercised safely.
pub fn install_plan(root: &Path, data_dir: &Path, id: &str, sandbox: Option<&Path>) -> Value {
    let reqs = requirements(root); let range = reqs.iter().filter(|r| r.tool == id).find_map(|r| r.range.clone());
    let winget = detect_one(root, "winget", &[]); let have_winget = winget["state"] == "ok";
    let req_text = range.clone().unwrap_or_else(|| "any version that works with the project".into());
    let mut plan = json!({ "tool": id, "label": label(id), "required": req_text, "available": true, "unavailable_reason": null, "network": true, "admin": false, "steps": [], "changes": [], "restart": "A new terminal (or restarting this app) may be needed to see PATH changes; this app refreshes its own PATH after verification.", "prerequisites": [] });
    let step_run = |program: String, args: Vec<String>, env: Vec<(String, String)>| json!({ "type": "run", "program": program, "args": args, "env": env.iter().map(|(k, v)| (k.clone(), json!(v))).collect::<serde_json::Map<String, Value>>(), "display": format!("{} {}", program, args.iter().map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() }).collect::<Vec<_>>().join(" ")) });
    let manual = |plan: &mut Value, url: &str, why: &str| { plan["mechanism"] = json!("manual"); plan["source"] = json!({ "name": "Official download page", "url": url }); plan["proposed"] = json!("see the official page"); plan["steps"] = json!([{ "type": "open", "url": url, "display": format!("Open {url} in your browser") }]); plan["destination"] = json!("chosen by the official installer"); plan["changes"] = json!([why]); };
    let winget_step = |pid: &str, extra: &[&str]| { let mut a: Vec<String> = vec!["install".into(), "--id".into(), pid.into(), "-e".into(), "--source".into(), "winget".into(), "--accept-package-agreements".into(), "--accept-source-agreements".into()]; a.extend(extra.iter().map(|s| s.to_string())); step_run("winget".into(), a, vec![]) };
    match id {
        "rustup" | "rustc" | "cargo" => {
            let (cur, _) = (locate("rustup"), 0);
            if cur.is_some() && sandbox.is_none() && id != "rustup" {
                // rustup exists: only a toolchain is missing.
                let ch = reqs.iter().find(|r| r.tool == "rust_channel").and_then(|r| r.range.clone()).unwrap_or_else(|| "stable".into());
                plan["mechanism"] = json!("rustup"); plan["source"] = json!({ "name": "Rust project (rustup)", "url": "https://rust-lang.org/tools/install/" }); plan["proposed"] = json!(format!("toolchain {ch}"));
                plan["destination"] = json!("rustup's toolchain folder (~/.rustup)"); plan["changes"] = json!([format!("Downloads and installs the {ch} Rust toolchain and makes it the default.")]);
                plan["steps"] = json!([step_run("rustup".into(), vec!["toolchain".into(), "install".into(), ch.clone()], vec![]), step_run("rustup".into(), vec!["default".into(), ch], vec![])]);
            } else if cur.is_some() && sandbox.is_none() { plan["available"] = json!(false); plan["unavailable_reason"] = json!("rustup is already installed."); }
            else {
                let ch = reqs.iter().find(|r| r.tool == "rust_channel").and_then(|r| r.range.clone()).unwrap_or_else(|| "stable".into());
                let url = rustup_url(); let file = data_dir.join("installers").join(format!("rustup-init{}", if WINDOWS { ".exe" } else { "" }));
                let mut env: Vec<(String, String)> = vec![]; let mut args = vec!["-y".to_string(), "--default-toolchain".into(), ch.clone(), "--profile".into(), "minimal".into()];
                let dest = match sandbox { Some(s) => { env.push(("CARGO_HOME".into(), s.join("cargo").display().to_string())); env.push(("RUSTUP_HOME".into(), s.join("rustup").display().to_string())); args.push("--no-modify-path".into()); s.display().to_string() } None => format!("{} (rustup-init default: ~/.cargo and ~/.rustup)", home().map(|h| h.display().to_string()).unwrap_or_default()) };
                plan["mechanism"] = json!("official installer (rustup-init)"); plan["source"] = json!({ "name": "static.rust-lang.org (official Rust distribution)", "url": url });
                plan["proposed"] = json!(format!("rustup + {ch} toolchain (minimal profile)")); plan["destination"] = json!(dest);
                plan["changes"] = json!(["Downloads rustup-init from static.rust-lang.org and verifies its published SHA-256 before running it.", "Installs rustup, cargo and rustc for the current user (no administrator rights).", if sandbox.is_some() { "Test mode: installs into an isolated folder and does not change PATH." } else { "Adds the cargo bin folder to your user PATH." }]);
                plan["steps"] = json!([{ "type": "download", "tool": "rustup", "url": url, "display": format!("Download {url} and verify its SHA-256 checksum") }, step_run(file.display().to_string(), args, env)]);
            }
        }
        "node" => {
            if WINDOWS { if have_winget { plan["mechanism"] = json!("winget"); plan["source"] = json!({ "name": "Windows Package Manager, package OpenJS.NodeJS.LTS (official Node.js installer)", "url": "https://nodejs.org/" }); plan["proposed"] = json!("current LTS release"); plan["destination"] = json!("C:\\Program Files\\nodejs"); plan["admin"] = json!(true); plan["changes"] = json!(["Installs Node.js, npm and corepack machine-wide.", "Adds Node.js to the system PATH."]); plan["steps"] = json!([winget_step("OpenJS.NodeJS.LTS", &[])]); if range.is_some() { plan["changes"].as_array_mut().unwrap().push(json!(format!("The project asks for {req_text}; the LTS release is verified against it afterwards."))); } } else { manual(&mut plan, "https://nodejs.org/en/download", "Downloads the official installer from nodejs.org; you run it. winget was not found."); } }
            else { manual(&mut plan, "https://nodejs.org/en/download", "Use your system package manager or the official download page."); }
        }
        "pnpm" | "yarn" | "npm" => {
            let node_ok = locate("node").is_some(); plan["prerequisites"] = json!(["node"]);
            if id == "npm" { manual(&mut plan, "https://nodejs.org/en/download", "npm is installed together with Node.js."); }
            else if !node_ok { plan["available"] = json!(false); plan["unavailable_reason"] = json!("Install Node.js first; this tool is installed with Node.js's own tooling."); }
            else {
                let want = range.as_deref().and_then(|r| r.strip_prefix('=')).map(String::from);
                let spec = want.clone().map(|v| format!("{id}@{v}")).unwrap_or_else(|| format!("{id}@latest"));
                plan["proposed"] = json!(spec.clone()); plan["source"] = json!({ "name": "npm registry (official package)", "url": format!("https://www.npmjs.com/package/{id}") }); plan["destination"] = json!("npm's global folder for the current user");
                if locate("corepack").is_some() && id == "pnpm" || locate("corepack").is_some() && id == "yarn" {
                    plan["mechanism"] = json!("corepack (ships with Node.js)"); plan["changes"] = json!([format!("Enables {id} through corepack and prepares {spec}. Does not touch the project's lockfile.")]);
                    plan["steps"] = json!([step_run("corepack".into(), vec!["enable".into(), id.into()], vec![]), step_run("corepack".into(), vec!["prepare".into(), spec, "--activate".into()], vec![])]);
                } else { plan["mechanism"] = json!("npm install --global"); plan["changes"] = json!([format!("Installs {spec} globally for the current user.")]); plan["steps"] = json!([step_run("npm".into(), vec!["install".into(), "--global".into(), spec], vec![])]); }
            }
        }
        "git" => { if WINDOWS && have_winget { plan["mechanism"] = json!("winget"); plan["source"] = json!({ "name": "Windows Package Manager, package Git.Git (Git for Windows)", "url": "https://git-scm.com/download/win" }); plan["proposed"] = json!("latest Git for Windows"); plan["destination"] = json!("C:\\Program Files\\Git"); plan["admin"] = json!(true); plan["changes"] = json!(["Installs Git for Windows machine-wide and adds it to PATH."]); plan["steps"] = json!([winget_step("Git.Git", &[])]); } else { manual(&mut plan, "https://git-scm.com/download/win", "Downloads Git for Windows from git-scm.com; you run the installer."); } }
        "python" => { if WINDOWS && have_winget { plan["mechanism"] = json!("winget"); plan["source"] = json!({ "name": "Windows Package Manager, package Python.Python.3.12 (python.org installer)", "url": "https://www.python.org/downloads/" }); plan["proposed"] = json!("Python 3.12"); plan["destination"] = json!("%LOCALAPPDATA%\\Programs\\Python"); plan["changes"] = json!(["Installs Python 3.12 for the current user and adds it to PATH."]); plan["steps"] = json!([winget_step("Python.Python.3.12", &[])]); } else { manual(&mut plan, "https://www.python.org/downloads/", "Downloads Python from python.org; you run the installer."); } }
        "msvc" | "winsdk" | "webview2" => {
            if !WINDOWS { plan["available"] = json!(false); plan["unavailable_reason"] = json!("This component is Windows-only."); }
            else if id == "msvc" { if have_winget { plan["mechanism"] = json!("winget (Visual Studio Build Tools installer)"); plan["source"] = json!({ "name": "Microsoft, package Microsoft.VisualStudio.2022.BuildTools", "url": "https://visualstudio.microsoft.com/visual-cpp-build-tools/" }); plan["proposed"] = json!("Build Tools 2022 with the 'Desktop development with C++' workload (includes the Windows SDK)"); plan["destination"] = json!("C:\\Program Files (x86)\\Microsoft Visual Studio\\2022\\BuildTools"); plan["admin"] = json!(true); plan["changes"] = json!(["A large download (several GB) and install of the MSVC compiler/linker and Windows SDK.", "Windows will ask for administrator permission (UAC)."]); plan["restart"] = json!("A Windows restart may be requested by the installer."); plan["steps"] = json!([winget_step("Microsoft.VisualStudio.2022.BuildTools", &["--override", "--passive --norestart --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"])]); } else { manual(&mut plan, "https://visualstudio.microsoft.com/visual-cpp-build-tools/", "Downloads Microsoft's official Build Tools installer; choose 'Desktop development with C++'."); } }
            else if id == "winsdk" { manual(&mut plan, "https://developer.microsoft.com/windows/downloads/windows-sdk/", "The Windows SDK is included with the C++ Build Tools workload; install that, or download the SDK separately here."); }
            else if have_winget { plan["mechanism"] = json!("winget"); plan["source"] = json!({ "name": "Microsoft, package Microsoft.EdgeWebView2Runtime", "url": "https://developer.microsoft.com/microsoft-edge/webview2/" }); plan["proposed"] = json!("Evergreen WebView2 Runtime"); plan["destination"] = json!("C:\\Program Files (x86)\\Microsoft\\EdgeWebView"); plan["admin"] = json!(true); plan["changes"] = json!(["Installs the Microsoft Edge WebView2 Runtime machine-wide."]); plan["steps"] = json!([winget_step("Microsoft.EdgeWebView2Runtime", &[])]); }
            else { manual(&mut plan, "https://developer.microsoft.com/microsoft-edge/webview2/", "Downloads Microsoft's official WebView2 Runtime installer; you run it."); }
        }
        _ => { plan["available"] = json!(false); plan["unavailable_reason"] = json!("No installation plan exists for this tool."); }
    }
    plan["command"] = json!(plan["steps"].as_array().map(|s| s.iter().filter_map(|x| x["display"].as_str().map(String::from)).collect::<Vec<_>>().join("  →  ")).unwrap_or_default());
    plan
}

/// "Add this folder to the user PATH": the exact PowerShell the user confirms. Appends only if absent; never truncates.
pub fn path_plan(dir: &str) -> Value {
    let d = dir.replace('\'', "''");
    let script = format!("$d='{d}'; $p=[Environment]::GetEnvironmentVariable('Path','User'); $parts=@(); if($p){{$parts=$p -split ';' | Where-Object {{ $_ }}}}; if($parts -notcontains $d){{ [Environment]::SetEnvironmentVariable('Path', (($parts + $d) -join ';'), 'User'); 'Added to the user PATH: ' + $d }} else {{ 'Already on the user PATH: ' + $d }}");
    json!({ "available": WINDOWS, "unavailable_reason": if WINDOWS { Value::Null } else { json!("Editing the user PATH is only offered on Windows.") }, "program": "powershell", "args": ["-NoProfile", "-NonInteractive", "-Command", script], "changes": ["Appends the folder to the current user's PATH (HKCU\\Environment). Other entries are kept.", "Existing programs only see it after they are restarted; this app refreshes its own PATH."], "admin": false })
}

/// Download an official installer and verify it against its published SHA-256. Only the listed hosts are allowed.
pub fn download_installer(data_dir: &Path, tool: &str) -> Result<Value, String> {
    if tool != "rustup" { return Err("Only the rustup installer is downloaded by this app; other tools use their own official installers.".into()); }
    let url = rustup_url(); let sha_url = format!("{url}.sha256");
    let host_ok = |u: &str| u.starts_with("https://static.rust-lang.org/");
    if !host_ok(&url) || !host_ok(&sha_url) { return Err("Refusing to download from an unexpected host.".into()); }
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(300))).build().into();
    let sum = agent.get(&sha_url).call().map_err(|e| format!("Could not read the published checksum: {e}"))?.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let want = sum.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
    if want.len() != 64 || !want.chars().all(|c| c.is_ascii_hexdigit()) { return Err("The published checksum was not a SHA-256 value; nothing was downloaded.".into()); }
    let mut body = agent.get(&url).call().map_err(|e| format!("Download failed: {e}"))?;
    let bytes = body.body_mut().with_config().limit(200 * 1024 * 1024).read_to_vec().map_err(|e| format!("Download failed: {e}"))?;
    use sha2::{Digest, Sha256}; let got = format!("{:x}", Sha256::digest(&bytes));
    if got != want { return Err(format!("The downloaded file's SHA-256 ({got}) does not match the published checksum ({want}). It was discarded.")); }
    let dir = data_dir.join("installers"); fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("rustup-init{}", if WINDOWS { ".exe" } else { "" }));
    fs::write(&file, &bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = fs::set_permissions(&file, fs::Permissions::from_mode(0o755)); }
    Ok(json!({ "path": file.display().to_string(), "sha256": got, "verified_against": sha_url, "bytes": bytes.len() }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_parsing() { assert_eq!(version_of("git version 2.43.0.windows.1").as_deref(), Some("2.43.0")); assert_eq!(version_of("v20.11.1").as_deref(), Some("20.11.1")); assert_eq!(version_of("cargo 1.80.0 (abc 2024-01-01)").as_deref(), Some("1.80.0")); assert_eq!(version_of("Python 3.12").as_deref(), Some("3.12.0")); assert_eq!(version_of("none"), None); }
    #[test]
    fn requirements_come_from_project_files() {
        let d = tempfile::tempdir().unwrap(); let r = d.path();
        fs::write(r.join("package.json"), r#"{"name":"a","engines":{"node":">=20 <23"},"packageManager":"pnpm@9.1.0"}"#).unwrap();
        fs::write(r.join("Cargo.toml"), "[package]\nname=\"x\"\nversion=\"0.1.0\"\nrust-version=\"1.77\"\n").unwrap();
        fs::write(r.join("rust-toolchain.toml"), "[toolchain]\nchannel=\"1.82.0\"\n").unwrap();
        let reqs = requirements(r); let get = |t: &str| reqs.iter().find(|x| x.tool == t).and_then(|x| x.range.clone());
        assert_eq!(get("node").as_deref(), Some(">=20 <23")); assert_eq!(get("pnpm").as_deref(), Some("=9.1.0")); assert_eq!(get("rustc").as_deref(), Some("=1.82.0"));
        assert!(satisfies("node", ">=20 <23", "22.1.0") == Some(true) && satisfies("node", ">=20 <23", "18.0.0") == Some(false) && satisfies("pnpm", "=9.1.0", "9.1.0") == Some(true));
        assert_eq!(satisfies("rustc", "=1.82.0", "1.81.0"), Some(false));
    }
    #[test]
    fn plans_describe_everything_and_never_run_anything() {
        let d = tempfile::tempdir().unwrap();
        let p = install_plan(d.path(), d.path(), "node", None);
        for k in ["tool", "required", "mechanism", "source", "steps", "changes", "network", "admin", "restart"] { assert!(!p[k].is_null(), "plan lacks {k}: {p}"); }
        let pnpm = install_plan(d.path(), d.path(), "pnpm", None); if locate("node").is_none() { assert_eq!(pnpm["available"], false); }
        let r = install_plan(d.path(), d.path(), "rustup", Some(d.path()));
        if locate("rustup").is_none() { assert_eq!(r["steps"][0]["type"], "download"); assert!(r["steps"][0]["url"].as_str().unwrap().starts_with("https://static.rust-lang.org/")); assert!(r["changes"].to_string().contains("SHA-256")); }
        assert!(!path_plan("C:\\x'y")["args"][3].as_str().unwrap().contains("C:\\x'y'"), "quotes are escaped");
    }
}
