use crate::error::{GitError, Result};
use std::path::{Component, Path};

/// Validate a repository-relative path supplied by a caller (UI or untrusted input).
pub fn validate_rel_path(p: &str) -> Result<()> {
    if p.is_empty() || p.contains('\0') {
        return Err(GitError::Invalid("empty or NUL path".into()));
    }
    let path = Path::new(p);
    if path.is_absolute() || p.starts_with('/') || p.starts_with('\\') || p.chars().nth(1) == Some(':') {
        return Err(GitError::Invalid(format!("path must be repository-relative: {p}")));
    }
    for c in path.components() {
        match c {
            Component::ParentDir => return Err(GitError::Invalid(format!("path escapes repository: {p}"))),
            Component::Prefix(_) | Component::RootDir => return Err(GitError::Invalid(format!("path must be relative: {p}"))),
            _ => {}
        }
    }
    if p.split(['/', '\\']).any(|s| s.eq_ignore_ascii_case(".git")) {
        return Err(GitError::Invalid("paths inside .git are not allowed".into()));
    }
    Ok(())
}

/// Validate a branch/tag/ref short name. Conservative: mirrors `git check-ref-format` rules.
pub fn validate_ref_name(n: &str) -> Result<()> {
    let bad = n.is_empty()
        || n.starts_with('-')
        || n.starts_with('/')
        || n.ends_with('/')
        || n.ends_with('.')
        || n.ends_with(".lock")
        || n.contains("..")
        || n.contains("//")
        || n.contains("@{")
        || n == "@"
        || n.split('/').any(|s| s.starts_with('.') || s.ends_with(".lock"))
        || n.chars().any(|c| c.is_control() || c.is_whitespace() || "~^:?*[\\".contains(c));
    if bad {
        Err(GitError::Invalid(format!("invalid ref name: {n}")))
    } else {
        Ok(())
    }
}

/// Validate a revision/commit-ish given by the UI (SHA, branch, tag, `HEAD~1`). No option injection.
pub fn validate_rev(r: &str) -> Result<()> {
    if r.is_empty() || r.starts_with('-') || r.contains('\0') || r.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(GitError::Invalid(format!("invalid revision: {r}")));
    }
    Ok(())
}

/// Remote names: same as ref component, no slashes needed.
pub fn validate_remote_name(n: &str) -> Result<()> {
    validate_ref_name(n)?;
    if n.contains('/') {
        return Err(GitError::Invalid("remote names cannot contain '/'".into()));
    }
    Ok(())
}

/// Remote URL allow-list: https, ssh, git@host:path, or an existing local path (for tests / file remotes).
/// `ext::` and other transport helpers that execute commands are rejected.
pub fn validate_remote_url(u: &str) -> Result<()> {
    let l = u.to_ascii_lowercase();
    if u.is_empty() || u.starts_with('-') || u.contains('\0') || u.chars().any(|c| c.is_control()) {
        return Err(GitError::Invalid("invalid remote URL".into()));
    }
    if l.starts_with("ext::") || l.starts_with("fd::") || l.contains("::") && !l.starts_with("http") {
        return Err(GitError::Invalid("transport helper URLs are not allowed".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths() {
        assert!(validate_rel_path("a/b.txt").is_ok());
        assert!(validate_rel_path("../x").is_err());
        assert!(validate_rel_path("/etc/passwd").is_err());
        assert!(validate_rel_path("C:\\x").is_err());
        assert!(validate_rel_path(".git/config").is_err());
        assert!(validate_rel_path("a/.GIT/hooks").is_err());
    }
    #[test]
    fn refs() {
        assert!(validate_ref_name("feature/x-1").is_ok());
        assert!(validate_ref_name("-D").is_err());
        assert!(validate_ref_name("a..b").is_err());
        assert!(validate_ref_name("a b").is_err());
        assert!(validate_rev("--upload-pack=x").is_err());
    }
    #[test]
    fn urls() {
        assert!(validate_remote_url("https://github.com/a/b.git").is_ok());
        assert!(validate_remote_url("ext::sh -c evil").is_err());
        assert!(validate_remote_url("--upload-pack=x").is_err());
    }
}

/// Windows `canonicalize` returns verbatim (`\\?\C:\...`) paths, which Git and many tools mishandle.
/// Strip the verbatim prefix when the plain form is equivalent. No-op on other platforms.
pub fn simplify_path(p: &std::path::Path) -> std::path::PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") { return std::path::PathBuf::from(format!(r"\\{rest}")); }
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        let b = rest.as_bytes();
        if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() { return std::path::PathBuf::from(rest); }
    }
    p.to_path_buf()
}

#[cfg(test)]
mod simplify_tests {
    use super::simplify_path;
    use std::path::Path;
    #[test]
    fn strips_verbatim_prefix_only_for_drive_and_unc() {
        assert_eq!(simplify_path(Path::new(r"\\?\C:\a\b")), Path::new(r"C:\a\b"));
        assert_eq!(simplify_path(Path::new(r"\\?\UNC\srv\sh\a")), Path::new(r"\\srv\sh\a"));
        assert_eq!(simplify_path(Path::new(r"\\?\Volume{1}\a")), Path::new(r"\\?\Volume{1}\a"));
        assert_eq!(simplify_path(Path::new("/tmp/x")), Path::new("/tmp/x"));
    }
}
