//! Declarative editor extensions (directive §11.5). An extension is a folder under `<data>/extensions/<id>/` with a
//! `cindrix-extension.json` manifest. Extensions are DATA only: colour themes, file-type associations and snippets. No extension
//! code is ever loaded or executed, there is no marketplace, and no Microsoft/VS Code assets or services are used. Every extension must
//! declare an OSI-approved permissive or weak-copyleft licence from a fixed allow-list; anything else is listed as rejected, with the reason.
use crate::args::Args;
use crate::error::ApiError;
use crate::service::{Res, Service};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

pub const ALLOWED_LICENSES: &[&str] = &["MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "MPL-2.0", "CC0-1.0", "Unlicense", "0BSD", "Zlib"];
/// Language ids the bundled editor knows. File associations may only point at these (an extension cannot add a new tokenizer).
pub const LANGUAGES: &[&str] = &["plaintext", "typescript", "javascript", "json", "markdown", "html", "css", "scss", "less", "yaml", "rust", "python", "ini", "xml", "shell", "powershell", "bat", "sql", "c", "cpp", "csharp", "go", "java"];
const MAX_MANIFEST: u64 = 256 * 1024;
const UNSUPPORTED: &[&str] = &["Extension code (JavaScript/WASM/native) is never executed", "Language servers (LSP) and debug adapters", "Marketplace browsing or installation", "Custom tokenizers/grammars (TextMate) and semantic providers", "Webview panels, commands, keybinding contributions, notebooks, authentication providers", "Any Microsoft/VS Code proprietary services or assets"];

fn ident(s: &str) -> bool { !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.') }
fn hex(s: &str) -> bool { let t = s.trim_start_matches('#'); matches!(t.len(), 3 | 4 | 6 | 8) && t.chars().all(|c| c.is_ascii_hexdigit()) }

/// Validate one manifest. Returns the normalised contribution set or the reason it was rejected.
pub fn validate(dir_name: &str, m: &Value) -> Result<Value, String> {
    let id = m["id"].as_str().unwrap_or(""); if !ident(id) { return Err("'id' must be 1-64 letters, digits, '-', '_' or '.'.".into()); }
    if id != dir_name { return Err(format!("The folder name must equal the manifest id ('{id}').")); }
    let name = m["name"].as_str().unwrap_or("").trim(); if name.is_empty() || name.len() > 80 { return Err("'name' is required (up to 80 characters).".into()); }
    let version = m["version"].as_str().unwrap_or(""); if semver::Version::parse(version).is_err() { return Err("'version' must be a semantic version such as 1.0.0.".into()); }
    let lic = m["license"].as_str().unwrap_or("").trim();
    if lic.is_empty() { return Err("No licence declared. Every extension must declare an SPDX licence.".into()); }
    if !ALLOWED_LICENSES.contains(&lic) { return Err(format!("Licence '{lic}' is not on the allow-list ({}).", ALLOWED_LICENSES.join(", "))); }
    if m.get("main").is_some() || m.get("activationEvents").is_some() || m.get("browser").is_some() { return Err("This extension contains executable entry points ('main'/'browser'/'activationEvents'). Only declarative extensions are supported.".into()); }
    let c = m["contributes"].as_object().ok_or("'contributes' is required.")?;
    for k in c.keys() { if !["themes", "fileAssociations", "snippets"].contains(&k.as_str()) { return Err(format!("Unsupported contribution '{k}'. Supported: themes, fileAssociations, snippets.")); } }
    let mut themes = vec![]; let mut assoc = vec![]; let mut snips = vec![];
    for t in c.get("themes").and_then(|v| v.as_array()).unwrap_or(&vec![]) {
        let tn = t["name"].as_str().unwrap_or(""); if tn.is_empty() || tn.len() > 60 { return Err("Every theme needs a 'name'.".into()); }
        let base = t["base"].as_str().unwrap_or("vs-dark"); if !["vs", "vs-dark", "hc-black"].contains(&base) { return Err(format!("Theme '{tn}': base must be vs, vs-dark or hc-black.")); }
        let colors = t["colors"].as_object().ok_or_else(|| format!("Theme '{tn}': 'colors' must be an object of editor colour keys to #hex values."))?;
        if colors.len() > 200 { return Err(format!("Theme '{tn}': too many colours.")); }
        for (k, v) in colors { if !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') || !v.as_str().map(hex).unwrap_or(false) { return Err(format!("Theme '{tn}': invalid colour entry '{k}'.")); } }
        themes.push(json!({ "id": format!("ext:{id}:{tn}"), "name": tn, "base": base, "colors": colors }));
    }
    for a in c.get("fileAssociations").and_then(|v| v.as_array()).unwrap_or(&vec![]) {
        let (e, l) = (a["extension"].as_str().unwrap_or("").trim_start_matches('.'), a["language"].as_str().unwrap_or(""));
        if e.is_empty() || e.len() > 20 || !e.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { return Err("A file association needs a simple 'extension' such as 'cfg'.".into()); }
        if !LANGUAGES.contains(&l) { return Err(format!("File association '.{e}': language '{l}' is not built into the editor.")); }
        assoc.push(json!({ "extension": e.to_lowercase(), "language": l }));
    }
    for s in c.get("snippets").and_then(|v| v.as_array()).unwrap_or(&vec![]) {
        let l = s["language"].as_str().unwrap_or(""); if !LANGUAGES.contains(&l) { return Err(format!("Snippets: language '{l}' is not built into the editor.")); }
        let items = s["items"].as_array().ok_or("Snippets need an 'items' list.")?; if items.len() > 200 { return Err("Too many snippets in one set.".into()); }
        for i in items { let (p, b) = (i["prefix"].as_str().unwrap_or(""), i["body"].as_str().unwrap_or("")); if p.is_empty() || p.len() > 40 || b.is_empty() || b.len() > 4000 { return Err("Each snippet needs a 'prefix' (up to 40) and a 'body' (up to 4000 characters).".into()); }
            snips.push(json!({ "language": l, "prefix": p, "body": b, "description": i["description"].as_str().unwrap_or("") })); }
    }
    if themes.is_empty() && assoc.is_empty() && snips.is_empty() { return Err("The extension contributes nothing.".into()); }
    Ok(json!({ "id": id, "name": name, "version": version, "license": lic, "description": m["description"].as_str().unwrap_or(""), "themes": themes, "fileAssociations": assoc, "snippets": snips }))
}

impl Service {
    pub(crate) fn extensions_op(&self, op: &str, a: &Args) -> Res {
        let dir = self.cfg.data_dir.join("extensions");
        match op {
            "extensions.list" => {
                let disabled: Vec<String> = a.raw("disabled").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                let (mut ok, mut bad) = (vec![], vec![]);
                if let Ok(rd) = fs::read_dir(&dir) {
                    let mut names: Vec<_> = rd.flatten().filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false)).map(|e| e.file_name().to_string_lossy().to_string()).collect(); names.sort();
                    for n in names { match load(&dir, &n) { Ok(v) => { let mut v = v; v["enabled"] = json!(!disabled.contains(&n)); ok.push(v); } Err(why) => bad.push(json!({ "folder": n, "reason": why })) } }
                }
                Ok(json!({ "folder": dir.to_string_lossy(), "exists": dir.is_dir(), "extensions": ok, "rejected": bad, "allowed_licenses": ALLOWED_LICENSES, "languages": LANGUAGES, "unsupported": UNSUPPORTED }))
            }
            "extensions.ensure_folder" => { fs::create_dir_all(&dir).map_err(|e| ApiError::invalid(format!("The extensions folder could not be created: {e}")))?; Ok(json!({ "folder": dir.to_string_lossy() })) }
            _ => Err(ApiError::invalid(format!("unknown operation '{op}'"))),
        }
    }
}
fn load(root: &Path, name: &str) -> Result<Value, String> {
    let p = root.join(name).join("cindrix-extension.json");
    let md = fs::symlink_metadata(&p).map_err(|_| "No cindrix-extension.json in this folder.".to_string())?;
    if !md.is_file() { return Err("cindrix-extension.json must be a regular file.".into()); } if md.len() > MAX_MANIFEST { return Err("The manifest is larger than 256 KB.".into()); }
    let t = fs::read_to_string(&p).map_err(|e| format!("The manifest could not be read: {e}"))?;
    let m: Value = serde_json::from_str(&t).map_err(|e| format!("The manifest is not valid JSON: {e}"))?;
    validate(name, &m)
}
