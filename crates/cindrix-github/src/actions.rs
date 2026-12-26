use crate::client::Client;
use crate::error::{GhError, Result};
use crate::repos::check_slug;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Workflow { pub id: u64, pub name: String, pub path: String, pub state: String }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Actor { pub login: String }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkflowRun {
    pub id: u64, pub name: Option<String>, pub display_title: Option<String>, pub run_number: u64, pub run_attempt: Option<u64>,
    pub head_branch: Option<String>, pub head_sha: String, pub event: String, pub status: Option<String>, pub conclusion: Option<String>,
    pub workflow_id: u64, pub created_at: String, pub updated_at: String, pub run_started_at: Option<String>, pub html_url: String,
    pub actor: Option<Actor>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Step { pub name: String, pub status: String, pub conclusion: Option<String>, pub number: u64, pub started_at: Option<String>, pub completed_at: Option<String> }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Job {
    pub id: u64, pub name: String, pub status: String, pub conclusion: Option<String>, pub started_at: Option<String>, pub completed_at: Option<String>,
    pub runner_name: Option<String>, #[serde(default)] pub labels: Vec<String>, #[serde(default)] pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Artifact { pub id: u64, pub name: String, pub size_in_bytes: u64, pub expired: bool, pub expires_at: Option<String>, pub created_at: Option<String> }

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
pub struct DispatchInput { pub name: String, pub description: String, pub required: bool, pub default: Option<String>, pub kind: String, pub options: Vec<String> }

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
pub struct DispatchInfo { pub supports_dispatch: bool, pub inputs: Vec<DispatchInput> }

/// Parse the `on.workflow_dispatch` declaration of a workflow file. Only declared inputs are returned.
pub fn parse_dispatch(yaml: &str) -> DispatchInfo {
    let Ok(doc) = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(yaml) else { return DispatchInfo::default() };
    let on = doc.get("on").or_else(|| doc.as_mapping().and_then(|m| m.get(serde_yaml_ng::Value::Bool(true))));
    let Some(on) = on else { return DispatchInfo::default() };
    let wd = match on {
        serde_yaml_ng::Value::Mapping(m) => m.get("workflow_dispatch").cloned(),
        serde_yaml_ng::Value::Sequence(s) => s.iter().any(|x| x.as_str() == Some("workflow_dispatch")).then(|| serde_yaml_ng::Value::Null),
        serde_yaml_ng::Value::String(s) => (s == "workflow_dispatch").then(|| serde_yaml_ng::Value::Null),
        _ => None,
    };
    let Some(wd) = wd else { return DispatchInfo::default() };
    let mut info = DispatchInfo { supports_dispatch: true, inputs: vec![] };
    if let Some(inputs) = wd.get("inputs").and_then(|i| i.as_mapping()) {
        for (k, v) in inputs {
            let s = |n: &str| v.get(n).map(|x| match x { serde_yaml_ng::Value::String(s) => s.clone(), serde_yaml_ng::Value::Bool(b) => b.to_string(), serde_yaml_ng::Value::Number(n) => n.to_string(), _ => String::new() });
            info.inputs.push(DispatchInput {
                name: k.as_str().unwrap_or("").to_string(), description: s("description").unwrap_or_default(),
                required: v.get("required").and_then(|r| r.as_bool()).unwrap_or(false), default: s("default"),
                kind: s("type").unwrap_or_else(|| "string".into()),
                options: v.get("options").and_then(|o| o.as_sequence()).map(|o| o.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
            });
        }
    }
    info
}

/// Make an artifact/log name safe as a local file name (no separators, no reserved Windows names).
pub fn safe_file_name(name: &str) -> String {
    let mut s: String = name.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    s = s.trim().trim_matches('.').to_string();
    if s.is_empty() { s = "download".into(); }
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    if ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit())) { s = format!("_{s}"); }
    s.chars().take(150).collect()
}

/// Write to `dir` without overwriting: picks `name (1).ext` when needed. Never executes downloaded content.
pub fn save_download(dir: &Path, name: &str, data: &[u8]) -> Result<std::path::PathBuf> {
    if !dir.is_absolute() || !dir.is_dir() { return Err(GhError::Invalid("choose an existing absolute destination folder".into())); }
    let base = safe_file_name(name);
    let (stem, ext) = match base.rsplit_once('.') { Some((a, b)) => (a.to_string(), format!(".{b}")), None => (base.clone(), String::new()) };
    for n in 0..1000 {
        let f = if n == 0 { format!("{stem}{ext}") } else { format!("{stem} ({n}){ext}") };
        let p = dir.join(&f);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(mut file) => { use std::io::Write; file.write_all(data)?; return Ok(p); }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(GhError::Io("could not find a free file name".into()))
}

fn repo_path(o: &str, r: &str) -> Result<String> { check_slug(o)?; check_slug(r)?; Ok(format!("/repos/{o}/{r}")) }

impl Client {
    pub fn list_workflows(&self, o: &str, r: &str) -> Result<Vec<Workflow>> {
        self.paginate(&format!("{}/actions/workflows?per_page=100", repo_path(o, r)?), 5, |v| v.get("workflows").cloned().unwrap_or(Value::Array(vec![])))
    }
    pub fn list_runs(&self, o: &str, r: &str, branch: Option<&str>, workflow_id: Option<u64>, per_page: u32) -> Result<Vec<WorkflowRun>> {
        let mut p = match workflow_id { Some(w) => format!("{}/actions/workflows/{w}/runs?per_page={per_page}", repo_path(o, r)?), None => format!("{}/actions/runs?per_page={per_page}", repo_path(o, r)?) };
        if let Some(b) = branch { if b.chars().any(|c| c.is_control() || "&#? ".contains(c)) { return Err(GhError::Invalid("invalid branch".into())); } p.push_str(&format!("&branch={b}")); }
        let v: Value = self.get_json(&p)?;
        serde_json::from_value(v.get("workflow_runs").cloned().unwrap_or(Value::Array(vec![]))).map_err(|e| GhError::Http { status: 200, message: e.to_string() })
    }
    pub fn get_run(&self, o: &str, r: &str, run: u64) -> Result<WorkflowRun> { self.get_json(&format!("{}/actions/runs/{run}", repo_path(o, r)?)) }
    pub fn list_jobs(&self, o: &str, r: &str, run: u64) -> Result<Vec<Job>> {
        self.paginate(&format!("{}/actions/runs/{run}/jobs?per_page=100&filter=latest", repo_path(o, r)?), 5, |v| v.get("jobs").cloned().unwrap_or(Value::Array(vec![])))
    }
    /// Plain-text job log (untrusted remote content: display only).
    pub fn job_log(&self, o: &str, r: &str, job: u64) -> Result<String> {
        let b = self.get_following_redirect(&format!("{}/actions/jobs/{job}/logs", repo_path(o, r)?))?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    }
    pub fn download_run_logs(&self, o: &str, r: &str, run: u64, dir: &Path) -> Result<std::path::PathBuf> {
        let b = self.get_following_redirect(&format!("{}/actions/runs/{run}/logs", repo_path(o, r)?))?;
        save_download(dir, &format!("run-{run}-logs.zip"), &b)
    }
    pub fn list_artifacts(&self, o: &str, r: &str, run: u64) -> Result<Vec<Artifact>> {
        self.paginate(&format!("{}/actions/runs/{run}/artifacts?per_page=100", repo_path(o, r)?), 5, |v| v.get("artifacts").cloned().unwrap_or(Value::Array(vec![])))
    }
    pub fn download_artifact(&self, o: &str, r: &str, a: &Artifact, dir: &Path) -> Result<std::path::PathBuf> {
        if a.expired { return Err(GhError::NotFound(format!("artifact '{}' has expired", a.name))); }
        let b = self.get_following_redirect(&format!("{}/actions/artifacts/{}/zip", repo_path(o, r)?, a.id))?;
        save_download(dir, &format!("{}.zip", a.name), &b)
    }
    pub fn cancel_run(&self, o: &str, r: &str, run: u64) -> Result<()> { self.request("POST", &format!("{}/actions/runs/{run}/cancel", repo_path(o, r)?), None).map(|_| ()) }
    pub fn rerun(&self, o: &str, r: &str, run: u64, failed_only: bool) -> Result<()> {
        let tail = if failed_only { "rerun-failed-jobs" } else { "rerun" };
        self.request("POST", &format!("{}/actions/runs/{run}/{tail}", repo_path(o, r)?), None).map(|_| ())
    }
    pub fn rerun_job(&self, o: &str, r: &str, job: u64) -> Result<()> { self.request("POST", &format!("{}/actions/jobs/{job}/rerun", repo_path(o, r)?), None).map(|_| ()) }

    /// Read the workflow file at `git_ref` and report which inputs it declares. Never invents inputs.
    pub fn workflow_dispatch_info(&self, o: &str, r: &str, path: &str, git_ref: &str) -> Result<DispatchInfo> {
        if path.contains("..") || path.starts_with('/') { return Err(GhError::Invalid("invalid workflow path".into())); }
        if git_ref.chars().any(|c| c.is_control() || "&#? ".contains(c)) { return Err(GhError::Invalid("invalid ref".into())); }
        let url = format!("{}{}/contents/{path}?ref={git_ref}", self.api_base, repo_path(o, r)?);
        let resp = self.raw_accept("GET", &url, None, None, true, "application/vnd.github.raw+json")?;
        Ok(parse_dispatch(&String::from_utf8_lossy(&resp.body)))
    }

    /// Trigger `workflow_dispatch`. Inputs must be declared by the workflow; validated here against `info`.
    pub fn dispatch(&self, o: &str, r: &str, workflow_id: u64, git_ref: &str, inputs: &[(String, String)], info: &DispatchInfo) -> Result<()> {
        if !info.supports_dispatch { return Err(GhError::Invalid("this workflow does not declare workflow_dispatch".into())); }
        let mut m = serde_json::Map::new();
        for (k, v) in inputs {
            if !info.inputs.iter().any(|i| &i.name == k) { return Err(GhError::Invalid(format!("workflow does not declare input '{k}'"))); }
            m.insert(k.clone(), Value::String(v.clone()));
        }
        for i in &info.inputs { if i.required && i.default.is_none() && !m.contains_key(&i.name) { return Err(GhError::Invalid(format!("required input '{}' is missing", i.name))); } }
        self.request("POST", &format!("{}/actions/workflows/{workflow_id}/dispatches", repo_path(o, r)?), Some(&json!({ "ref": git_ref, "inputs": Value::Object(m) }))).map(|_| ())
    }
}
