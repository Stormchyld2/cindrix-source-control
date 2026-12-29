//! `proc.*` operations over the shared process service.
use crate::args::Args;
use crate::error::ApiError;
use crate::ops_fs::confine;
use crate::process::{self, StartSpec};
use crate::service::{Res, Service};
use cindrix_git::CancelToken;
use serde_json::json;

impl Service {
    pub(crate) fn proc_op(&self, op: &str, a: &Args, _c: CancelToken) -> Res {
        match op {
            "proc.shells" => Ok(json!({ "shells": process::available_shells() })),
            "proc.start" => {
                let root = self.resolve_path(a)?;
                let cwd_rel = a.os("cwd").unwrap_or_default();
                let cwd = if cwd_rel.is_empty() { root.clone() } else { confine(&root, &cwd_rel, false)? };
                if !cwd.is_dir() { return Err(ApiError::invalid("The working folder does not exist.")); }
                let modifies = a.b("modifies");
                // A command that changes things (installs, writes, deletes) only runs after an explicit, per-run confirmation.
                if modifies && !a.b("confirmed") { return Err(ApiError::new("confirmation_required", "This command can change files or install software. Review it and confirm before it runs.")); }
                let program = a.os("program"); let command = a.os("command").unwrap_or_default();
                if program.is_none() && command.trim().is_empty() && !a.b("interactive") { return Err(ApiError::invalid("Enter a command to run.")); }
                let spec = StartSpec {
                    repo: a.os("repo"), root, cwd, cwd_rel, shell: a.os("shell").unwrap_or_else(|| if cfg!(windows) { "powershell".into() } else { "sh".into() }), command,
                    program, args: a.strs("args"), label: a.os("label").unwrap_or_else(|| "Command".into()), interactive: a.b("interactive"), modifies, timeout_secs: a.ou("timeout_secs"),
                    git_bash: None, env: a.pairs("env"),
                };
                self.procs.start(spec)
            }
            "proc.poll" => self.procs.poll(&a.s("id")?, a.ou("since").unwrap_or(0)),
            "proc.write" => self.procs.write(&a.s("id")?, &a.s("text")?),
            "proc.cancel" => self.procs.cancel(&a.s("id")?),
            "proc.list" => Ok(json!({ "processes": self.procs.list(a.os("repo").as_deref()) })),
            "proc.remove" => Ok(json!({ "removed": self.procs.remove_finished(a.os("id").as_deref()) })),
            _ => Err(ApiError::invalid(format!("unknown operation '{op}'"))),
        }
    }
}
