use crate::args::Args;
use crate::error::ApiError;
use crate::service::{Res, Service};
use crate::summary::parse_github_slug;
use cindrix_git::{CancelToken, Repo};
use cindrix_github::ReleaseDraft;
use serde_json::{json, Value};
use std::path::PathBuf;

impl Service {
    /// `(owner, name)` of the repository's GitHub origin, or an explanatory error.
    fn slug(&self, a: &Args, c: CancelToken) -> Result<(String, String, Repo), ApiError> {
        let r = self.open_repo(a, c, false)?;
        let url = r.remotes()?.into_iter().find(|x| x.name == "origin").map(|x| x.fetch_url);
        let (o, n) = url.as_deref().and_then(parse_github_slug).ok_or_else(|| ApiError::new("no_github_remote", "This repository has no GitHub origin, so GitHub Actions and Releases are not available for it."))?;
        Ok((o, n, r))
    }

    pub(crate) fn actions_op(&self, op: &str, a: &Args, c: CancelToken) -> Res {
        let (o, n, repo) = self.slug(a, c)?;
        let gh = self.gh()?;
        let dir = || -> Result<PathBuf, ApiError> { Ok(PathBuf::from(a.s("dest_dir")?)) };
        match op {
            "actions.workflows" => Ok(json!(gh.list_workflows(&o, &n)?)),
            "actions.runs" => Ok(json!(gh.list_runs(&o, &n, a.os("branch").as_deref(), a.ou("workflow_id"), a.ou("per_page").unwrap_or(30) as u32)?)),
            "actions.run" => {
                let id = a.u("run_id")?;
                Ok(json!({ "run": gh.get_run(&o, &n, id)?, "jobs": gh.list_jobs(&o, &n, id)?, "artifacts": gh.list_artifacts(&o, &n, id)? }))
            }
            "actions.job_log" => Ok(json!({ "text": cindrix_git::redact(&gh.job_log(&o, &n, a.u("job_id")?)?), "note": "Remote content: displayed as text only, never executed." })),
            "actions.download_logs" => Ok(json!({ "path": gh.download_run_logs(&o, &n, a.u("run_id")?, &dir()?)?.display().to_string() })),
            "actions.download_artifact" => {
                let id = a.u("artifact_id")?;
                let art = gh.list_artifacts(&o, &n, a.u("run_id")?)?.into_iter().find(|x| x.id == id).ok_or_else(|| ApiError::new("not_found", "Artifact not found or expired."))?;
                Ok(json!({ "path": gh.download_artifact(&o, &n, &art, &dir()?)?.display().to_string(), "note": "Saved as a ZIP. It was not opened or executed." }))
            }
            "actions.cancel" => { gh.cancel_run(&o, &n, a.u("run_id")?)?; Ok(json!({ "ok": true })) }
            "actions.rerun" => { gh.rerun(&o, &n, a.u("run_id")?, a.b("failed_only"))?; Ok(json!({ "ok": true })) }
            "actions.rerun_job" => { gh.rerun_job(&o, &n, a.u("job_id")?)?; Ok(json!({ "ok": true })) }
            "actions.dispatch_info" => {
                let r = a.os("ref").unwrap_or_else(|| repo.default_branch().unwrap_or_else(|| "main".into()));
                Ok(json!(gh.workflow_dispatch_info(&o, &n, &a.s("path")?, &r)?))
            }
            "actions.dispatch" => {
                let r = a.s("ref")?;
                let info = gh.workflow_dispatch_info(&o, &n, &a.s("path")?, &r)?;
                gh.dispatch(&o, &n, a.u("workflow_id")?, &r, &a.pairs("inputs"), &info)?;
                Ok(json!({ "ok": true, "note": "Dispatched against the remote ref. Uncommitted or unpushed local changes are not included." }))
            }
            "releases.list" => Ok(json!({ "releases": gh.list_releases(&o, &n)?, "repo": { "owner": o, "name": n } })),
            "releases.create" | "releases.update" => {
                if !a.b("confirmed") { return Err(ApiError::new("confirmation_required", "Publishing or editing a release changes what others can see. Confirm to continue.")); }
                let d = ReleaseDraft { tag_name: a.s("tag_name")?, target_commitish: a.os("target"), name: a.os("name").unwrap_or_default(), body: a.os("body").unwrap_or_default(), draft: a.b("draft"), prerelease: a.b("prerelease"), make_latest: a.raw("make_latest").and_then(|v| v.as_bool()) };
                let rel = if op == "releases.create" { gh.create_release(&o, &n, &d)? } else { gh.update_release(&o, &n, a.u("release_id")?, &d)? };
                Ok(json!(rel))
            }
            "releases.upload" => {
                if !a.b("confirmed") { return Err(ApiError::new("confirmation_required", "Uploading attaches the file to a release. Confirm to continue.")); }
                Ok(json!(gh.upload_asset(&o, &n, a.u("release_id")?, &PathBuf::from(a.s("file")?))?))
            }
            "releases.download_asset" => {
                let id = a.u("asset_id")?;
                let rel = gh.list_releases(&o, &n)?;
                let asset = rel.iter().flat_map(|r| r.assets.iter()).find(|x| x.id == id).cloned().ok_or_else(|| ApiError::new("not_found", "Asset not found."))?;
                Ok(json!({ "path": gh.download_asset(&o, &n, &asset, &dir()?)?.display().to_string() }))
            }
            "releases.visibility" => { let r = gh.get_repo(&o, &n)?; Ok(json!({ "private": r.private, "full_name": r.full_name })) }
            _ => Err(ApiError::invalid(format!("unknown operation '{op}'"))),
        }
        .map(|v: Value| v)
    }
}
