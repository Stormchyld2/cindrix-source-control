use crate::args::Args;
use crate::error::ApiError;
use crate::service::{Res, Service};
use cindrix_git::*;
use serde_json::{json, Value};

fn j<T: serde::Serialize>(v: T) -> Res { Ok(serde_json::to_value(v)?) }

fn strategy(a: &Args, default: &str) -> PullStrategy {
    match a.os("strategy").unwrap_or_else(|| default.to_string()).as_str() { "rebase" => PullStrategy::Rebase, "ff_only" | "ff-only" => PullStrategy::FastForwardOnly, _ => PullStrategy::Merge }
}

impl Service {
    pub(crate) fn repo_op(&self, op: &str, a: &Args, c: CancelToken) -> Res {
        let network = matches!(op, "repo.fetch" | "repo.pull" | "repo.push" | "repo.sync" | "repo.push_tag" | "repo.remote_tags" | "repo.rename_branch_remote" | "repo.tag_states" | "repo.fetch_tag" | "repo.delete_remote_tag" | "repo.remote_branches");
        let r = self.open_repo(a, c, network)?;
        let (prefs, _) = { let (s, w) = self.settings()?; (s.preferences, w) };
        match op {
            "repo.status" => {
                let st = r.status()?;
                let (n, e) = r.identity();
                let mut v = serde_json::to_value(&st)?;
                v["identity"] = json!({ "name": n, "email": e });
                v["remotes"] = json!(r.remotes()?);
                v["root"] = json!(r.root.display().to_string());
                v["default_branch"] = json!(r.default_branch());
                v["last_commit"] = json!(r.log(&LogQuery { limit: 1, ..Default::default() })?.into_iter().next());
                Ok(v)
            }
            "repo.stage" => { if a.b("all") { r.stage_all()? } else { r.stage(&a.strs("paths"))? } Ok(json!({ "ok": true })) }
            "repo.unstage" => { if a.b("all") { r.unstage_all()? } else { r.unstage(&a.strs("paths"))? } Ok(json!({ "ok": true })) }
            "repo.discard" => { r.discard(&a.strs("paths"), a.b("confirmed"))?; Ok(json!({ "ok": true })) }
            "repo.diff" => {
                let src = match a.s("source")?.as_str() { "staged" => DiffSource::Staged, "head" => DiffSource::WorkingVsHead, _ => DiffSource::Unstaged };
                j(r.diff_file(&a.s("file")?, src)?)
            }
            "repo.apply_hunk" => { r.apply_hunk(&a.s("file")?, a.u("hunk")? as usize, &a.usizes("lines"), a.b("unstage"))?; Ok(json!({ "ok": true })) }
            "repo.commit" => {
                let (n, e) = (a.os("author_name").or_else(|| Some(prefs.git_user_name.clone()).filter(|s| !s.is_empty() && r.identity().0.is_none())),
                              a.os("author_email").or_else(|| Some(prefs.git_user_email.clone()).filter(|s| !s.is_empty() && r.identity().1.is_none())));
                j(r.commit(&CommitOptions { message: a.s("message")?, author_name: n, author_email: e })?)
            }
            "repo.log" => {
                let q = LogQuery { rev: a.os("rev"), skip: a.ou("skip").unwrap_or(0) as usize, limit: a.ou("limit").unwrap_or(100) as usize, search: a.os("search"), author: a.os("author"), since: a.os("since"), path: a.os("path") };
                Ok(json!({ "commits": r.log(&q)?, "total": r.commit_count(q.rev.as_deref())? }))
            }
            "repo.commit_detail" => j(r.commit_detail(&a.s("sha")?)?),
            "repo.commit_file_diff" => j(r.commit_file_diff(&a.s("sha")?, &a.s("file")?)?),
            "repo.file_content" => {
                let rev = a.os("rev").unwrap_or_default();
                let bytes = r.file_bytes(&rev, &a.s("file")?)?;
                let binary = bytes.iter().take(8000).any(|b| *b == 0);
                Ok(json!({ "binary": binary, "size": bytes.len(), "text": if binary { Value::Null } else { json!(String::from_utf8_lossy(&bytes[..bytes.len().min(2_000_000)])) }, "truncated": bytes.len() > 2_000_000 }))
            }
            "repo.file_history" => Ok(json!({ "commits": r.log(&LogQuery { path: Some(a.s("file")?), limit: 100, ..Default::default() })? })),
            "repo.restore_preview" => j(r.restore_preview(&a.s("rev")?, &a.s("file")?)?),
            "repo.restore" => { r.restore_file(&a.s("rev")?, &a.s("file")?, a.b("confirmed"))?; Ok(json!({ "ok": true })) }
            "repo.revert" => { r.revert_commit(&a.s("sha")?)?; Ok(json!({ "ok": true })) }
            "repo.branches" => j(r.branches()?),
            "repo.create_branch" => { r.create_branch(&a.s("name")?, a.os("start").as_deref(), a.b("switch"))?; Ok(json!({ "ok": true })) }
            "repo.switch" => { r.switch_branch(&a.s("name")?)?; Ok(json!({ "ok": true })) }
            "repo.delete_branch" => { r.delete_branch(&a.s("name")?, a.b("force"), a.b("confirmed"))?; Ok(json!({ "ok": true })) }
            "repo.set_upstream" => { r.set_upstream(&a.s("branch")?, &a.s("upstream")?)?; Ok(json!({ "ok": true })) }
            "repo.merge" => j(r.merge(&a.s("branch")?, a.b("allow_dirty"))?),
            "repo.compare" => { let (l, rr) = r.compare(&a.s("base")?, &a.s("head")?)?; Ok(json!({ "only_in_base": l, "only_in_head": rr })) }
            "repo.fetch" => {
                // Fetch always prunes stale remote-tracking references (never local branches) and verifies the outcome.
                let remotes: Vec<String> = match a.os("remote") { Some(x) => vec![x], None => r.remotes()?.into_iter().map(|x| x.name).collect() };
                let (mut out, mut pruned, mut stale, mut verified) = (String::new(), vec![], vec![], true);
                for name in &remotes {
                    let rep = r.fetch_reconciled(name)?;
                    if !rep.output.is_empty() { out.push_str(&rep.output); out.push('\n'); }
                    pruned.extend(rep.pruned.iter().map(|b| format!("{name}/{b}"))); stale.extend(rep.stale.iter().map(|b| format!("{name}/{b}"))); verified &= rep.verified;
                }
                let note = if !stale.is_empty() { format!("Fetch finished, but these remote-tracking branches are not on the remote and could not be removed: {}.", stale.join(", ")) }
                    else if !pruned.is_empty() { format!("Fetched. Removed {} obsolete remote-tracking branch(es): {}.", pruned.len(), pruned.join(", ")) }
                    else { "Fetched. Remote-tracking branches match the remote.".to_string() };
                Ok(json!({ "output": out.trim(), "pruned": pruned, "stale": stale, "verified": verified && remotes.len() > 0, "note": note }))
            }
            "repo.pull" => Ok(json!({ "output": r.pull(strategy(a, &prefs.pull_strategy))? })),
            "repo.push" => {
                let remote = a.os("remote").unwrap_or_else(|| "origin".into());
                let branch = match a.os("branch") { Some(b) => b, None => r.status()?.branch.ok_or_else(|| ApiError::invalid("detached HEAD"))? };
                Ok(json!({ "output": r.push(&remote, &branch, a.b("set_upstream"))? }))
            }
            "repo.sync" => j(r.sync(&a.os("remote").unwrap_or_else(|| "origin".into()), strategy(a, &prefs.pull_strategy))?),
            "repo.remotes" => j(r.remotes()?),
            "repo.add_remote" => { r.add_remote(&a.s("name")?, &a.s("url")?)?; Ok(json!({ "ok": true })) }
            "repo.set_remote_url" => { r.set_remote_url(&a.s("name")?, &a.s("url")?, a.b("confirmed"))?; Ok(json!({ "ok": true })) }
            "repo.tags" => j(r.tags()?),
            "repo.remote_tags" => j(r.remote_tags(&a.os("remote").unwrap_or_else(|| "origin".into()))?),
            "repo.rename_branch" => j(r.rename_branch(&a.s("old")?, &a.s("new")?)?),
            "repo.rename_branch_remote" => {
                // Separate, explicitly authorized remote step. The caller renames locally first; this renames on GitHub, then
                // fetches and re-points the local upstream. A failure leaves the (already renamed) local branch intact.
                if !a.b("confirmed") { return Err(ApiError::new("confirmation_required", "Renaming a branch on GitHub needs explicit confirmation.")); }
                let (old, new) = (a.s("old")?, a.s("new")?);
                let url = r.remotes()?.into_iter().find(|x| x.name == "origin").map(|x| x.fetch_url);
                let (o, n) = url.as_deref().and_then(crate::summary::parse_github_slug).ok_or_else(|| ApiError::new("no_github_remote", "This repository has no GitHub origin."))?;
                let gh = self.gh()?;
                let got = gh.rename_branch(&o, &n, &old, &new)?;
                let fetched = r.fetch_reconciled("origin");
                let mut note = format!("Renamed {old} to {got} on GitHub.");
                if fetched.is_ok() && r.set_upstream(&new, &format!("origin/{got}")).is_ok() { note.push_str(" The local branch now tracks the renamed remote branch."); }
                else { note.push_str(" The remote was renamed but the local tracking link could not be updated automatically; run Fetch, then set the upstream in Branches."); }
                Ok(json!({ "remote_name": got, "note": note }))
            }
            "repo.tag_states" => { let rt = r.remote_tag_refs(&a.os("remote").unwrap_or_else(|| "origin".into()))?; j(r.tag_states(&rt)?) }
            "repo.remote_branches" => j(r.remote_branch_refs(&a.os("remote").unwrap_or_else(|| "origin".into()))?),
            "repo.fetch_tag" => Ok(json!({ "output": r.fetch_tag(&a.os("remote").unwrap_or_else(|| "origin".into()), &a.s("name")?)? })),
            "repo.delete_remote_tag" => Ok(json!({ "output": r.delete_remote_tag(&a.os("remote").unwrap_or_else(|| "origin".into()), &a.s("name")?, a.b("confirmed"))? })),
            "repo.resolve_commit" => j(r.resolve_commit(&a.s("rev")?)?),
            "repo.tag_detail" => j(r.tag_detail(&a.s("name")?)?),
            "repo.create_tag" => { r.create_tag(&a.s("name")?, a.os("target").as_deref(), &a.s("message")?)?; Ok(json!({ "ok": true })) }
            "repo.delete_tag" => { r.delete_tag(&a.s("name")?, a.b("confirmed"))?; Ok(json!({ "ok": true })) }
            "repo.push_tag" => Ok(json!({ "output": r.push_tag(&a.os("remote").unwrap_or_else(|| "origin".into()), &a.s("name")?)? })),
            "repo.conflicts" => {
                let files: Vec<ConflictFile> = r.conflicted_paths()?.iter().map(|p| r.conflict_file(p)).collect::<std::result::Result<_, _>>()?;
                let st = r.status()?;
                Ok(json!({ "files": files.iter().map(|f| json!({ "path": f.path, "binary": f.binary })).collect::<Vec<_>>(), "merge_in_progress": st.merge_in_progress, "rebase_in_progress": st.rebase_in_progress }))
            }
            "repo.conflict_file" => j(r.conflict_file(&a.s("file")?)?),
            "repo.resolve" => {
                if let Some(side) = a.os("side") { r.resolve_with_side(&a.s("file")?, if side == "theirs" { Side::Theirs } else { Side::Ours })?; }
                else { r.resolve_with_content(&a.s("file")?, &a.s("content")?, false)?; }
                Ok(json!({ "ok": true }))
            }
            "repo.abort" => { r.abort_operation()?; Ok(json!({ "ok": true })) }
            "repo.continue" => { r.continue_operation()?; Ok(json!({ "ok": true })) }
            "repo.gitignore_read" => Ok(json!({ "content": r.read_gitignore()? })),
            "repo.gitignore_preview" => j(r.preview_gitignore(&a.s("content").or_else(|_| Ok::<_, ApiError>(String::new()))?)?),
            "repo.gitignore_write" => { r.write_gitignore(&a.0.get("content").and_then(|v| v.as_str()).unwrap_or("").to_string())?; Ok(json!({ "ok": true })) }
            _ => Err(ApiError::invalid(format!("unknown operation '{op}'"))),
        }
    }
}
