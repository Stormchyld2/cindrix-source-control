//! Files workspace operations (directive §7): every path is relative to a mapped repository's root and is confined to it.
//! Writes are atomic and refuse to overwrite a file that changed on disk since it was read; deletes are recoverable.
use crate::args::Args;
use crate::error::ApiError;
use crate::service::{Res, Service};
use cindrix_git::CancelToken;
use serde_json::{json, Value};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

const MAX_TEXT: u64 = 8 * 1024 * 1024;
const MAX_IMAGE: u64 = 25 * 1024 * 1024;
const MAX_SEARCH_FILE: u64 = 2 * 1024 * 1024;

fn io(e: std::io::Error, what: &str) -> ApiError {
    use std::io::ErrorKind::*;
    match e.kind() {
        NotFound => ApiError::new("not_found", format!("{what}: the file or folder no longer exists.")),
        PermissionDenied => ApiError::new("permission_denied", format!("{what}: Windows denied access (the file may be open in another program or read-only).")),
        AlreadyExists => ApiError::new("already_exists", format!("{what}: something with that name already exists.")),
        _ => ApiError::new("io", format!("{what}: {e}")),
    }
}
fn mtime_ms(m: &fs::Metadata) -> u64 { m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0) }
fn fnv(b: &[u8]) -> String { let mut h: u64 = 0xcbf29ce484222325; for x in b { h ^= *x as u64; h = h.wrapping_mul(0x100000001b3); } format!("{h:016x}") }

/// Resolve `rel` inside `root`: relative only, no `..`, no `.git` internals, and no escape through symlinks.
pub fn confine(root: &Path, rel: &str, allow_git: bool) -> Result<PathBuf, ApiError> {
    let rel = rel.replace('\\', "/");
    let rel = rel.trim_start_matches("./");
    let bad = |m: &str| ApiError::new("invalid_path", format!("'{rel}' is not allowed: {m}"));
    if rel.contains('\0') { return Err(bad("it contains an invalid character")); }
    let p = Path::new(rel);
    if p.is_absolute() || rel.starts_with('/') || rel.chars().nth(1) == Some(':') { return Err(bad("use a path inside the repository")); }
    let mut out = root.to_path_buf();
    for c in p.components() {
        match c {
            Component::Normal(n) => {
                if !allow_git && n.to_string_lossy().eq_ignore_ascii_case(".git") { return Err(bad("Git's own folder is managed by Git, not edited here")); }
                out.push(n);
            }
            Component::CurDir => {}
            _ => return Err(bad("it points outside the repository")),
        }
    }
    // symlink / junction escape: the deepest existing ancestor must still live under the root
    let canon_root = cindrix_git::simplify_path(&fs::canonicalize(root).map_err(|e| io(e, "Repository folder"))?);
    let mut probe = out.clone();
    while !probe.exists() { if !probe.pop() { break; } }
    let canon = cindrix_git::simplify_path(&fs::canonicalize(&probe).map_err(|e| io(e, "Path"))?);
    if !canon.starts_with(&canon_root) { return Err(bad("it resolves outside the repository (symlink or junction)")); }
    Ok(out)
}

fn rel_of(root: &Path, p: &Path) -> String { p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/") }

fn decode(bytes: &[u8]) -> (String, &'static str, bool) {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) { return (String::from_utf8_lossy(&bytes[3..]).into_owned(), "utf-8-bom", false); }
    if bytes.starts_with(&[0xFF, 0xFE]) { let u: Vec<u16> = bytes[2..].chunks(2).filter(|c| c.len() == 2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect(); return (String::from_utf16_lossy(&u), "utf-16le", false); }
    if bytes.starts_with(&[0xFE, 0xFF]) { let u: Vec<u16> = bytes[2..].chunks(2).filter(|c| c.len() == 2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect(); return (String::from_utf16_lossy(&u), "utf-16be", false); }
    match std::str::from_utf8(bytes) { Ok(s) => (s.to_string(), "utf-8", false), Err(_) => (bytes.iter().map(|&b| b as char).collect(), "latin1", true) }
}
fn encode(text: &str, enc: &str) -> Result<Vec<u8>, ApiError> {
    Ok(match enc {
        "utf-8-bom" => { let mut v = vec![0xEF, 0xBB, 0xBF]; v.extend_from_slice(text.as_bytes()); v }
        "utf-16le" => { let mut v = vec![0xFF, 0xFE]; for u in text.encode_utf16() { v.extend_from_slice(&u.to_le_bytes()); } v }
        "utf-16be" => { let mut v = vec![0xFE, 0xFF]; for u in text.encode_utf16() { v.extend_from_slice(&u.to_be_bytes()); } v }
        "latin1" => { let mut v = Vec::with_capacity(text.len()); for c in text.chars() { if (c as u32) > 255 { return Err(ApiError::new("encoding", "This file was opened as Latin-1 text but now contains characters it cannot hold. Save it as UTF-8 instead.")); } v.push(c as u8); } v }
        _ => text.as_bytes().to_vec(),
    })
}
fn eol_of(t: &str) -> &'static str { let crlf = t.matches("\r\n").count(); let lf = t.matches('\n').count() - crlf; if crlf == 0 { "lf" } else if lf == 0 { "crlf" } else { "mixed" } }

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), ApiError> {
    let dir = path.parent().ok_or_else(|| ApiError::new("invalid_path", "No parent folder."))?;
    let tmp = dir.join(format!(".{}.cindrix-tmp-{}", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), std::process::id()));
    fs::write(&tmp, bytes).map_err(|e| io(e, "Saving"))?;
    fs::rename(&tmp, path).map_err(|e| { let _ = fs::remove_file(&tmp); io(e, "Saving") })
}
fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? { let e = e?; let (s, d) = (e.path(), to.join(e.file_name())); if e.file_type()?.is_dir() { copy_dir(&s, &d)?; } else { fs::copy(&s, &d)?; } }
    Ok(())
}
fn move_path(from: &Path, to: &Path) -> std::io::Result<()> {
    if fs::rename(from, to).is_ok() { return Ok(()); }
    if from.is_dir() { copy_dir(from, to)?; fs::remove_dir_all(from) } else { fs::copy(from, to)?; fs::remove_file(from) }
}

fn make_matcher(a: &Args) -> Result<regex::Regex, ApiError> {
    let q = a.s("query")?;
    let mut pat = if a.b("regex") { q } else { regex::escape(&q) };
    if a.b("whole_word") { pat = format!(r"\b(?:{pat})\b"); }
    regex::RegexBuilder::new(&pat).case_insensitive(!a.b("case")).size_limit(10 << 20).build().map_err(|e| ApiError::invalid(format!("That search pattern is not valid: {e}")))
}

impl Service {
    pub(crate) fn fs_op(&self, op: &str, a: &Args, c: CancelToken) -> Res {
        if op == "fs.restore" || op == "fs.trash_list" { return self.fs_trash_op(op, a); }
        if op.starts_with("fs.layout") || op.starts_with("fs.recovery") { return self.fs_state_op(op, a); }
        let root = self.resolve_path(a)?;
        match op {
            "fs.list" => {
                let dir = confine(&root, &a.os("dir").unwrap_or_default(), false)?;
                let mut v: Vec<Value> = vec![];
                for e in fs::read_dir(&dir).map_err(|e| io(e, "Listing the folder"))? {
                    let e = e.map_err(|e| io(e, "Listing"))?; let name = e.file_name().to_string_lossy().to_string();
                    if name.eq_ignore_ascii_case(".git") { continue; }
                    let ft = e.file_type().map_err(|e| io(e, "Listing"))?; let md = e.metadata().ok();
                    let kind = if ft.is_symlink() { if e.path().is_dir() { "dir" } else { "file" } } else if ft.is_dir() { "dir" } else { "file" };
                    v.push(json!({ "name": name, "path": rel_of(&root, &e.path()), "kind": kind, "symlink": ft.is_symlink(), "size": md.as_ref().map(|m| m.len()).unwrap_or(0), "mtime_ms": md.as_ref().map(mtime_ms).unwrap_or(0) }));
                    if v.len() >= 20_000 { break; }
                }
                v.sort_by(|x, y| (y["kind"] == "dir").cmp(&(x["kind"] == "dir")).then_with(|| x["name"].as_str().unwrap_or("").to_lowercase().cmp(&y["name"].as_str().unwrap_or("").to_lowercase())));
                Ok(json!({ "entries": v }))
            }
            "fs.read" => {
                let p = confine(&root, &a.s("path")?, false)?;
                let md = fs::metadata(&p).map_err(|e| io(e, "Opening the file"))?;
                if md.is_dir() { return Err(ApiError::invalid("That is a folder.")); }
                if md.len() > MAX_TEXT { return Ok(json!({ "too_large": true, "size": md.len(), "mtime_ms": mtime_ms(&md), "note": format!("This file is {} MB; files over {} MB are not opened in the editor.", md.len() / 1_048_576, MAX_TEXT / 1_048_576) })); }
                let bytes = fs::read(&p).map_err(|e| io(e, "Opening the file"))?;
                let sniff = &bytes[..bytes.len().min(8192)];
                let utf16 = bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]);
                if !utf16 && sniff.contains(&0) { return Ok(json!({ "binary": true, "size": md.len(), "mtime_ms": mtime_ms(&md) })); }
                let (text, enc, lossy) = decode(&bytes);
                Ok(json!({ "binary": false, "text": text, "encoding": enc, "eol": eol_of(&text), "latin1_fallback": lossy, "size": md.len(), "mtime_ms": mtime_ms(&md), "hash": fnv(&bytes) }))
            }
            "fs.read_image" => {
                let p = confine(&root, &a.s("path")?, false)?; let md = fs::metadata(&p).map_err(|e| io(e, "Opening the image"))?;
                if md.len() > MAX_IMAGE { return Ok(json!({ "too_large": true, "size": md.len() })); }
                let bytes = fs::read(&p).map_err(|e| io(e, "Opening the image"))?;
                use base64::Engine; Ok(json!({ "base64": base64::engine::general_purpose::STANDARD.encode(&bytes), "size": md.len(), "mtime_ms": mtime_ms(&md) }))
            }
            "fs.stat" => {
                let out: Vec<Value> = a.strs("paths").iter().map(|rp| match confine(&root, rp, false) {
                    Ok(p) => match fs::metadata(&p) { Ok(m) => json!({ "path": rp, "exists": true, "mtime_ms": mtime_ms(&m), "size": m.len(), "dir": m.is_dir() }), Err(_) => json!({ "path": rp, "exists": false }) },
                    Err(_) => json!({ "path": rp, "exists": false, "invalid": true }),
                }).collect();
                Ok(json!({ "files": out }))
            }
            "fs.write" => {
                let p = confine(&root, &a.s("path")?, false)?;
                let text = a.raw("text").and_then(|v| v.as_str()).ok_or_else(|| ApiError::invalid("missing argument 'text'"))?;
                let enc = a.os("encoding").unwrap_or_else(|| "utf-8".into());
                let overwrite = a.b("overwrite");
                match fs::metadata(&p) {
                    Ok(m) => {
                        if m.is_dir() { return Err(ApiError::invalid("That path is a folder.")); }
                        if !overwrite {
                            let (em, es) = (a.ou("expected_mtime_ms"), a.ou("expected_size"));
                            if em.is_none() { return Err(ApiError::new("modified_externally", "This file already exists and was not opened by the editor. Choose Overwrite to replace it.")); }
                            if em != Some(mtime_ms(&m)) || es != Some(m.len()) { return Err(ApiError::new("modified_externally", "This file was changed on disk after you opened it. Nothing was saved. Reload it, or choose Overwrite to keep your version.")); }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                        if a.ou("expected_mtime_ms").is_some() && !overwrite { return Err(ApiError::new("deleted_externally", "This file was deleted or moved on disk after you opened it. Choose Save anyway to recreate it.")); }
                        if let Some(d) = p.parent() { if !d.is_dir() { fs::create_dir_all(d).map_err(|e| io(e, "Creating the folder"))?; } }
                    }
                    Err(e) => return Err(io(e, "Saving")),
                }
                let bytes = encode(text, &enc)?;
                atomic_write(&p, &bytes)?;
                let m = fs::metadata(&p).map_err(|e| io(e, "Saving"))?;
                Ok(json!({ "saved": true, "mtime_ms": mtime_ms(&m), "size": m.len(), "hash": fnv(&bytes) }))
            }
            "fs.create" => {
                let p = confine(&root, &a.s("path")?, false)?;
                if p.exists() { return Err(ApiError::new("already_exists", "Something with that name already exists. Nothing was changed.")); }
                if a.os("kind").as_deref() == Some("dir") { fs::create_dir_all(&p).map_err(|e| io(e, "Creating the folder"))?; }
                else { if let Some(d) = p.parent() { fs::create_dir_all(d).map_err(|e| io(e, "Creating the folder"))?; } fs::OpenOptions::new().write(true).create_new(true).open(&p).map_err(|e| io(e, "Creating the file"))?; }
                Ok(json!({ "path": rel_of(&root, &p) }))
            }
            "fs.rename" => {
                let (from, to) = (confine(&root, &a.s("from")?, false)?, confine(&root, &a.s("to")?, false)?);
                if !from.exists() { return Err(ApiError::new("not_found", "The item to rename no longer exists.")); }
                if to.exists() && !(from.to_string_lossy().eq_ignore_ascii_case(&to.to_string_lossy()) && from != to) { return Err(ApiError::new("already_exists", "Something with the new name already exists. Nothing was changed.")); }
                if to.starts_with(&from) && to != from { return Err(ApiError::invalid("A folder cannot be moved into itself.")); }
                if let Some(d) = to.parent() { if !d.is_dir() { return Err(ApiError::new("not_found", "The destination folder does not exist.")); } }
                move_path(&from, &to).map_err(|e| io(e, "Renaming"))?;
                Ok(json!({ "path": rel_of(&root, &to) }))
            }
            "fs.copy" => {
                // Copy or duplicate a file/folder inside the repository. Never overwrites; never copies Git's own folder or links.
                let (from, to) = (confine(&root, &a.s("from")?, false)?, confine(&root, &a.s("to")?, false)?);
                if !from.exists() { return Err(ApiError::new("not_found", "The item to copy no longer exists.")); }
                if to.exists() { return Err(ApiError::new("already_exists", "Something with that name already exists. Nothing was changed.")); }
                if from.is_dir() && to.starts_with(&from) { return Err(ApiError::invalid("A folder cannot be copied into itself.")); }
                if let Some(d) = to.parent() { if !d.is_dir() { return Err(ApiError::new("not_found", "The destination folder does not exist.")); } }
                if fs::symlink_metadata(&from).map(|m| m.file_type().is_symlink()).unwrap_or(false) { return Err(ApiError::invalid("Links are not copied.")); }
                if from.is_dir() { copy_dir(&from, &to).map_err(|e| io(e, "Copying"))?; } else { fs::copy(&from, &to).map_err(|e| io(e, "Copying"))?; }
                Ok(json!({ "path": rel_of(&root, &to) }))
            }
            "fs.delete" => {
                if !a.b("confirmed") { return Err(ApiError::new("confirmation_required", "Deleting needs explicit confirmation.")); }
                let p = confine(&root, &a.s("path")?, false)?;
                if p == root || !p.exists() { return Err(ApiError::new("not_found", "That item does not exist.")); }
                let id = format!("{}-{}", std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0), std::process::id());
                let dir = self.trash_dir().join(&id); fs::create_dir_all(&dir).map_err(|e| io(e, "Preparing the recycle folder"))?;
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "item".into());
                move_path(&p, &dir.join(&name)).map_err(|e| io(e, "Moving to the recycle folder"))?;
                let _ = fs::write(dir.join("meta.json"), json!({ "original": p.display().to_string(), "name": name, "repo_root": root.display().to_string(), "deleted_at": id }).to_string());
                Ok(json!({ "trash_id": id, "note": "Moved to Cindrix's recycle folder. You can restore it from there; nothing was permanently deleted." }))
            }
            "fs.search" | "fs.replace" => self.fs_search(op, a, c, &root),
            _ => Err(ApiError::invalid(format!("unknown operation '{op}'"))),
        }
    }

    /// Workspace layout (one JSON file) and unsaved-buffer recovery copies. Both live in the app data folder as plain JSON.
    fn fs_state_op(&self, op: &str, a: &Args) -> Res {
        let base = self.cfg.data_dir.clone();
        let key = |s: &str| -> String { let mut h: u64 = 0xcbf29ce484222325; for b in s.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); } format!("{h:016x}") };
        match op {
            "fs.layout_get" => Ok(match fs::read_to_string(base.join("layout.json")) { Ok(t) => serde_json::from_str::<Value>(&t).map(|l| json!({ "layout": l })).unwrap_or_else(|_| json!({ "layout": null, "warning": "The saved layout could not be read, so defaults are used. The unreadable file was kept." })), Err(_) => json!({ "layout": null }) }),
            "fs.layout_set" => {
                let l = a.raw("layout").ok_or_else(|| ApiError::invalid("missing layout"))?; let t = serde_json::to_string(l).map_err(|e| ApiError::new("io", e.to_string()))?;
                if t.len() > 1_000_000 { return Err(ApiError::invalid("layout too large")); }
                fs::create_dir_all(&base).map_err(|e| io(e, "Saving the layout"))?; atomic_write(&base.join("layout.json"), t.as_bytes())?; Ok(json!({ "ok": true }))
            }
            "fs.recovery_save" => {
                let (repo, path) = (a.s("repo")?, a.s("path")?); let text = a.raw("text").and_then(|v| v.as_str()).unwrap_or("");
                if text.len() > 8_000_000 { return Ok(json!({ "ok": false })); }
                let d = base.join("recovery").join(key(&repo)); fs::create_dir_all(&d).map_err(|e| io(e, "Saving a recovery copy"))?;
                atomic_write(&d.join(format!("{}.json", key(&path))), json!({ "repo": repo, "path": path, "text": text, "base_mtime_ms": a.ou("base_mtime_ms"), "saved_at": std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }).to_string().as_bytes())?; Ok(json!({ "ok": true }))
            }
            "fs.recovery_list" => {
                let d = base.join("recovery").join(key(&a.s("repo")?)); let mut v = vec![];
                if let Ok(rd) = fs::read_dir(&d) { for e in rd.flatten() { if let Ok(t) = fs::read_to_string(e.path()) { if let Ok(j) = serde_json::from_str::<Value>(&t) { v.push(j); } } } }
                Ok(json!({ "buffers": v }))
            }
            _ => { let f = base.join("recovery").join(key(&a.s("repo")?)).join(format!("{}.json", key(&a.s("path")?))); let _ = fs::remove_file(f); Ok(json!({ "ok": true })) }
        }
    }

    fn trash_dir(&self) -> PathBuf { self.cfg.data_dir.clone().join("trash") }

    fn fs_trash_op(&self, op: &str, a: &Args) -> Res {
        let t = self.trash_dir();
        match op {
            "fs.trash_list" => {
                let mut v = vec![];
                if let Ok(rd) = fs::read_dir(&t) { for e in rd.flatten() { if let Ok(m) = fs::read_to_string(e.path().join("meta.json")) { if let Ok(j) = serde_json::from_str::<Value>(&m) { v.push(json!({ "id": e.file_name().to_string_lossy(), "original": j["original"], "name": j["name"] })); } } } }
                Ok(json!({ "items": v }))
            }
            _ => {
                let id = a.s("trash_id")?; if id.contains(['/', '\\', '.']) { return Err(ApiError::invalid("bad id")); }
                let d = t.join(&id); let meta: Value = serde_json::from_str(&fs::read_to_string(d.join("meta.json")).map_err(|e| io(e, "Reading the recycle entry"))?).map_err(|e| ApiError::new("io", e.to_string()))?;
                let (orig, name) = (PathBuf::from(meta["original"].as_str().unwrap_or("")), meta["name"].as_str().unwrap_or("item").to_string());
                if orig.exists() { return Err(ApiError::new("already_exists", format!("{} exists again; rename or move it first. The recycled copy was left in place.", orig.display()))); }
                if let Some(p) = orig.parent() { fs::create_dir_all(p).map_err(|e| io(e, "Restoring"))?; }
                move_path(&d.join(&name), &orig).map_err(|e| io(e, "Restoring"))?; let _ = fs::remove_dir_all(&d);
                Ok(json!({ "restored": orig.display().to_string() }))
            }
        }
    }

    fn fs_search(&self, op: &str, a: &Args, c: CancelToken, root: &Path) -> Res {
        let re = make_matcher(a)?;
        let repo = self.open_repo(a, c, false)?;
        let listing = repo.read_ok(&["ls-files", "-z", "-c", "-o", "--exclude-standard"]).map_err(ApiError::from)?.out();
        let globs: Vec<String> = a.strs("include");
        let want = |p: &str| globs.is_empty() || globs.iter().any(|g| glob_match(g, p));
        let files: Vec<&str> = listing.split('\0').filter(|s| !s.is_empty() && want(s)).collect();
        if op == "fs.search" {
            let max = a.ou("max").unwrap_or(2000) as usize; let mut total = 0usize; let mut out = vec![]; let mut truncated = false;
            'f: for f in files {
                let p = root.join(f); let Ok(md) = fs::metadata(&p) else { continue }; if md.len() > MAX_SEARCH_FILE || !md.is_file() { continue; }
                let Ok(bytes) = fs::read(&p) else { continue }; if bytes[..bytes.len().min(4096)].contains(&0) { continue; }
                let (text, _, _) = decode(&bytes); let mut ms = vec![];
                for (i, line) in text.lines().enumerate() {
                    for m in re.find_iter(line) { ms.push(json!({ "line": i + 1, "col": line[..m.start()].chars().count() + 1, "len": line[m.start()..m.end()].chars().count(), "text": line.chars().take(300).collect::<String>() })); total += 1; if total >= max { truncated = true; } if truncated { break; } }
                    if truncated { break; }
                }
                if !ms.is_empty() { out.push(json!({ "path": f, "matches": ms })); }
                if truncated { break 'f; }
            }
            Ok(json!({ "files": out, "total": total, "truncated": truncated }))
        } else {
            // replace: ONLY the files the caller lists (from a reviewed preview); nothing else is touched
            let listed = a.strs("files"); if listed.is_empty() { return Err(ApiError::invalid("Choose the files to change; nothing was modified.")); }
            let repl = a.raw("replacement").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let mut done = vec![]; let mut skipped = vec![];
            for f in listed {
                if !files.contains(&f.as_str()) { skipped.push(json!({ "path": f, "reason": "not a searchable file in this repository" })); continue; }
                let p = confine(root, &f, false)?; let bytes = fs::read(&p).map_err(|e| io(e, "Reading"))?;
                if bytes[..bytes.len().min(4096)].contains(&0) { skipped.push(json!({ "path": f, "reason": "binary file" })); continue; }
                let (text, enc, lossy) = decode(&bytes); if lossy { skipped.push(json!({ "path": f, "reason": "not UTF-8 text; open and save it manually" })); continue; }
                let n = re.find_iter(&text).count(); if n == 0 { continue; }
                let new = if a.b("regex") { re.replace_all(&text, repl.as_str()).into_owned() } else { re.replace_all(&text, regex::NoExpand(&repl)).into_owned() };
                atomic_write(&p, &encode(&new, enc)?)?; done.push(json!({ "path": f, "replacements": n }));
            }
            Ok(json!({ "changed": done, "skipped": skipped }))
        }
    }
}

/// Minimal glob: `*` (no slash), `**`, `?`; a pattern without `/` matches the file name anywhere.
pub fn glob_match(g: &str, path: &str) -> bool {
    let target = if g.contains('/') { path } else { path.rsplit('/').next().unwrap_or(path) };
    let mut re = String::from("^");
    let cs: Vec<char> = g.chars().collect(); let mut i = 0;
    while i < cs.len() { match cs[i] { '*' if cs.get(i + 1) == Some(&'*') => { re.push_str(".*"); i += 1; } '*' => re.push_str("[^/]*"), '?' => re.push_str("[^/]"), c => re.push_str(&regex::escape(&c.to_string())) } i += 1; }
    re.push('$'); regex::Regex::new(&re).map(|r| r.is_match(target)).unwrap_or(false)
}
