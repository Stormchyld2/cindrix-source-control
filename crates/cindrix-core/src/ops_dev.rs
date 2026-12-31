//! Environment detection (directive §9) and declarative tasks/sequences (§10). Detection only reads files; tools are
//! only executed from an explicit `env.check_tools`; nothing here installs or changes anything.
use crate::args::Args;
use crate::error::ApiError;
use crate::process;
use crate::service::{Res, Service};
use cindrix_git::CancelToken;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

const SKIP: &[&str] = &["node_modules", ".git", "target", "dist", "build", ".venv", "venv", "__pycache__", ".svelte-kit", "out", "coverage"];
fn read(p: &Path) -> Option<String> { let md = fs::metadata(p).ok()?; if md.len() > 8 * 1024 * 1024 { return None; } fs::read_to_string(p).ok() }
fn rel(root: &Path, p: &Path) -> String { p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/") }

fn node_project(dir: &Path, pj: &Value) -> Value {
    let pm_field = pj["packageManager"].as_str().unwrap_or("").split('@').next().unwrap_or("").to_string();
    let (pm, src) = if ["pnpm", "yarn", "npm"].contains(&pm_field.as_str()) { (pm_field, "packageManager field".to_string()) }
        else if dir.join("pnpm-lock.yaml").is_file() { ("pnpm".into(), "pnpm-lock.yaml".into()) } else if dir.join("yarn.lock").is_file() { ("yarn".into(), "yarn.lock".into()) }
        else if dir.join("package-lock.json").is_file() { ("npm".into(), "package-lock.json".into()) } else { ("npm".into(), "no lockfile found; assuming npm".into()) };
    let lockfile = ["pnpm-lock.yaml", "yarn.lock", "package-lock.json"].iter().find(|f| dir.join(f).is_file()).map(|s| s.to_string());
    let locked = lock_versions(dir, lockfile.as_deref());
    let mut deps = vec![];
    for (key, dev) in [("dependencies", false), ("devDependencies", true), ("optionalDependencies", false)] {
        if let Some(o) = pj[key].as_object() { for (n, r) in o {
            let installed = read(&dir.join("node_modules").join(n).join("package.json")).and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["version"].as_str().map(String::from));
            deps.push(json!({ "name": n, "range": r, "dev": dev, "locked": locked.get(n.as_str()), "installed": installed }));
        } }
    }
    deps.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    let scripts: Vec<Value> = pj["scripts"].as_object().map(|o| o.iter().map(|(k, v)| json!({ "name": k, "command": v })).collect()).unwrap_or_default();
    json!({ "name": pj["name"], "package_manager": pm, "package_manager_source": src, "lockfile": lockfile, "node_modules": dir.join("node_modules").is_dir(), "scripts": scripts, "deps": deps, "engines": pj["engines"], "workspaces": pj["workspaces"] })
}
fn lock_versions(dir: &Path, lock: Option<&str>) -> std::collections::HashMap<String, String> {
    let mut m = std::collections::HashMap::new(); let Some(l) = lock else { return m }; let Some(t) = read(&dir.join(l)) else { return m };
    match l {
        "package-lock.json" => { if let Ok(v) = serde_json::from_str::<Value>(&t) { if let Some(p) = v["packages"].as_object() { for (k, x) in p { if let Some(n) = k.strip_prefix("node_modules/") { if !n.contains("node_modules/") { if let Some(ver) = x["version"].as_str() { m.insert(n.into(), ver.into()); } } } } } } }
        "pnpm-lock.yaml" => { // importers → "." → dependencies/devDependencies → name: {specifier, version}
            let (mut in_imp, mut name): (bool, Option<String>) = (false, None);
            for line in t.lines() {
                if !line.starts_with(' ') && !line.is_empty() { in_imp = line.trim_end() == "importers:"; name = None; continue; }
                if !in_imp { continue; }
                let ind = line.len() - line.trim_start().len(); let tr = line.trim();
                if ind == 6 && tr.ends_with(':') { name = Some(tr.trim_end_matches(':').trim_matches('\'').to_string()); }
                else if ind == 8 && tr.starts_with("version:") { if let Some(n) = name.take() { let v = tr["version:".len()..].trim().trim_matches('\'').split('(').next().unwrap_or("").to_string(); m.entry(n).or_insert(v); } }
            }
        }
        "yarn.lock" => { let mut cur: Vec<String> = vec![]; for line in t.lines() { if !line.starts_with(' ') && line.ends_with(':') && !line.starts_with('#') { cur = line.trim_end_matches(':').split(',').map(|s| { let s = s.trim().trim_matches('"'); s.rsplit_once('@').map(|x| x.0).unwrap_or(s).to_string() }).collect(); } else if let Some(v) = line.trim().strip_prefix("version ") { for n in &cur { m.entry(n.clone()).or_insert(v.trim_matches('"').to_string()); } } } }
        _ => {}
    }
    m
}
fn cargo_project(dir: &Path, t: &str) -> Value {
    let mut section = String::new(); let mut name = None; let mut deps = vec![]; let mut members: Vec<String> = vec![];
    let locked: std::collections::HashMap<String, String> = read(&dir.join("Cargo.lock")).map(|l| { let mut n: Option<String> = None; let mut m = std::collections::HashMap::new(); for line in l.lines() { if line.starts_with("[[package]]") { n = None; } else if let Some(x) = line.strip_prefix("name = ") { n = Some(x.trim_matches('"').into()); } else if let Some(x) = line.strip_prefix("version = ") { if let Some(a) = &n { m.entry(a.clone()).or_insert(x.trim_matches('"').to_string()); } } } m }).unwrap_or_default();
    for line in t.lines() {
        let l = line.trim(); if l.starts_with('#') || l.is_empty() { continue; }
        if l.starts_with('[') { section = l.trim_matches(|c| c == '[' || c == ']').to_string(); continue; }
        if section == "package" { if let Some(x) = l.strip_prefix("name") { if let Some((_, v)) = x.split_once('=') { name = Some(v.trim().trim_matches('"').to_string()); } } }
        if section == "workspace" && l.starts_with("members") { members.extend(l.split('"').skip(1).step_by(2).map(String::from)); }
        let dev = section == "dev-dependencies"; let table = section.ends_with("dependencies") && !section.contains('.') || section == "workspace.dependencies";
        if table { if let Some((n, v)) = l.split_once('=') { let n = n.trim(); let v = v.trim(); let range = if let Some(i) = v.find("version") { v[i..].split('"').nth(1).unwrap_or("*").to_string() } else { v.trim_matches('"').to_string() }; deps.push(json!({ "name": n, "range": range, "dev": dev, "locked": locked.get(n), "installed": null })); } }
    }
    json!({ "name": name, "deps": deps, "lockfile": dir.join("Cargo.lock").is_file().then_some("Cargo.lock"), "workspace_members": members, "locked_packages": locked.len() })
}
fn python_project(dir: &Path) -> Value {
    let mut deps = vec![]; let mut files = vec![];
    if let Some(t) = read(&dir.join("requirements.txt")) { files.push("requirements.txt"); for l in t.lines() { let l = l.trim(); if l.is_empty() || l.starts_with('#') || l.starts_with('-') { continue; } let n: String = l.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-' || *c == '.').collect(); deps.push(json!({ "name": n, "range": l[n.len()..].trim(), "dev": false, "locked": null, "installed": null })); } }
    if let Some(t) = read(&dir.join("pyproject.toml")) { files.push("pyproject.toml"); let mut in_deps = false; for l in t.lines() { let l = l.trim(); if l.starts_with("dependencies") && l.contains('[') { in_deps = true; } if in_deps { for s in l.split('"').skip(1).step_by(2) { let n: String = s.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-' || *c == '.').collect(); if !n.is_empty() { deps.push(json!({ "name": n, "range": s[n.len()..].trim(), "dev": false, "locked": null, "installed": null })); } } if l.contains(']') { in_deps = false; } } } }
    let has_tests = dir.join("tests").is_dir() || dir.join("test").is_dir();
    let venv = [".venv", "venv"].iter().find(|v| dir.join(v).is_dir()).copied();
    let pytest = deps.iter().any(|d| d["name"] == "pytest") || dir.join("pytest.ini").is_file();
    json!({ "files": files, "deps": deps, "venv": venv, "has_tests": has_tests, "pytest": pytest })
}
fn scan(root: &Path, dir: &Path, depth: usize, out: &mut Vec<Value>) {
    let mut kinds = vec![]; let mut node = Value::Null; let mut rust = Value::Null; let mut py = Value::Null;
    if let Some(t) = read(&dir.join("package.json")) { match serde_json::from_str::<Value>(&t) { Ok(pj) => { kinds.push("node"); node = node_project(dir, &pj); } Err(e) => { kinds.push("node"); node = json!({ "error": format!("package.json could not be read: {e}") }); } } }
    if let Some(t) = read(&dir.join("Cargo.toml")) { kinds.push("rust"); rust = cargo_project(dir, &t); }
    if dir.join("requirements.txt").is_file() || dir.join("pyproject.toml").is_file() { kinds.push("python"); py = python_project(dir); }
    let tauri = dir.join("src-tauri").join("tauri.conf.json").is_file() || dir.join("tauri.conf.json").is_file();
    if !kinds.is_empty() { out.push(json!({ "dir": rel(root, dir), "kinds": kinds, "node": node, "rust": rust, "python": py, "tauri": tauri })); }
    if depth >= 3 { return; }
    let Ok(rd) = fs::read_dir(dir) else { return }; let mut subs: Vec<_> = rd.flatten().filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false)).collect(); subs.sort_by_key(|e| e.file_name());
    for e in subs { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with('.') || SKIP.contains(&n.as_str()) { continue; } scan(root, &e.path(), depth + 1, out); }
}
impl Service {
    pub(crate) fn dev_op(&self, op: &str, a: &Args, _c: CancelToken) -> Res {
        match op {
            "env.scan" => { let root = self.resolve_path(a)?; let mut v = vec![]; scan(&root, &root, 0, &mut v); Ok(json!({ "projects": v })) }
            "env.deps" => { let root = self.resolve_path(a)?; Ok(json!({ "cargo": crate::deps::cargo_graph(&root), "node": crate::deps::node_graph(&root) })) }
            "env.deps_children" => {
                let root = self.resolve_path(a)?; let (dir, id) = (a.s("dir")?, a.s("id")?);
                if dir.contains("..") { return Err(ApiError::invalid("The folder must be inside the repository.")); }
                match a.s("kind")?.as_str() { "cargo" => Ok(crate::deps::cargo_children(&root, &dir, &id)), "node" => Ok(crate::deps::node_children(&root, &dir, &id)), _ => Err(ApiError::invalid("kind must be cargo or node")) }
            }
            "env.toolchain" => { let root = self.resolve_path(a)?; Ok(crate::toolchain::report(&root)) }
            "env.install_plan" => {
                let root = self.resolve_path(a)?; let sandbox = a.os("sandbox_dir").map(std::path::PathBuf::from);
                Ok(crate::toolchain::install_plan(&root, &self.cfg.data_dir, &a.s("tool")?, sandbox.as_deref()))
            }
            "env.download_installer" => {
                // Network access only on this explicit call; the result is verified against the publisher's SHA-256.
                if !a.b("confirmed") { return Err(ApiError::new("confirmation_required", "Downloading an installer needs explicit confirmation.")); }
                crate::toolchain::download_installer(&self.cfg.data_dir, &a.s("tool")?).map_err(|m| ApiError::new("download_failed", m))
            }
            "env.verify_tool" => {
                let root = self.resolve_path(a)?; let extra: Vec<std::path::PathBuf> = a.strs("extra_path").into_iter().map(std::path::PathBuf::from).collect();
                Ok(crate::toolchain::verify(&root, &a.s("tool")?, &extra))
            }
            "env.path_plan" => Ok(crate::toolchain::path_plan(&a.s("dir")?)),
            "tasks.get" => { let id = a.s("repo")?; let p = self.cfg.data_dir.join("tasks").join(format!("{}.json", safe(&id))); match fs::read_to_string(&p) { Ok(t) => Ok(serde_json::from_str::<Value>(&t).map(|v| json!({ "tasks": v["tasks"].clone(), "sequences": v["sequences"].clone() })).unwrap_or(json!({ "tasks": [], "sequences": [], "warning": "The saved task list could not be read and was ignored." }))), Err(_) => Ok(json!({ "tasks": [], "sequences": [] })) } }
            "tasks.set" => {
                let id = a.s("repo")?; let tasks = a.raw("tasks").cloned().unwrap_or(json!([])); let seqs = a.raw("sequences").cloned().unwrap_or(json!([]));
                validate_tasks(&tasks, &seqs)?;
                let dir = self.cfg.data_dir.join("tasks"); fs::create_dir_all(&dir).map_err(|e| ApiError::new("io", format!("The task list could not be saved: {e}")))?;
                let p = dir.join(format!("{}.json", safe(&id))); let tmp = dir.join(format!("{}.json.tmp", safe(&id)));
                fs::write(&tmp, serde_json::to_vec_pretty(&json!({ "tasks": tasks, "sequences": seqs })).unwrap()).and_then(|_| fs::rename(&tmp, &p)).map_err(|e| ApiError::new("io", format!("The task list could not be saved: {e}")))?;
                Ok(json!({ "ok": true }))
            }
            _ => Err(ApiError::invalid(format!("unknown operation '{op}'"))),
        }
    }
}
fn safe(s: &str) -> String { s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect() }
fn validate_tasks(tasks: &Value, seqs: &Value) -> Result<(), ApiError> {
    let t = tasks.as_array().ok_or_else(|| ApiError::invalid("tasks must be a list"))?; let s = seqs.as_array().ok_or_else(|| ApiError::invalid("sequences must be a list"))?;
    if t.len() > 200 || s.len() > 100 { return Err(ApiError::invalid("Too many tasks or sequences.")); }
    let mut ids = std::collections::HashSet::new();
    for x in t {
        let id = x["id"].as_str().unwrap_or(""); let name = x["name"].as_str().unwrap_or("").trim();
        if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') { return Err(ApiError::invalid("A task has an invalid id.")); }
        if !ids.insert(id.to_string()) { return Err(ApiError::invalid(format!("Two tasks share the id '{id}'."))); }
        if name.is_empty() || name.len() > 80 { return Err(ApiError::invalid("Every task needs a name of up to 80 characters.")); }
        let has_prog = x["program"].as_str().map(|p| !p.trim().is_empty()).unwrap_or(false); let has_cmd = x["command"].as_str().map(|p| !p.trim().is_empty()).unwrap_or(false);
        if !has_prog && !has_cmd { return Err(ApiError::invalid(format!("Task '{name}' has nothing to run."))); }
        if let Some(c) = x["cwd"].as_str() { let c = c.replace('\\', "/"); if c.starts_with('/') || c.contains("..") || c.contains(':') || c.split('/').any(|p| p.eq_ignore_ascii_case(".git")) { return Err(ApiError::invalid(format!("Task '{name}' has a working folder outside the repository."))); } }
    }
    for x in s {
        let name = x["name"].as_str().unwrap_or("").trim(); if name.is_empty() || name.len() > 80 { return Err(ApiError::invalid("Every sequence needs a name.")); }
        for st in x["steps"].as_array().unwrap_or(&vec![]) { let r = st.as_str().unwrap_or(""); if !ids.contains(r) { return Err(ApiError::invalid(format!("Sequence '{name}' refers to a task that does not exist."))); } }
    }
    Ok(())
}
