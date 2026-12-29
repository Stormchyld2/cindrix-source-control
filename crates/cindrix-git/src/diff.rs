use crate::error::{GitError, Result};
use crate::repo::Repo;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LineKind { Context, Add, Del, NoNewline }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiffLine { pub kind: LineKind, pub old_no: Option<u32>, pub new_no: Option<u32>, pub text: String }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Hunk {
    pub header: String,
    pub old_start: u32, pub old_len: u32, pub new_start: u32, pub new_len: u32,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct FileDiff {
    pub path: String,
    pub binary: bool,
    pub additions: u32,
    pub deletions: u32,
    /// Patch preamble (`diff --git`, `index`, `---`, `+++`) retained for building partial patches.
    pub preamble: String,
    pub hunks: Vec<Hunk>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DiffSource { Unstaged, Staged, WorkingVsHead }

fn parse_range(s: &str) -> (u32, u32) {
    let s = s.trim_start_matches(['-', '+']);
    let mut p = s.splitn(2, ',');
    let a = p.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let b = p.next().and_then(|x| x.parse().ok()).unwrap_or(1);
    (a, b)
}

/// Parse a unified diff for a single file.
pub fn parse_unified(path: &str, text: &str) -> FileDiff {
    let mut d = FileDiff { path: path.to_string(), ..Default::default() };
    let mut cur: Option<Hunk> = None;
    let (mut o, mut n) = (0u32, 0u32);
    for line in text.split('\n') {
        if cur.is_none() && !line.starts_with("@@") {
            if line.starts_with("Binary files ") || line.starts_with("GIT binary patch") { d.binary = true; }
            if !line.is_empty() { d.preamble.push_str(line); d.preamble.push('\n'); }
            continue;
        }
        if line.starts_with("@@") {
            if let Some(h) = cur.take() { d.hunks.push(h); }
            // @@ -a,b +c,d @@ ctx
            let parts: Vec<&str> = line.split(' ').collect();
            let (os, ol) = parse_range(parts.get(1).copied().unwrap_or("-0,0"));
            let (ns, nl) = parse_range(parts.get(2).copied().unwrap_or("+0,0"));
            o = os; n = ns;
            cur = Some(Hunk { header: line.to_string(), old_start: os, old_len: ol, new_start: ns, new_len: nl, lines: vec![] });
            continue;
        }
        let h = cur.as_mut().unwrap();
        let mut chars = line.chars();
        match chars.next() {
            Some('+') => { d.additions += 1; h.lines.push(DiffLine { kind: LineKind::Add, old_no: None, new_no: Some(n), text: chars.as_str().into() }); n += 1; }
            Some('-') => { d.deletions += 1; h.lines.push(DiffLine { kind: LineKind::Del, old_no: Some(o), new_no: None, text: chars.as_str().into() }); o += 1; }
            Some(' ') => { h.lines.push(DiffLine { kind: LineKind::Context, old_no: Some(o), new_no: Some(n), text: chars.as_str().into() }); o += 1; n += 1; }
            Some('\\') => h.lines.push(DiffLine { kind: LineKind::NoNewline, old_no: None, new_no: None, text: line.into() }),
            _ => {}
        }
    }
    if let Some(h) = cur.take() { d.hunks.push(h); }
    d
}

fn looks_binary(bytes: &[u8]) -> bool { bytes.iter().take(8000).any(|b| *b == 0) }

impl Repo {
    pub fn diff_file(&self, path: &str, src: DiffSource) -> Result<FileDiff> {
        crate::validate::validate_rel_path(path)?;
        let st = self.status()?;
        let ch = st.changes.iter().find(|c| c.path == path);
        if matches!(src, DiffSource::Unstaged | DiffSource::WorkingVsHead) {
            if let Some(c) = ch {
                if c.unstaged == crate::ChangeKind::Untracked { return self.synth_added(path); }
            }
        }
        let mut a: Vec<&str> = vec!["diff", "--no-ext-diff", "--no-textconv", "--no-color", "--unified=3"];
        match src {
            DiffSource::Unstaged => {}
            DiffSource::Staged => a.push("--cached"),
            DiffSource::WorkingVsHead => a.push("HEAD"),
        }
        a.extend(["--", path]);
        let o = self.read_ok(&a)?;
        Ok(parse_unified(path, &o.out()))
    }

    fn synth_added(&self, path: &str) -> Result<FileDiff> {
        let abs = self.abs(path)?;
        let bytes = std::fs::read(&abs)?;
        if looks_binary(&bytes) {
            return Ok(FileDiff { path: path.into(), binary: true, ..Default::default() });
        }
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<&str> = text.split('\n').collect();
        let has_trailing = text.ends_with('\n');
        let body: Vec<&str> = if has_trailing { lines[..lines.len() - 1].to_vec() } else { lines.clone() };
        let mut patch = format!("diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1,{} @@\n", body.len());
        for l in &body { patch.push('+'); patch.push_str(l); patch.push('\n'); }
        if !has_trailing && !body.is_empty() { patch.push_str("\\ No newline at end of file\n"); }
        Ok(parse_unified(path, &patch))
    }

    /// Stage (or unstage, `reverse`) selected lines of one hunk using `git apply --cached`.
    /// `line_idx` indexes into `hunk.lines`; empty means the whole hunk.
    pub fn apply_hunk(&self, path: &str, hunk_index: usize, line_idx: &[usize], unstage: bool) -> Result<()> {
        let src = if unstage { DiffSource::Staged } else { DiffSource::Unstaged };
        let fd = self.diff_file(path, src)?;
        if fd.binary { return Err(GitError::Invalid("binary files cannot be partially staged".into())); }
        let hunk = fd.hunks.get(hunk_index).ok_or_else(|| GitError::Invalid("hunk no longer exists; refresh the diff".into()))?;
        let select_all = line_idx.is_empty();
        // Build the patch for the selected lines. Staging: unselected '-' become context, unselected '+' are dropped.
        // Unstaging (reverse apply): unselected '+' become context, unselected '-' are dropped.
        let mut body = String::new();
        let (mut old_len, mut new_len) = (0u32, 0u32);
        for (i, l) in hunk.lines.iter().enumerate() {
            let sel = select_all || line_idx.contains(&i);
            match (l.kind, sel) {
                (LineKind::Context, _) => { body.push(' '); body.push_str(&l.text); body.push('\n'); old_len += 1; new_len += 1; }
                (LineKind::Add, true) => { body.push('+'); body.push_str(&l.text); body.push('\n'); new_len += 1; }
                (LineKind::Del, true) => { body.push('-'); body.push_str(&l.text); body.push('\n'); old_len += 1; }
                (LineKind::Add, false) if unstage => { body.push(' '); body.push_str(&l.text); body.push('\n'); old_len += 1; new_len += 1; }
                (LineKind::Del, false) if !unstage => { body.push(' '); body.push_str(&l.text); body.push('\n'); old_len += 1; new_len += 1; }
                (LineKind::Add, false) | (LineKind::Del, false) => {}
                (LineKind::NoNewline, _) => { body.push_str(&l.text); body.push('\n'); }
            }
        }
        let patch = format!("{}@@ -{},{} +{},{} @@\n{}", fd.preamble, hunk.old_start, old_len, hunk.new_start, new_len, body);
        let mut args = vec!["apply", "--cached", "--recount", "--whitespace=nowarn", "--unidiff-zero"];
        if unstage { args.push("--reverse"); }
        args.push("-");
        self.write_stdin(&args, patch.as_bytes()).map(|_| ())
    }

    /// Bytes of a file at a revision (`rev` = commit-ish), from the index (`rev == ":"`) or working tree (`rev == ""`).
    pub fn file_bytes(&self, rev: &str, path: &str) -> Result<Vec<u8>> {
        crate::validate::validate_rel_path(path)?;
        if rev.is_empty() {
            return Ok(std::fs::read(self.abs(path)?)?);
        }
        let spec = if rev == ":" { format!(":{path}") } else { crate::validate::validate_rev(rev)?; format!("{rev}:{path}") };
        Ok(self.read_ok(&["show", &spec])?.stdout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_hunk() {
        let t = "diff --git a/a b/a\nindex 1..2 100644\n--- a/a\n+++ b/a\n@@ -1,3 +1,3 @@ ctx\n one\n-two\n+TWO\n three\n";
        let d = parse_unified("a", t);
        assert_eq!((d.additions, d.deletions), (1, 1));
        assert_eq!(d.hunks[0].lines[1].old_no, Some(2));
        assert_eq!(d.hunks[0].lines[2].new_no, Some(2));
    }
    #[test]
    fn binary() {
        assert!(parse_unified("x", "diff --git a/x b/x\nBinary files a/x and b/x differ\n").binary);
    }
}
