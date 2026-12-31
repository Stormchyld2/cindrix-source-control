//! Dependency analysis for the Environment page (owner finding §8). Read-only: parses manifests and lockfiles and looks at
//! the installed folders; it never runs a package manager. Every dependency keeps its provenance separate:
//! *declared* (manifest), *resolved/locked* (lockfile relationship, not a name lookup), *installed* (what is on disk),
//! and a compatibility verdict that is only "incompatible"/"missing" when there is evidence.
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

const SKIP: &[&str] = &["node_modules", ".git", "target", "dist", "build", ".venv", "venv", "__pycache__", ".svelte-kit", "out", "coverage"];
const MAX_DEPTH: usize = 5;
const MAX_CHILDREN: usize = 400;

fn read(p: &Path) -> Option<String> { let md = fs::metadata(p).ok()?; if md.len() > 32 * 1024 * 1024 { return None; } fs::read_to_string(p).ok() }
fn rel(root: &Path, p: &Path) -> String { let r = p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/"); if r.is_empty() { ".".into() } else { r } }
pub(crate) fn find_dirs(root: &Path, dir: &Path, file: &str, depth: usize, out: &mut Vec<PathBuf>) {
    if dir.join(file).is_file() { out.push(dir.to_path_buf()); }
    if depth >= MAX_DEPTH { return; }
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut subs: Vec<_> = rd.flatten().filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false)).collect();
    subs.sort_by_key(|e| e.file_name());
    for e in subs { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with('.') || SKIP.contains(&n.as_str()) { continue; } find_dirs(root, &e.path(), file, depth + 1, out); }
}

// ───────────────────────────── Cargo ─────────────────────────────

/// Expand a workspace member pattern (`crates/*`, `tools/foo`, `a/*/b`) to directories that contain a Cargo.toml.
fn expand_pattern(base: &Path, pat: &str) -> Vec<PathBuf> {
    let mut cur = vec![base.to_path_buf()];
    for seg in pat.replace('\\', "/").split('/').filter(|s| !s.is_empty() && *s != ".") {
        let mut next = vec![];
        for d in &cur {
            if seg.contains('*') || seg.contains('?') {
                let re = format!("^{}$", regex::escape(seg).replace("\\*", ".*").replace("\\?", "."));
                let Ok(re) = regex::Regex::new(&re) else { continue };
                if let Ok(rd) = fs::read_dir(d) { for e in rd.flatten() { if e.file_type().map(|t| t.is_dir()).unwrap_or(false) && re.is_match(&e.file_name().to_string_lossy()) { next.push(e.path()); } } }
            } else if seg == ".." { next.push(d.join("..")); } else { next.push(d.join(seg)); }
        }
        cur = next;
    }
    cur.into_iter().filter(|p| p.join("Cargo.toml").is_file()).collect()
}
fn norm(p: &Path) -> PathBuf { fs::canonicalize(p).map(|c| cindrix_git::simplify_path(&c)).unwrap_or_else(|_| p.to_path_buf()) }

struct Lock { pkgs: Vec<LockPkg>, by_name: HashMap<String, Vec<usize>> }
struct LockPkg { name: String, version: String, source: Option<String>, deps: Vec<String> }
fn parse_lock(t: &str) -> Option<Lock> {
    let v: toml::Table = toml::from_str(t).ok()?;
    let arr = v.get("package")?.as_array()?;
    let mut pkgs = vec![]; let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
    for p in arr {
        let (Some(n), Some(ver)) = (p.get("name").and_then(|x| x.as_str()), p.get("version").and_then(|x| x.as_str())) else { continue };
        let deps = p.get("dependencies").and_then(|d| d.as_array()).map(|d| d.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        by_name.entry(n.to_string()).or_default().push(pkgs.len());
        pkgs.push(LockPkg { name: n.into(), version: ver.into(), source: p.get("source").and_then(|x| x.as_str()).map(String::from), deps });
    }
    Some(Lock { pkgs, by_name })
}
impl Lock {
    /// Resolve one lockfile dependency string (`name`, `name 1.2.3`, `name 1.2.3 (registry+…)`) to a package index.
    fn resolve(&self, s: &str) -> Option<usize> {
        let mut it = s.split_whitespace(); let name = it.next()?; let ver = it.next();
        let c = self.by_name.get(name)?;
        match ver { Some(v) => c.iter().copied().find(|&i| self.pkgs[i].version == v), None => if c.len() == 1 { Some(c[0]) } else { None } }
    }
    fn id(&self, i: usize) -> String { format!("{} {}", self.pkgs[i].name, self.pkgs[i].version) }
    fn find_id(&self, id: &str) -> Option<usize> { let (n, v) = id.split_once(' ')?; self.by_name.get(n)?.iter().copied().find(|&i| self.pkgs[i].version == v) }
    fn local_pkg(&self, name: &str, version: &str) -> Option<usize> { self.by_name.get(name)?.iter().copied().find(|&i| self.pkgs[i].version == version && self.pkgs[i].source.is_none()) }
}
fn cargo_home() -> Option<PathBuf> {
    std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(|h| PathBuf::from(h).join(".cargo")))
}
fn crate_downloaded(name: &str, version: &str) -> Option<bool> {
    let src = cargo_home()?.join("registry").join("src");
    if !src.is_dir() { return Some(false); }
    let want = format!("{name}-{version}");
    Some(fs::read_dir(&src).ok()?.flatten().any(|e| e.path().join(&want).is_dir()))
}
fn cargo_req_ok(req: &str, ver: &str) -> Option<bool> {
    let r = semver::VersionReq::parse(req).ok()?; let v = semver::Version::parse(ver).ok()?; Some(r.matches(&v))
}

struct CDep { name: String, crate_name: String, kind: &'static str, target: Option<String>, req: Option<String>, path: Option<String>, git: bool, optional: bool, features: Vec<String>, inherited: bool }
fn dep_tables<'a>(t: &'a toml::Table, kind: &'static str, key: &str, target: Option<String>, out: &mut Vec<(&'static str, Option<String>, &'a toml::Table)>) {
    if let Some(x) = t.get(key).and_then(|v| v.as_table()) { out.push((kind, target, x)); }
}
fn collect_deps(manifest: &toml::Table, ws_deps: &toml::Table) -> Vec<CDep> {
    let mut tables = vec![];
    for (k, key) in [("normal", "dependencies"), ("dev", "dev-dependencies"), ("build", "build-dependencies")] { dep_tables(manifest, k, key, None, &mut tables); }
    if let Some(tg) = manifest.get("target").and_then(|t| t.as_table()) {
        for (cfg, v) in tg { if let Some(vt) = v.as_table() { for (k, key) in [("normal", "dependencies"), ("dev", "dev-dependencies"), ("build", "build-dependencies")] { dep_tables(vt, k, key, Some(cfg.clone()), &mut tables); } } }
    }
    let mut out = vec![];
    for (kind, target, tbl) in tables {
        for (name, val) in tbl {
            let mut d = CDep { name: name.clone(), crate_name: name.clone(), kind, target: target.clone(), req: None, path: None, git: false, optional: false, features: vec![], inherited: false };
            let mut apply = |t: &toml::Table, d: &mut CDep| {
                if let Some(v) = t.get("version").and_then(|x| x.as_str()) { d.req = Some(v.to_string()); }
                if let Some(p) = t.get("path").and_then(|x| x.as_str()) { d.path = Some(p.to_string()); }
                if t.get("git").is_some() { d.git = true; }
                if let Some(p) = t.get("package").and_then(|x| x.as_str()) { d.crate_name = p.to_string(); }
                if let Some(o) = t.get("optional").and_then(|x| x.as_bool()) { d.optional = d.optional || o; }
                if let Some(f) = t.get("features").and_then(|x| x.as_array()) { d.features.extend(f.iter().filter_map(|x| x.as_str().map(String::from))); }
            };
            match val {
                toml::Value::String(s) => d.req = Some(s.clone()),
                toml::Value::Table(t) => {
                    if t.get("workspace").and_then(|x| x.as_bool()) == Some(true) {
                        d.inherited = true;
                        match ws_deps.get(name) { Some(toml::Value::String(s)) => d.req = Some(s.clone()), Some(toml::Value::Table(wt)) => apply(wt, &mut d), _ => {} }
                    }
                    apply(t, &mut d);
                }
                _ => {}
            }
            out.push(d);
        }
    }
    out
}

pub fn cargo_graph(root: &Path) -> Value {
    let mut manifests = vec![]; find_dirs(root, root, "Cargo.toml", 0, &mut manifests);
    let mut tables: BTreeMap<PathBuf, toml::Table> = BTreeMap::new(); let mut errors = vec![];
    for d in &manifests {
        match read(&d.join("Cargo.toml")).map(|t| toml::from_str::<toml::Table>(&t)) {
            Some(Ok(t)) => { tables.insert(norm(d), t); }
            Some(Err(e)) => errors.push(json!({ "manifest": rel(root, &d.join("Cargo.toml")), "message": format!("Cargo.toml could not be parsed: {e}") })),
            None => errors.push(json!({ "manifest": rel(root, &d.join("Cargo.toml")), "message": "Cargo.toml could not be read (missing or larger than 32 MB)." })),
        }
    }
    let root_n = norm(root);
    let ws_roots: Vec<PathBuf> = tables.iter().filter(|(_, t)| t.contains_key("workspace")).map(|(d, _)| d.clone()).collect();
    let mut owner: HashMap<PathBuf, PathBuf> = HashMap::new(); // member dir -> workspace root dir
    let mut excluded: Vec<Value> = vec![];
    for w in &ws_roots {
        let ws = tables[w]["workspace"].as_table().cloned().unwrap_or_default();
        let strs = |k: &str| -> Vec<String> { ws.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default() };
        let excl: Vec<PathBuf> = strs("exclude").iter().flat_map(|p| expand_pattern(w, p)).map(|p| norm(&p)).collect();
        let mut members: Vec<PathBuf> = strs("members").iter().flat_map(|p| expand_pattern(w, p)).map(|p| norm(&p)).collect();
        if tables[w].contains_key("package") { members.push(w.clone()); }
        // Path dependencies that live inside the workspace are implicit members.
        let mut i = 0;
        while i < members.len() {
            if let Some(t) = tables.get(&members[i]) { for d in collect_deps(t, ws.get("dependencies").and_then(|x| x.as_table()).unwrap_or(&toml::Table::new())) { if let Some(p) = d.path { let pd = norm(&members[i].join(p)); if pd.starts_with(w) && tables.contains_key(&pd) && !members.contains(&pd) && !excl.contains(&pd) { members.push(pd); } } } }
            i += 1;
        }
        for m in members { if !excl.contains(&m) { owner.entry(m).or_insert_with(|| w.clone()); } }
        for e in excl { excluded.push(json!({ "dir": rel(&root_n, &e), "workspace": rel(&root_n, w), "note": "Excluded from the workspace: it is built on its own and needs its own Cargo.lock." })); }
    }
    let mut roots = vec![];
    // Workspaces first, then independent projects.
    let mut units: Vec<(PathBuf, Vec<PathBuf>, bool)> = vec![];
    for w in &ws_roots { let mut mem: Vec<PathBuf> = owner.iter().filter(|(_, o)| *o == w).map(|(m, _)| m.clone()).collect(); mem.sort(); units.push((w.clone(), mem, true)); }
    for d in tables.keys() { if !owner.contains_key(d) && !ws_roots.contains(d) { units.push((d.clone(), vec![d.clone()], false)); } }
    for (dir, members, is_ws) in units {
        let lock_path = dir.join("Cargo.lock");
        let lock_text = read(&lock_path); let lock = lock_text.as_deref().and_then(parse_lock);
        let ws_deps = tables[&dir].get("workspace").and_then(|w| w.get("dependencies")).and_then(|d| d.as_table()).cloned().unwrap_or_default();
        let mut pkgs = vec![]; let mut notes: Vec<String> = vec![];
        let mut member_info: HashMap<PathBuf, (String, String)> = HashMap::new();
        for m in &members { let t = &tables[m]; if let Some(p) = t.get("package").and_then(|p| p.as_table()) { member_info.insert(m.clone(), (p.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(), p.get("version").and_then(|x| x.as_str()).unwrap_or("0.0.0").to_string())); } }
        for m in &members {
            let t = &tables[m];
            let Some(pk) = t.get("package").and_then(|p| p.as_table()) else { continue };
            let name = pk.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let version = match pk.get("version") { Some(toml::Value::String(s)) => s.clone(), Some(toml::Value::Table(_)) => tables[&dir].get("workspace").and_then(|w| w.get("package")).and_then(|p| p.get("version")).and_then(|v| v.as_str()).unwrap_or("0.0.0").to_string(), _ => "0.0.0".into() };
            let lock_idx = lock.as_ref().and_then(|l| l.local_pkg(&name, &version));
            let mut deps = vec![];
            for d in collect_deps(t, &ws_deps) {
                let mut resolved: Option<(String, String, Option<String>)> = None; // (version, id, source)
                let mut source = if d.path.is_some() { "path" } else if d.git { "git" } else { "registry" };
                if let Some(p) = &d.path {
                    let pd = norm(&m.join(p));
                    if let Some((n, v)) = member_info.get(&pd).cloned().or_else(|| tables.get(&pd).and_then(|t| t.get("package")).map(|p| (p.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(), p.get("version").and_then(|x| x.as_str()).unwrap_or("0.0.0").to_string()))) {
                        resolved = Some((v.clone(), format!("{n} {v}"), None)); source = "path";
                    }
                } else if let (Some(l), Some(li)) = (lock.as_ref(), lock_idx) {
                    // The member's own lock entry lists exactly which version each dependency resolved to.
                    let cands: Vec<usize> = l.pkgs[li].deps.iter().filter_map(|s| { let n = s.split_whitespace().next()?; if n == d.crate_name { l.resolve(s) } else { None } }).collect();
                    let pick = if cands.len() == 1 { Some(cands[0]) } else { cands.iter().copied().find(|&c| d.req.as_deref().and_then(|r| cargo_req_ok(r, &l.pkgs[c].version)) == Some(true)).or_else(|| cands.first().copied()) };
                    if let Some(c) = pick { resolved = Some((l.pkgs[c].version.clone(), l.id(c), l.pkgs[c].source.clone())); }
                }
                let (compat, detail) = match (&resolved, &d.req) {
                    (Some((v, _, _)), Some(r)) if d.path.is_none() => match cargo_req_ok(r, v) { Some(true) => ("compatible", format!("{v} satisfies {r}")), Some(false) => ("incompatible", format!("{v} does not satisfy {r}; Cargo.lock is out of date with Cargo.toml")), None => ("unverified", "the version requirement could not be evaluated".into()) },
                    (Some(_), _) => ("compatible", "resolved".into()),
                    (None, _) if lock.is_none() => ("unverified", "no Cargo.lock to resolve against".into()),
                    (None, _) if d.optional => ("unverified", "optional dependency: only resolved when its feature is enabled".into()),
                    (None, _) if lock_idx.is_none() => ("unverified", "this package is not listed in Cargo.lock".into()),
                    (None, _) => ("missing", "declared in Cargo.toml but not in this package's entry in Cargo.lock".into()),
                };
                let presence = match (&resolved, source) {
                    (_, "path") => json!("present"),
                    (Some((v, _, _)), "registry") => match crate_downloaded(&d.crate_name, v) { Some(true) => json!("present"), Some(false) => json!("not_downloaded"), None => json!("unverified") },
                    _ => json!("unverified"),
                };
                deps.push(json!({ "name": d.name, "crate": d.crate_name, "kind": d.kind, "target": d.target, "req": d.req, "source": source, "path": d.path, "optional": d.optional, "features": d.features, "inherited": d.inherited,
                    "resolved": resolved.as_ref().map(|r| r.0.clone()), "lock_id": resolved.as_ref().map(|r| r.1.clone()), "compat": compat, "detail": detail, "presence": presence,
                    "provenance": { "declared": "Cargo.toml", "resolved": if source == "path" { "path dependency" } else { "Cargo.lock" }, "installed": "Cargo registry cache" } }));
            }
            deps.sort_by(|a, b| (a["kind"].as_str(), a["name"].as_str()).cmp(&(b["kind"].as_str(), b["name"].as_str())));
            pkgs.push(json!({ "name": name, "version": version, "dir": rel(&root_n, m), "manifest": format!("{}Cargo.toml", if m == &root_n { String::new() } else { format!("{}/", rel(&root_n, m)) }), "in_lock": lock_idx.is_some(), "deps": deps }));
        }
        if lock.is_none() { notes.push(if lock_path.is_file() { "Cargo.lock exists but could not be parsed.".into() } else { "There is no Cargo.lock yet: versions cannot be resolved until Cargo creates one (cargo generate-lockfile or any cargo build).".into() }); }
        if is_ws && lock.is_some() { notes.push(format!("All {} workspace member(s) share the lockfile at the workspace root; member folders do not need their own Cargo.lock.", pkgs.len())); }
        roots.push(json!({ "dir": rel(&root_n, &dir), "kind": if is_ws { "workspace" } else { "package" }, "manifest": format!("{}Cargo.toml", if dir == root_n { String::new() } else { format!("{}/", rel(&root_n, &dir)) }),
            "lockfile": lock.as_ref().map(|_| format!("{}Cargo.lock", if dir == root_n { String::new() } else { format!("{}/", rel(&root_n, &dir)) })), "locked_packages": lock.as_ref().map(|l| l.pkgs.len()), "packages": pkgs, "notes": notes }));
    }
    json!({ "workspaces": roots, "excluded": excluded, "errors": errors })
}

/// Transitive dependencies of one locked package (`name version`) in a given workspace/package folder.
pub fn cargo_children(root: &Path, dir: &str, id: &str) -> Value {
    let d = root.join(dir);
    let Some(l) = read(&d.join("Cargo.lock")).and_then(|t| parse_lock(&t)) else { return json!({ "children": [], "error": "Cargo.lock was not found or could not be parsed." }) };
    let Some(i) = l.find_id(id) else { return json!({ "children": [], "error": format!("{id} is not in Cargo.lock.") }) };
    let mut kids: Vec<Value> = l.pkgs[i].deps.iter().filter_map(|s| l.resolve(s)).map(|c| {
        let p = &l.pkgs[c]; let src = p.source.as_deref().map(|s| if s.starts_with("registry") { "registry" } else if s.starts_with("git") { "git" } else { "other" }).unwrap_or("path");
        json!({ "name": p.name, "resolved": p.version, "lock_id": l.id(c), "source": src, "has_children": !p.deps.is_empty(), "presence": if src == "registry" { match crate_downloaded(&p.name, &p.version) { Some(true) => json!("present"), Some(false) => json!("not_downloaded"), None => json!("unverified") } } else { json!("unverified") } })
    }).collect();
    kids.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str())); let total = kids.len(); kids.truncate(MAX_CHILDREN);
    json!({ "children": kids, "total": total, "truncated": total > MAX_CHILDREN })
}

// ───────────────────────────── Node ─────────────────────────────

pub(crate) fn npm_req_ok(req: &str, ver: &str) -> Option<bool> {
    let v = semver::Version::parse(ver.split(['+', '(']).next()?.trim()).ok()?;
    let r = req.trim();
    if r.is_empty() || r == "*" || r == "latest" || r == "x" { return Some(true); }
    if r.starts_with("workspace:") || r.starts_with("file:") || r.starts_with("link:") || r.starts_with("git") || r.starts_with("http") || r.starts_with("npm:") || r.contains('/') && !r.contains(' ') && !r.starts_with('<') && !r.starts_with('>') { return None; }
    for alt in r.split("||") {
        let a = alt.trim().replace(" - ", " - ");
        let parts: Vec<String> = { let mut out: Vec<String> = vec![]; let toks: Vec<&str> = a.split_whitespace().collect(); let mut i = 0; while i < toks.len() { let t = toks[i]; if matches!(t, ">=" | "<=" | ">" | "<" | "=" | "^" | "~") && i + 1 < toks.len() { out.push(format!("{t}{}", toks[i + 1])); i += 2; } else { out.push(t.to_string()); i += 1; } } out };
        let conv: Vec<String> = parts.iter().map(|p| { let p = p.trim_start_matches('v'); let p = if p.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) { if p.matches('.').count() == 2 && !p.contains(['x', 'X', '*']) { format!("={p}") } else { format!("{}", p.replace(['x', 'X'], "*")) } } else { p.replace(['x', 'X'], "*") }; p }).collect();
        if let Ok(rq) = semver::VersionReq::parse(&conv.join(", ")) { if rq.matches(&v) { return Some(true); } } else { return None; }
    }
    Some(false)
}
fn installed_node(dir: &Path, root: &Path, name: &str) -> (Option<String>, bool) {
    // (version, any node_modules found while walking up to the repository root)
    let mut cur = Some(dir.to_path_buf()); let mut any = false;
    while let Some(d) = cur {
        let nm = d.join("node_modules");
        if nm.is_dir() { any = true; if let Some(v) = read(&nm.join(name).join("package.json")).and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["version"].as_str().map(String::from)) { return (Some(v), true); } }
        if d == root { break; } cur = d.parent().map(|p| p.to_path_buf()); if cur.as_ref().map(|c| !c.starts_with(root)).unwrap_or(true) { break; }
    }
    (None, any)
}

enum NodeLock { Npm(Value), Pnpm(Value), Yarn(Vec<YarnEntry>), None }
struct YarnEntry { specs: Vec<String>, version: String, deps: Vec<(String, String)> }
fn yaml_to_json(y: &yaml_rust2::Yaml) -> Value {
    use yaml_rust2::Yaml as Y;
    match y {
        Y::Hash(h) => Value::Object(h.iter().map(|(k, v)| (match k { Y::String(s) => s.clone(), Y::Integer(i) => i.to_string(), Y::Real(r) => r.clone(), _ => String::new() }, yaml_to_json(v))).collect()),
        Y::Array(a) => Value::Array(a.iter().map(yaml_to_json).collect()),
        Y::String(s) => json!(s), Y::Integer(i) => json!(i), Y::Real(r) => json!(r), Y::Boolean(b) => json!(b), _ => Value::Null,
    }
}
fn parse_yarn(t: &str) -> Vec<YarnEntry> {
    let mut out: Vec<YarnEntry> = vec![]; let mut in_deps = false;
    for line in t.lines() {
        if line.starts_with('#') || line.trim().is_empty() { continue; }
        if !line.starts_with(' ') && line.trim_end().ends_with(':') {
            let specs = line.trim_end().trim_end_matches(':').split(',').map(|s| s.trim().trim_matches('"').to_string()).collect();
            out.push(YarnEntry { specs, version: String::new(), deps: vec![] }); in_deps = false; continue;
        }
        let Some(e) = out.last_mut() else { continue }; let ind = line.len() - line.trim_start().len(); let tr = line.trim();
        if ind == 2 { in_deps = tr == "dependencies:" || tr == "optionalDependencies:"; if let Some(v) = tr.strip_prefix("version") { e.version = v.trim().trim_start_matches(':').trim().trim_matches('"').to_string(); } }
        else if ind >= 4 && in_deps { let mut it = tr.splitn(2, [' ', ':']); if let (Some(n), Some(r)) = (it.next(), it.next()) { e.deps.push((n.trim_matches('"').to_string(), r.trim().trim_start_matches(':').trim().trim_matches('"').to_string())); } }
    }
    out
}
fn load_node_lock(dir: &Path) -> (NodeLock, Option<&'static str>) {
    if let Some(v) = read(&dir.join("package-lock.json")).and_then(|t| serde_json::from_str::<Value>(&t).ok()) { return (NodeLock::Npm(v), Some("package-lock.json")); }
    if let Some(t) = read(&dir.join("pnpm-lock.yaml")) { if let Ok(docs) = yaml_rust2::YamlLoader::load_from_str(&t) { if let Some(d) = docs.first() { return (NodeLock::Pnpm(yaml_to_json(d)), Some("pnpm-lock.yaml")); } } }
    if let Some(t) = read(&dir.join("yarn.lock")) { return (NodeLock::Yarn(parse_yarn(&t)), Some("yarn.lock")); }
    (NodeLock::None, None)
}
fn strip_peer(v: &str) -> String { v.split('(').next().unwrap_or(v).to_string() }
/// Resolve a declared dependency of the importer/root to (version, child-key).
fn resolve_node(lock: &NodeLock, importer: &str, name: &str, range: &str) -> Option<(String, String)> {
    match lock {
        NodeLock::Npm(v) => { let pk = v["packages"].as_object()?; let base = if importer == "." || importer.is_empty() { String::new() } else { importer.to_string() };
            let key = if base.is_empty() { format!("node_modules/{name}") } else { format!("{base}/node_modules/{name}") };
            let e = pk.get(&key).or_else(|| pk.get(&format!("node_modules/{name}")))?; let k = if pk.contains_key(&key) { key } else { format!("node_modules/{name}") };
            Some((e["version"].as_str()?.to_string(), k)) }
        NodeLock::Pnpm(v) => { let imp = v["importers"].get(importer).or_else(|| v["importers"].get(".")).unwrap_or(v);
            for k in ["dependencies", "devDependencies", "optionalDependencies"] { if let Some(e) = imp[k].get(name) { let ver = e["version"].as_str().or_else(|| e.as_str())?; let ver = strip_peer(ver); return Some((ver.clone(), format!("{name}@{ver}"))); } } None }
        NodeLock::Yarn(es) => { let e = es.iter().find(|e| e.specs.iter().any(|s| s == &format!("{name}@{range}") || s == &format!("{name}@npm:{range}")))?; Some((e.version.clone(), format!("{name}@{}", e.version))) }
        NodeLock::None => None,
    }
}
pub fn node_graph(root: &Path) -> Value {
    let mut dirs = vec![]; find_dirs(root, root, "package.json", 0, &mut dirs);
    let root_n = root.to_path_buf(); let mut projects = vec![]; let mut errors = vec![];
    // A workspace member without its own lockfile is governed by the nearest ancestor lockfile.
    let lock_dirs: Vec<PathBuf> = dirs.iter().filter(|d| ["package-lock.json", "pnpm-lock.yaml", "yarn.lock"].iter().any(|f| d.join(f).is_file())).cloned().collect();
    for d in &dirs {
        let Some(text) = read(&d.join("package.json")) else { continue };
        let pj: Value = match serde_json::from_str(&text) { Ok(v) => v, Err(e) => { errors.push(json!({ "manifest": format!("{}/package.json", rel(root, d)), "message": format!("package.json could not be parsed: {e}") })); continue; } };
        let gov = lock_dirs.iter().filter(|l| d.starts_with(l)).max_by_key(|l| l.components().count()).cloned();
        let (lock, lock_name) = match &gov { Some(g) => load_node_lock(g), None => (NodeLock::None, None) };
        let importer = gov.as_ref().map(|g| rel(g, d)).unwrap_or_else(|| ".".into());
        let importer_key = if importer == "." { String::new() } else { importer.clone() };
        let mut deps = vec![]; let mut any_nm = false;
        for (key, kind) in [("dependencies", "prod"), ("devDependencies", "dev"), ("optionalDependencies", "optional"), ("peerDependencies", "peer")] {
            let Some(o) = pj[key].as_object() else { continue };
            for (n, r) in o {
                let range = r.as_str().unwrap_or("");
                let res = resolve_node(&lock, if matches!(lock, NodeLock::Npm(_)) { &importer_key } else { &importer }, n, range);
                let (inst, nm) = installed_node(d, root, n); any_nm |= nm;
                let compat = match (&res, kind) { (Some((v, _)), _) => match npm_req_ok(range, v) { Some(true) => ("compatible", format!("{v} satisfies {range}")), Some(false) => ("incompatible", format!("{v} does not satisfy {range}; the lockfile is out of date with package.json")), None => ("unverified", "this range form cannot be evaluated offline".to_string()) },
                    (None, "peer") | (None, "optional") => ("unverified", "peer/optional dependency: not necessarily installed".to_string()),
                    (None, _) if lock_name.is_none() => ("unverified", "no lockfile to resolve against".to_string()),
                    (None, _) => ("missing", format!("declared in package.json but not found in {}", lock_name.unwrap_or("the lockfile"))) };
                let presence = if inst.is_some() { "present" } else if nm { "absent" } else { "not_installed" };
                deps.push(json!({ "name": n, "kind": kind, "req": range, "source": if range.starts_with("workspace:") { "workspace" } else if range.starts_with("git") || range.contains("github") { "git" } else { "registry" }, "resolved": res.as_ref().map(|r| r.0.clone()), "lock_id": res.as_ref().map(|r| r.1.clone()),
                    "installed": inst, "compat": compat.0, "detail": compat.1, "presence": presence, "provenance": { "declared": "package.json", "resolved": lock_name, "installed": "node_modules" } }));
            }
        }
        deps.sort_by(|a, b| (a["kind"].as_str(), a["name"].as_str()).cmp(&(b["kind"].as_str(), b["name"].as_str())));
        let mut notes = vec![];
        if lock_name.is_none() { notes.push("No lockfile governs this package: installs are not reproducible.".to_string()); }
        else if gov.as_ref() != Some(d) { notes.push(format!("Governed by the lockfile in {}.", rel(root, gov.as_ref().unwrap()))); }
        if !any_nm && !deps.is_empty() { notes.push("No node_modules folder exists: dependencies are declared but not installed.".into()); }
        let gdir = gov.as_ref().map(|g| rel(root, g));
        projects.push(json!({ "name": pj["name"], "version": pj["version"], "dir": rel(&root_n, d), "manifest": format!("{}package.json", if d == &root_n { String::new() } else { format!("{}/", rel(root, d)) }),
            "lockfile": lock_name.map(|n| format!("{}{}", gdir.as_deref().filter(|g| *g != ".").map(|g| format!("{g}/")).unwrap_or_default(), n)), "lock_dir": gdir, "importer": importer, "deps": deps, "notes": notes, "package_manager": pj["packageManager"] }));
    }
    json!({ "projects": projects, "errors": errors })
}

/// Children of one locked Node package, by the lockfile's own relationships.
pub fn node_children(root: &Path, lock_dir: &str, id: &str) -> Value {
    let d = root.join(lock_dir); let (lock, name) = load_node_lock(&d);
    let mut kids: Vec<Value> = vec![];
    match &lock {
        NodeLock::Npm(v) => if let Some(pk) = v["packages"].as_object() {
            if let Some(e) = pk.get(id) {
                for key in ["dependencies", "optionalDependencies"] { if let Some(o) = e[key].as_object() { for (n, r) in o {
                    // Node resolution: nearest enclosing node_modules first.
                    let mut base = id.to_string(); let found = loop { let cand = format!("{base}/node_modules/{n}"); if pk.contains_key(&cand) { break Some(cand); } match base.rfind("/node_modules/") { Some(i) => base.truncate(i), None => { let top = format!("node_modules/{n}"); break pk.contains_key(&top).then_some(top); } } };
                    let ver = found.as_ref().and_then(|k| pk[k]["version"].as_str()).map(String::from);
                    let compat = ver.as_deref().and_then(|v| npm_req_ok(r.as_str().unwrap_or(""), v));
                    kids.push(json!({ "name": n, "req": r, "resolved": ver, "lock_id": found, "has_children": found.as_ref().map(|k| pk[k].get("dependencies").map(|x| x.as_object().map(|o| !o.is_empty()).unwrap_or(false)).unwrap_or(false)).unwrap_or(false), "compat": match compat { Some(true) => "compatible", Some(false) => "incompatible", None => "unverified" }, "optional": key == "optionalDependencies" }));
                } } }
            }
        },
        NodeLock::Pnpm(v) => {
            let snaps = if v["snapshots"].is_object() { &v["snapshots"] } else { &v["packages"] };
            let e = snaps.get(id).or_else(|| snaps.get(&format!("/{id}")));
            if let Some(e) = e { for key in ["dependencies", "optionalDependencies"] { if let Some(o) = e[key].as_object() { for (n, r) in o {
                let ver = strip_peer(r.as_str().unwrap_or("")); let cid = format!("{n}@{ver}"); let ce = snaps.get(&cid).or_else(|| snaps.get(&format!("/{cid}")));
                kids.push(json!({ "name": n, "resolved": ver, "lock_id": cid, "has_children": ce.map(|c| c["dependencies"].as_object().map(|o| !o.is_empty()).unwrap_or(false)).unwrap_or(false), "compat": "compatible", "optional": key == "optionalDependencies" }));
            } } } }
        }
        NodeLock::Yarn(es) => {
            if let Some(e) = es.iter().find(|e| format!("{}@{}", e.specs.first().map(|s| s.rsplit_once('@').map(|x| x.0).unwrap_or(s)).unwrap_or(""), e.version) == id) {
                for (n, r) in &e.deps { let t = es.iter().find(|x| x.specs.iter().any(|s| s == &format!("{n}@{r}") || s == &format!("{n}@npm:{r}")));
                    kids.push(json!({ "name": n, "req": r, "resolved": t.map(|t| t.version.clone()), "lock_id": t.map(|t| format!("{n}@{}", t.version)), "has_children": t.map(|t| !t.deps.is_empty()).unwrap_or(false), "compat": match t.and_then(|t| npm_req_ok(r, &t.version)) { Some(true) => "compatible", Some(false) => "incompatible", None => "unverified" } })); }
            }
        }
        NodeLock::None => return json!({ "children": [], "error": "No lockfile was found." }),
    }
    let _ = name;
    kids.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str())); let total = kids.len(); kids.truncate(MAX_CHILDREN);
    json!({ "children": kids, "total": total, "truncated": total > MAX_CHILDREN })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(p: &Path, t: &str) { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, t).unwrap(); }
    #[test]
    fn npm_ranges() {
        assert_eq!(npm_req_ok("^1.2.3", "1.9.0"), Some(true)); assert_eq!(npm_req_ok("^1.2.3", "2.0.0"), Some(false));
        assert_eq!(npm_req_ok("~1.2.3", "1.2.9"), Some(true)); assert_eq!(npm_req_ok("1.2.3", "1.2.4"), Some(false));
        assert_eq!(npm_req_ok(">=1.0.0 <2.0.0", "1.5.0"), Some(true)); assert_eq!(npm_req_ok("^1 || ^3", "3.1.0"), Some(true));
        assert_eq!(npm_req_ok("1.x", "1.4.0"), Some(true)); assert_eq!(npm_req_ok("workspace:*", "1.0.0"), None); assert_eq!(npm_req_ok("*", "0.0.1"), Some(true));
    }
    #[test]
    fn cargo_workspace_members_share_root_lock_and_pick_the_right_duplicate_version() {
        let d = tempfile::tempdir().unwrap(); let r = d.path();
        w(&r.join("Cargo.toml"), "[workspace]\nmembers=[\"crates/*\"]\nexclude=[\"crates/solo\"]\n[workspace.dependencies]\nthiserror=\"2\"\nserde={version=\"1\",features=[\"derive\"]}\n");
        w(&r.join("crates/a/Cargo.toml"), "[package]\nname=\"a\"\nversion=\"0.1.0\"\n[dependencies]\nthiserror={workspace=true}\nb={path=\"../b\"}\n[dev-dependencies]\nserde={workspace=true}\n[target.'cfg(windows)'.dependencies]\nwinreg=\"0.52\"\n");
        w(&r.join("crates/b/Cargo.toml"), "[package]\nname=\"b\"\nversion=\"0.2.0\"\n[dependencies]\nthiserror=\"1\"\n[build-dependencies]\ncc={version=\"1\",optional=true}\n");
        w(&r.join("crates/solo/Cargo.toml"), "[package]\nname=\"solo\"\nversion=\"1.0.0\"\n");
        w(&r.join("Cargo.lock"), "version=3\n[[package]]\nname=\"a\"\nversion=\"0.1.0\"\ndependencies=[\"b\",\"serde\",\"thiserror 2.0.3\",\"winreg\"]\n[[package]]\nname=\"b\"\nversion=\"0.2.0\"\ndependencies=[\"thiserror 1.0.69\"]\n[[package]]\nname=\"thiserror\"\nversion=\"1.0.69\"\nsource=\"registry+https://github.com/rust-lang/crates.io-index\"\n[[package]]\nname=\"thiserror\"\nversion=\"2.0.3\"\nsource=\"registry+https://github.com/rust-lang/crates.io-index\"\ndependencies=[\"serde\"]\n[[package]]\nname=\"serde\"\nversion=\"1.0.200\"\nsource=\"registry+https://github.com/rust-lang/crates.io-index\"\n[[package]]\nname=\"winreg\"\nversion=\"0.52.0\"\nsource=\"registry+https://github.com/rust-lang/crates.io-index\"\n");
        let g = cargo_graph(r);
        let ws = g["workspaces"].as_array().unwrap(); assert_eq!(ws.len(), 2, "workspace + the excluded package as its own project: {g}");
        let wsr = ws.iter().find(|x| x["kind"] == "workspace").unwrap();
        assert_eq!(wsr["lockfile"], "Cargo.lock"); assert_eq!(wsr["packages"].as_array().unwrap().len(), 2, "a and b are members");
        let dep = |pkg: &str, name: &str| wsr["packages"].as_array().unwrap().iter().find(|p| p["name"] == pkg).unwrap()["deps"].as_array().unwrap().iter().find(|d| d["name"] == name).unwrap().clone();
        assert_eq!(dep("a", "thiserror")["resolved"], "2.0.3", "declared 2 resolves to 2.x, not the first 'thiserror' (1.0.69)");
        assert_eq!(dep("b", "thiserror")["resolved"], "1.0.69"); assert_eq!(dep("a", "thiserror")["compat"], "compatible");
        assert_eq!(dep("a", "serde")["kind"], "dev"); assert_eq!(dep("a", "serde")["inherited"], true);
        assert_eq!(dep("a", "winreg")["target"], "cfg(windows)"); assert_eq!(dep("a", "b")["source"], "path");
        assert_eq!(dep("b", "cc")["kind"], "build"); assert_eq!(dep("b", "cc")["compat"], "unverified", "optional, not in lock: never reported as missing");
        let solo = ws.iter().find(|x| x["kind"] == "package").unwrap(); assert!(solo["lockfile"].is_null()); assert!(solo["notes"][0].as_str().unwrap().contains("no Cargo.lock"));
        assert_eq!(g["excluded"].as_array().unwrap().len(), 1);
        let kids = cargo_children(r, ".", "thiserror 2.0.3"); assert_eq!(kids["children"][0]["lock_id"], "serde 1.0.200");
    }
    #[test]
    fn incompatible_only_with_evidence() {
        let d = tempfile::tempdir().unwrap(); let r = d.path();
        w(&r.join("Cargo.toml"), "[package]\nname=\"p\"\nversion=\"1.0.0\"\n[dependencies]\nx=\"2\"\ny=\"1\"\n");
        w(&r.join("Cargo.lock"), "[[package]]\nname=\"p\"\nversion=\"1.0.0\"\ndependencies=[\"x\"]\n[[package]]\nname=\"x\"\nversion=\"1.0.0\"\nsource=\"registry+https://github.com/rust-lang/crates.io-index\"\n");
        let g = cargo_graph(r); let deps = g["workspaces"][0]["packages"][0]["deps"].as_array().unwrap().clone();
        assert_eq!(deps.iter().find(|d| d["name"] == "x").unwrap()["compat"], "incompatible");
        assert_eq!(deps.iter().find(|d| d["name"] == "y").unwrap()["compat"], "missing");
    }
    #[test]
    fn npm_lock_resolves_nested_versions_and_children() {
        let d = tempfile::tempdir().unwrap(); let r = d.path();
        w(&r.join("package.json"), r#"{"name":"app","version":"1.0.0","dependencies":{"foo":"^2.0.0"},"devDependencies":{"bar":"^1.0.0"}}"#);
        w(&r.join("package-lock.json"), r#"{"lockfileVersion":3,"packages":{"":{"name":"app"},"node_modules/foo":{"version":"2.1.0","dependencies":{"bar":"^3.0.0"}},"node_modules/bar":{"version":"1.4.0"},"node_modules/foo/node_modules/bar":{"version":"3.2.0"}}}"#);
        let g = node_graph(r); let p = &g["projects"][0]; let dep = |n: &str| p["deps"].as_array().unwrap().iter().find(|d| d["name"] == n).unwrap().clone();
        assert_eq!(dep("foo")["resolved"], "2.1.0"); assert_eq!(dep("bar")["resolved"], "1.4.0"); assert_eq!(dep("bar")["kind"], "dev"); assert_eq!(dep("foo")["presence"], "not_installed");
        let k = node_children(r, ".", "node_modules/foo"); assert_eq!(k["children"][0]["resolved"], "3.2.0", "nested copy wins for foo's own dependency");
    }
}
