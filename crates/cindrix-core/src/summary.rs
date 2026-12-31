use cindrix_git::{GitRunner, Repo};
use cindrix_store::RepoMapping;
use serde_json::{json, Value};

/// Parse `owner/name` from a GitHub remote URL (https, ssh, scp-like).
pub fn parse_github_slug(url: &str) -> Option<(String, String)> {
    let u = url.trim();
    let rest = u.strip_prefix("https://github.com/").or_else(|| u.strip_prefix("http://github.com/"))
        .or_else(|| u.strip_prefix("git@github.com:")).or_else(|| u.strip_prefix("ssh://git@github.com/"))
        .or_else(|| u.strip_prefix("https://<redacted>@github.com/"))?;
    let rest = rest.trim_end_matches('/').trim_end_matches(".git");
    let (o, n) = rest.split_once('/')?;
    if o.is_empty() || n.is_empty() || n.contains('/') { return None; }
    Some((o.to_string(), n.to_string()))
}

/// Live local state for a mapping. Counts come from the last fetch and are flagged stale.
pub fn summarize(git: &GitRunner, m: &RepoMapping) -> Value {
    let path = std::path::Path::new(&m.local_path);
    let mut v = json!({ "id": m.id, "display_name": m.display_name, "local_path": m.local_path, "remote_full_name": m.remote_full_name,
        "auto_open": m.auto_open, "last_opened": m.last_opened, "exists": path.is_dir(), "is_repo": false });
    if !path.is_dir() { return v; }
    let Ok(repo) = Repo::open(git, path) else { return v };
    v["is_repo"] = json!(true);
    if let Ok(st) = repo.status() {
        v["branch"] = json!(st.branch); v["detached"] = json!(st.detached); v["upstream"] = json!(st.upstream);
        v["ahead"] = json!(st.ahead); v["behind"] = json!(st.behind); v["counts_stale"] = json!(true);
        v["changes"] = json!(st.changes.len()); v["clean"] = json!(st.clean); v["merge_in_progress"] = json!(st.merge_in_progress);
        v["conflicts"] = json!(st.changes.iter().filter(|c| c.conflicted).count());
        v["upstream_gone"] = json!(st.upstream_gone);
    }
    if let Ok(rs) = repo.remotes() {
        // Remote identity comes from the live remote URL, never from the folder name. Prefer origin, then any GitHub remote.
        let o = rs.iter().find(|r| r.name == "origin" && parse_github_slug(&r.fetch_url).is_some())
            .or_else(|| rs.iter().find(|r| parse_github_slug(&r.fetch_url).is_some()))
            .or_else(|| rs.iter().find(|r| r.name == "origin")).or(rs.first());
        v["remote_url"] = json!(o.map(|r| r.fetch_url.clone()));
        if let Some((ow, n)) = o.and_then(|r| parse_github_slug(&r.fetch_url)) {
            v["remote_full_name"] = json!(format!("{ow}/{n}"));
            v["github"] = json!({ "owner": ow, "name": n });
        }
    }
    if let Ok(l) = repo.log(&cindrix_git::LogQuery { limit: 1, ..Default::default() }) {
        if let Some(c) = l.first() { v["last_commit"] = json!({ "short": c.short, "subject": c.subject, "date": c.date_iso, "author": c.author }); }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slugs() {
        assert_eq!(parse_github_slug("https://github.com/Me/Repo.git"), Some(("Me".into(), "Repo".into())));
        assert_eq!(parse_github_slug("git@github.com:me/r.git"), Some(("me".into(), "r".into())));
        assert_eq!(parse_github_slug("https://<redacted>@github.com/me/r"), Some(("me".into(), "r".into())));
        assert_eq!(parse_github_slug("https://gitlab.com/me/r"), None);
        assert_eq!(parse_github_slug("https://github.com/me"), None);
    }
}
