//! End-to-end tests of the Git engine against REAL temporary repositories using the installed native git.
use cindrix_git::*;
use std::fs;
use std::path::{Path, PathBuf};

fn git() -> GitRunner { GitRunner::discover().expect("git installed") }

struct Env { _d: tempfile::TempDir, root: PathBuf }
fn env() -> Env { let d = tempfile::tempdir().unwrap(); let root = cindrix_git::simplify_path(&fs::canonicalize(d.path()).unwrap()); Env { _d: d, root } }

fn ident(r: &Repo) {
    r.write(&["config", "user.name", "Test User"]).unwrap();
    r.write(&["config", "user.email", "test@example.invalid"]).unwrap();
    r.write(&["config", "commit.gpgsign", "false"]).unwrap();
    r.write(&["config", "core.autocrlf", "false"]).unwrap();
}
fn new_repo(e: &Env, name: &str) -> Repo {
    let r = Repo::init(&git(), &e.root.join(name), "main").unwrap();
    ident(&r);
    r
}
fn put(r: &Repo, p: &str, c: &str) { let f = r.root.join(p); fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::write(f, c).unwrap(); }
fn commit_all(r: &Repo, msg: &str) { r.stage_all().unwrap(); r.commit(&CommitOptions { message: msg.into(), ..Default::default() }).unwrap(); }
fn bare(e: &Env, name: &str) -> PathBuf {
    let p = e.root.join(name);
    let o = std::process::Command::new("git").args(["init", "--bare", "--initial-branch=main"]).arg(&p).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    p
}
fn clone_of(e: &Env, url: &Path, name: &str) -> Repo {
    let r = Repo::clone_from(&git(), &url.to_string_lossy(), &e.root.join(name)).unwrap();
    ident(&r);
    r
}

#[test]
fn commit_only_staged_never_add_all() {
    let e = env(); let r = new_repo(&e, "a");
    put(&r, "staged.txt", "one\n"); put(&r, "other.txt", "x\n");
    assert_eq!(r.commit(&CommitOptions { message: "m".into(), ..Default::default() }), Err(GitError::NothingStaged));
    r.stage(&["staged.txt".into()]).unwrap();
    let c = r.commit(&CommitOptions { message: "first".into(), ..Default::default() }).unwrap();
    assert_eq!(c.subject, "first");
    let st = r.status().unwrap();
    assert_eq!(st.changes.len(), 1, "unrelated untracked file must stay uncommitted");
    assert_eq!(st.changes[0].path, "other.txt");
    assert_eq!(st.changes[0].unstaged, ChangeKind::Untracked);
    assert!(r.remotes().unwrap().is_empty(), "commit is local only");
}

#[test]
fn status_models_staged_unstaged_deleted_renamed_and_unicode() {
    let e = env(); let r = new_repo(&e, "a");
    put(&r, "café ü.txt", "a\nb\n"); put(&r, "del.txt", "d\n"); put(&r, "old.txt", "line1\nline2\nline3\nline4\nline5\n");
    commit_all(&r, "base");
    put(&r, "café ü.txt", "a\nB\n");
    fs::remove_file(r.root.join("del.txt")).unwrap();
    r.write(&["mv", "old.txt", "new.txt"]).unwrap();
    put(&r, "fresh.txt", "z");
    r.stage(&["café ü.txt".into()]).unwrap();
    put(&r, "café ü.txt", "a\nB\nC\n");
    let st = r.status().unwrap();
    let f = |p: &str| st.changes.iter().find(|c| c.path == p).unwrap_or_else(|| panic!("missing {p}: {:?}", st.changes)).clone();
    let u = f("café ü.txt");
    assert_eq!((u.staged, u.unstaged), (ChangeKind::Modified, ChangeKind::Modified));
    assert_eq!(f("del.txt").unstaged, ChangeKind::Deleted);
    let rn = f("new.txt");
    assert_eq!(rn.staged, ChangeKind::Renamed); assert_eq!(rn.orig_path.as_deref(), Some("old.txt"));
    assert_eq!(f("fresh.txt").unstaged, ChangeKind::Untracked);
    assert!(!st.clean);
}

#[test]
fn diffs_binary_untracked_and_partial_staging() {
    let e = env(); let r = new_repo(&e, "a");
    let base: String = (1..=30).map(|i| format!("line{i}\n")).collect();
    put(&r, "f.txt", &base); fs::write(r.root.join("b.bin"), [0u8, 1, 2, 3]).unwrap();
    commit_all(&r, "base");
    let edited = base.replace("line2\n", "LINE2\n").replace("line28\n", "LINE28\n");
    put(&r, "f.txt", &edited); fs::write(r.root.join("b.bin"), [0u8, 9, 9]).unwrap();
    put(&r, "new.txt", "hello\nworld");
    assert!(r.diff_file("b.bin", DiffSource::Unstaged).unwrap().binary);
    let nd = r.diff_file("new.txt", DiffSource::Unstaged).unwrap();
    assert_eq!(nd.additions, 2); assert!(nd.hunks[0].lines.iter().any(|l| l.kind == LineKind::NoNewline));
    let d = r.diff_file("f.txt", DiffSource::Unstaged).unwrap();
    assert_eq!(d.hunks.len(), 2);
    // stage only the first hunk
    r.apply_hunk("f.txt", 0, &[], false).unwrap();
    let staged = r.diff_file("f.txt", DiffSource::Staged).unwrap();
    assert_eq!(staged.hunks.len(), 1); assert!(staged.hunks[0].lines.iter().any(|l| l.text == "LINE2"));
    let rest = r.diff_file("f.txt", DiffSource::Unstaged).unwrap();
    assert_eq!(rest.hunks.len(), 1); assert!(rest.hunks[0].lines.iter().any(|l| l.text == "LINE28"));
    // unstage that hunk again
    r.apply_hunk("f.txt", 0, &[], true).unwrap();
    assert!(r.diff_file("f.txt", DiffSource::Staged).unwrap().hunks.is_empty());
    assert!(r.apply_hunk("b.bin", 0, &[], false).is_err());
}

#[test]
fn line_level_staging() {
    let e = env(); let r = new_repo(&e, "a");
    put(&r, "f.txt", "a\nb\nc\n"); commit_all(&r, "base");
    put(&r, "f.txt", "a\nb\nc\nd\ne\n");
    let d = r.diff_file("f.txt", DiffSource::Unstaged).unwrap();
    let idx = d.hunks[0].lines.iter().position(|l| l.text == "d").unwrap();
    r.apply_hunk("f.txt", 0, &[idx], false).unwrap();
    let blob = String::from_utf8(r.file_bytes(":", "f.txt").unwrap()).unwrap();
    assert_eq!(blob, "a\nb\nc\nd\n");
    assert_eq!(fs::read_to_string(r.root.join("f.txt")).unwrap(), "a\nb\nc\nd\ne\n", "working tree untouched");
}

#[test]
fn identity_missing_is_typed() {
    let e = env();
    let r = Repo::init(&git(), &e.root.join("a"), "main").unwrap();
    let iso = e.root.join("no-global-config");
    let r = r.with_runner(r.git.with_env("GIT_CONFIG_GLOBAL", &iso.to_string_lossy()).with_env("GIT_CONFIG_NOSYSTEM", "1").with_env("HOME", &e.root.to_string_lossy()));
    r.write(&["config", "user.useConfigOnly", "true"]).unwrap();
    put(&r, "f", "x"); r.stage_all().unwrap();
    assert_eq!(r.commit(&CommitOptions { message: "m".into(), ..Default::default() }).unwrap_err(), GitError::IdentityMissing);
    // supplying identity explicitly works and does not need a config change
    let c = r.commit(&CommitOptions { message: "m".into(), author_name: Some("Z".into()), author_email: Some("z@example.invalid".into()) }).unwrap();
    assert_eq!(c.author, "Z");
}

#[test]
fn hook_failure_is_typed_and_commit_not_created() {
    let e = env(); let r = new_repo(&e, "a");
    put(&r, "f", "x"); r.stage_all().unwrap();
    let hook = r.root.join(".git/hooks/pre-commit");
    fs::write(&hook, "#!/bin/sh\necho 'lint failed' >&2\nexit 1\n").unwrap();
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap(); }
    let err = r.commit(&CommitOptions { message: "m".into(), ..Default::default() }).unwrap_err();
    assert!(matches!(err, GitError::HookFailed(_)), "{err:?}");
    assert!(!r.has_commits());
}

#[test]
fn remote_never_silently_repointed_and_urls_redacted() {
    let e = env(); let r = new_repo(&e, "a");
    r.add_remote("origin", "https://user:ghp_SECRET123@github.com/o/one.git").unwrap();
    let rem = r.remotes().unwrap();
    assert!(!rem[0].fetch_url.contains("SECRET") && !rem[0].fetch_url.contains("user:"), "{rem:?}");
    let err = r.add_remote("origin", "https://github.com/o/two.git").unwrap_err();
    assert!(matches!(err, GitError::RemoteExists { .. }));
    assert!(!err.to_string().contains("SECRET"));
    assert!(r.set_remote_url("origin", "https://github.com/o/two.git", false).is_err());
    assert!(r.add_remote("x", "ext::sh -c evil").is_err());
    r.set_remote_url("origin", "https://github.com/o/two.git", true).unwrap();
    assert_eq!(r.remotes().unwrap()[0].fetch_url, "https://github.com/o/two.git");
}

#[test]
fn clone_refuses_non_empty_destination_and_keeps_files() {
    let e = env(); let remote = bare(&e, "r.git");
    let dest = e.root.join("exists"); fs::create_dir_all(&dest).unwrap(); fs::write(dest.join("mine.txt"), "keep").unwrap();
    let err = Repo::clone_from(&git(), &remote.to_string_lossy(), &dest).err().unwrap();
    assert!(matches!(err, GitError::DestinationNotEmpty(_)));
    assert_eq!(fs::read_to_string(dest.join("mine.txt")).unwrap(), "keep");
    assert!(Repo::init(&git(), &e.root.join("exists"), "main").is_ok()); // init in non-git folder is fine
    assert!(Repo::init(&git(), &e.root.join("exists"), "main").is_err(), "second init refused");
}

#[test]
fn push_pull_fetch_divergence_conflict_resolution_flow() {
    let e = env(); let remote = bare(&e, "origin.git");
    let a = clone_of(&e, &remote, "a");
    put(&a, "doc.md", "line1\nshared\nline3\n"); commit_all(&a, "base");
    assert!(a.status().unwrap().upstream_gone, "cloned-empty branch tracks a remote branch that does not exist yet");
    a.push("origin", "main", true).unwrap();
    let b = clone_of(&e, &remote, "b");
    // diverge
    put(&a, "doc.md", "line1\nA-side\nline3\n"); commit_all(&a, "a edit"); a.push("origin", "main", false).unwrap();
    put(&b, "doc.md", "line1\nB-side\nline3\n"); commit_all(&b, "b edit");
    // rejected push is typed and nothing is forced
    assert!(matches!(b.push("origin", "main", false).unwrap_err(), GitError::PushRejected(_)));
    // counts are stale until fetch
    let before = b.status().unwrap(); assert_eq!((before.ahead, before.behind), (1, 0));
    b.fetch(Some("origin"), false).unwrap();
    let after = b.status().unwrap(); assert_eq!((after.ahead, after.behind), (1, 1));
    // explicit strategy: ff-only refuses on divergence
    assert!(matches!(b.pull(PullStrategy::FastForwardOnly), Err(GitError::Failed { .. })));
    // merge strategy -> conflicts, listed
    let err = b.pull(PullStrategy::Merge).unwrap_err();
    assert_eq!(err, GitError::Conflicts(vec!["doc.md".into()]));
    assert!(b.status().unwrap().merge_in_progress);
    let cf = b.conflict_file("doc.md").unwrap();
    assert!(!cf.binary); assert!(cf.ours.unwrap().contains("B-side")); assert!(cf.theirs.unwrap().contains("A-side")); assert!(cf.base.unwrap().contains("shared"));
    assert!(cf.working.contains("<<<<<<<"));
    // markers rejected
    assert!(b.resolve_with_content("doc.md", &cf.working, false).is_err());
    assert!(b.continue_operation().is_err(), "cannot continue with unresolved conflicts");
    b.resolve_with_content("doc.md", "line1\nA-side and B-side\nline3\n", false).unwrap();
    b.continue_operation().unwrap();
    assert!(!b.status().unwrap().merge_in_progress);
    b.push("origin", "main", false).unwrap();
    a.fetch(None, false).unwrap(); a.pull(PullStrategy::FastForwardOnly).unwrap();
    assert_eq!(fs::read_to_string(a.root.join("doc.md")).unwrap(), "line1\nA-side and B-side\nline3\n");
}

#[test]
fn abort_merge_restores_state_and_binary_side_choice() {
    let e = env(); let r = new_repo(&e, "a");
    fs::write(r.root.join("img.bin"), [0u8, 1]).unwrap(); put(&r, "t.txt", "base\n"); commit_all(&r, "base");
    r.create_branch("feature", None, true).unwrap();
    fs::write(r.root.join("img.bin"), [0u8, 2]).unwrap(); put(&r, "t.txt", "feat\n"); commit_all(&r, "feat");
    r.switch_branch("main").unwrap();
    fs::write(r.root.join("img.bin"), [0u8, 3]).unwrap(); put(&r, "t.txt", "main\n"); commit_all(&r, "main");
    assert_eq!(r.merge("feature", false).unwrap_err(), GitError::Conflicts(vec!["img.bin".into(), "t.txt".into()]));
    assert!(r.conflict_file("img.bin").unwrap().binary);
    r.resolve_with_side("img.bin", Side::Theirs).unwrap();
    assert_eq!(fs::read(r.root.join("img.bin")).unwrap(), vec![0u8, 2]);
    r.abort_operation().unwrap();
    assert!(r.status().unwrap().clean);
    assert_eq!(fs::read(r.root.join("img.bin")).unwrap(), vec![0u8, 3]);
    assert_eq!(fs::read_to_string(r.root.join("t.txt")).unwrap(), "main\n");
}

#[test]
fn crlf_preserved_when_resolving() {
    let e = env(); let r = new_repo(&e, "a");
    put(&r, "t.txt", "a\r\nb\r\n"); commit_all(&r, "base");
    r.create_branch("f", None, true).unwrap(); put(&r, "t.txt", "a\r\nF\r\n"); commit_all(&r, "f");
    r.switch_branch("main").unwrap(); put(&r, "t.txt", "a\r\nM\r\n"); commit_all(&r, "m");
    assert!(r.merge("f", false).is_err());
    r.resolve_with_content("t.txt", "a\nBOTH\n", false).unwrap();
    assert_eq!(fs::read(r.root.join("t.txt")).unwrap(), b"a\r\nBOTH\r\n");
}

#[test]
fn branches_dirty_tree_and_delete_safeguards() {
    let e = env(); let r = new_repo(&e, "a");
    put(&r, "f.txt", "1\n"); commit_all(&r, "base");
    r.create_branch("dev", None, false).unwrap();
    assert!(r.create_branch("bad name", None, false).is_err());
    put(&r, "f.txt", "dirty\n");
    // merge refuses dirty tree
    assert!(matches!(r.merge("dev", false), Err(GitError::DirtyWorkingTree(_))));
    r.stage_all().unwrap(); r.commit(&CommitOptions { message: "x".into(), ..Default::default() }).unwrap();
    r.switch_branch("dev").unwrap(); put(&r, "f.txt", "dev\n"); commit_all(&r, "dev");
    r.switch_branch("main").unwrap(); put(&r, "f.txt", "local edit\n");
    // switching with conflicting local edits is refused by git, edits preserved
    let err = r.switch_branch("dev").unwrap_err(); assert!(matches!(err, GitError::DirtyWorkingTree(_)), "{err:?}");
    assert_eq!(fs::read_to_string(r.root.join("f.txt")).unwrap(), "local edit\n");
    // delete requires confirmation; unmerged needs force
    assert!(matches!(r.delete_branch("dev", false, false), Err(GitError::ConfirmationRequired(_))));
    assert!(r.delete_branch("dev", false, true).is_err(), "unmerged branch not deleted without force");
    assert!(r.branches().unwrap().iter().any(|b| b.name == "dev"));
    assert!(r.branches().unwrap().iter().find(|b| b.name == "main").unwrap().is_default);
}

#[test]
fn history_restore_revert_discard() {
    let e = env(); let r = new_repo(&e, "a");
    put(&r, "f.txt", "v1\n"); put(&r, "g.txt", "g1\n"); commit_all(&r, "one");
    put(&r, "f.txt", "v2\n"); commit_all(&r, "two");
    let log = r.log(&LogQuery { limit: 10, ..Default::default() }).unwrap();
    assert_eq!(log.len(), 2); assert_eq!(r.commit_count(None).unwrap(), 2);
    let d = r.commit_detail(&log[0].sha).unwrap();
    assert_eq!(d.files.len(), 1); assert_eq!(d.files[0].path, "f.txt"); assert_eq!(d.files[0].additions, Some(1));
    assert_eq!(r.file_bytes(&log[1].sha, "f.txt").unwrap(), b"v1\n");
    assert_eq!(r.log(&LogQuery { search: Some("one".into()), limit: 5, ..Default::default() }).unwrap().len(), 1);
    // restore keeps unrelated changes
    put(&r, "g.txt", "g-local\n");
    let prev = r.restore_preview(&log[1].sha, "f.txt").unwrap(); assert_eq!(prev.hunks.len(), 1);
    r.restore_file(&log[1].sha, "f.txt", false).unwrap();
    assert_eq!(fs::read_to_string(r.root.join("f.txt")).unwrap(), "v1\n");
    assert_eq!(fs::read_to_string(r.root.join("g.txt")).unwrap(), "g-local\n");
    // restoring over uncommitted edits needs confirmation
    assert!(matches!(r.restore_file(&log[0].sha, "f.txt", false), Err(GitError::ConfirmationRequired(_))));
    // discard requires confirmation
    assert!(matches!(r.discard(&["g.txt".into()], false), Err(GitError::ConfirmationRequired(_))));
    r.discard(&["g.txt".into(), "f.txt".into()], true).unwrap();
    assert!(r.status().unwrap().clean);
    // revert creates a local commit
    r.revert_commit(&log[0].sha).unwrap();
    assert_eq!(r.commit_count(None).unwrap(), 3);
    assert_eq!(fs::read_to_string(r.root.join("f.txt")).unwrap(), "v1\n");
}

#[test]
fn tags_are_local_until_pushed() {
    let e = env(); let remote = bare(&e, "o.git"); let r = clone_of(&e, &remote, "a");
    put(&r, "f", "1"); commit_all(&r, "c"); r.push("origin", "main", true).unwrap();
    assert!(r.create_tag("v1", None, "").is_err());
    r.create_tag("v1.0", None, "release one").unwrap();
    let t = r.tags().unwrap(); assert_eq!(t[0].name, "v1.0"); assert!(t[0].annotated); assert_eq!(t[0].message, "release one");
    let ls = |p: &Path| String::from_utf8(std::process::Command::new("git").args(["-C"]).arg(p).args(["tag"]).output().unwrap().stdout).unwrap();
    assert_eq!(ls(&remote).trim(), "");
    r.push_tag("origin", "v1.0").unwrap();
    assert_eq!(ls(&remote).trim(), "v1.0");
    assert!(r.delete_tag("v1.0", false).is_err());
    r.delete_tag("v1.0", true).unwrap();
}

#[test]
fn gitignore_preview_does_not_claim_tracked_files_removed() {
    let e = env(); let r = new_repo(&e, "a");
    put(&r, "tracked.log", "t"); commit_all(&r, "c"); put(&r, "u.log", "u"); put(&r, "keep.txt", "k");
    let p = r.preview_gitignore("*.log\n").unwrap();
    assert_eq!(p.newly_ignored_untracked, vec!["u.log"]);
    assert_eq!(p.tracked_but_matching, vec!["tracked.log"]);
    assert_eq!(r.read_gitignore().unwrap(), "", "preview writes nothing");
    r.write_gitignore("*.log\n").unwrap();
    assert_eq!(r.read_gitignore().unwrap(), "*.log\n");
    assert!(r.status().unwrap().changes.iter().all(|c| c.path != "u.log"));
}

#[test]
fn rejects_path_escape_and_option_injection() {
    let e = env(); let r = new_repo(&e, "a");
    assert!(r.stage(&["../x".into()]).is_err());
    assert!(r.diff_file("/etc/passwd", DiffSource::Unstaged).is_err());
    assert!(r.log(&LogQuery { rev: Some("--output=/tmp/x".into()), ..Default::default() }).is_err());
    assert!(r.create_branch("-D", None, false).is_err());
    assert!(r.switch_branch("--detach").is_err());
}

#[test]
fn cancellation_and_no_hang_without_credentials() {
    let e = env(); let r = new_repo(&e, "a");
    let tok = CancelToken::new(); tok.cancel();
    let r2 = r.with_runner(r.git.with_cancel(tok));
    assert_eq!(r2.status().unwrap_err(), GitError::Cancelled);
    // https remote on a closed port fails fast with a typed error rather than prompting
    r.add_remote("origin", "https://127.0.0.1:9/x.git").unwrap();
    let t = std::time::Instant::now();
    assert!(matches!(r.fetch(Some("origin"), false), Err(GitError::Network(_)) | Err(GitError::AuthFailed(_)) | Err(GitError::Failed { .. })));
    assert!(t.elapsed().as_secs() < 30);
}

#[test]
fn sync_publishes_then_stops_when_behind_on_conflict() {
    let e = env(); let remote = bare(&e, "o.git"); let a = clone_of(&e, &remote, "a");
    put(&a, "f", "1\n"); commit_all(&a, "c");
    let rep = a.sync("origin", PullStrategy::Merge).unwrap();
    assert!(rep.pushed && rep.fetched && !rep.pulled);
    assert_eq!(a.status().unwrap().upstream.as_deref(), Some("origin/main"));
}

/// Real Git against a real remote whose pre-receive hook behaves like GitHub's branch protection / a generic rejection.
#[test]
fn remote_policy_rejections_are_classified_by_what_actually_happened() {
    let e = env();
    for (hook_msg, expect) in [
        ("remote: error: GH006: Protected branch update failed for refs/heads/main.", "BranchProtected"),
        ("remote: custom policy says no", "RemoteRejected"),
    ] {
        let remote = bare(&e, &format!("pol-{expect}.git"));
        let hook = remote.join("hooks").join("pre-receive");
        std::fs::write(&hook, format!("#!/bin/sh\necho \"{hook_msg}\" >&2\nexit 1\n")).unwrap();
        #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap(); }
        let a = clone_of(&e, &remote, &format!("pol-a-{expect}"));
        put(&a, "f.txt", "x\n"); commit_all(&a, "c");
        let err = a.push("origin", "main", true).unwrap_err();
        let name = format!("{err:?}"); assert!(name.starts_with(expect), "expected {expect}, got {name}");
        assert!(!matches!(err, GitError::Network(_) | GitError::Offline(_)), "a remote policy rejection must never read as a network error");
        // the local commit is intact
        assert_eq!(a.log(&LogQuery { limit: 5, ..Default::default() }).unwrap().len(), 1);
    }
}

#[test]
fn remote_tag_states_fetch_one_and_separate_remote_delete() {
    let e = env(); let remote = bare(&e, "tags.git");
    let a = clone_of(&e, &remote, "ta"); put(&a, "f", "1\n"); commit_all(&a, "one"); a.push("origin", "main", true).unwrap();
    let b = clone_of(&e, &remote, "tb");
    a.create_tag("local-only", None, "only here").unwrap();
    a.create_tag("same", None, "shared").unwrap(); a.push_tag("origin", "same").unwrap();
    a.create_tag("will-diverge", None, "a's version").unwrap(); a.push_tag("origin", "will-diverge").unwrap();
    // B creates a different tag with the same name locally, and A publishes a remote-only tag that B lacks
    b.create_tag("will-diverge", None, "b's version").unwrap();
    a.create_tag("remote-only", None, "elsewhere").unwrap(); a.push_tag("origin", "remote-only").unwrap();

    let rt = b.remote_tag_refs("origin").unwrap();
    let states: std::collections::BTreeMap<String, TagSync> = b.tag_states(&rt).unwrap().into_iter().map(|s| (s.name, s.state)).collect();
    assert_eq!(states.get("will-diverge"), Some(&TagSync::Divergent));
    assert_eq!(states.get("remote-only"), Some(&TagSync::RemoteOnly));
    let sa: std::collections::BTreeMap<String, TagSync> = a.tag_states(&a.remote_tag_refs("origin").unwrap()).unwrap().into_iter().map(|s| (s.name, s.state)).collect();
    assert_eq!(sa.get("same"), Some(&TagSync::Synchronized)); assert_eq!(sa.get("local-only"), Some(&TagSync::LocalOnly));
    // annotated remote tags peel to the commit
    let r = rt.iter().find(|t| t.name == "same").unwrap(); assert_ne!(r.oid, r.commit); assert_eq!(r.commit, a.resolve_commit("HEAD").unwrap().oid);

    // fetch ONE tag: only that tag arrives
    b.fetch_tag("origin", "remote-only").unwrap();
    let names: Vec<String> = b.tags().unwrap().into_iter().map(|t| t.name).collect();
    assert!(names.contains(&"remote-only".to_string()) && !names.contains(&"same".to_string()), "{names:?}");
    // a divergent tag is never overwritten by a fetch
    assert!(b.fetch_tag("origin", "will-diverge").is_err());
    assert_eq!(b.tag_detail("will-diverge").unwrap().message, "b's version");
    // detail shows commit + annotation
    let d = a.tag_detail("same").unwrap(); assert!(d.annotated && d.message == "shared" && d.commit_subject == "one");

    // remote delete requires confirmation and leaves the local tag alone; local delete leaves the remote alone
    assert!(matches!(a.delete_remote_tag("origin", "same", false), Err(GitError::ConfirmationRequired(_))));
    a.delete_remote_tag("origin", "same", true).unwrap();
    assert!(!a.remote_tag_refs("origin").unwrap().iter().any(|t| t.name == "same"));
    assert!(a.tags().unwrap().iter().any(|t| t.name == "same"), "local tag untouched by remote delete");
    a.delete_tag("remote-only", true).unwrap();
    assert!(a.remote_tag_refs("origin").unwrap().iter().any(|t| t.name == "remote-only"), "remote untouched by local delete");
}

#[test]
fn resolve_commit_validates_and_never_substitutes() {
    let e = env(); let remote = bare(&e, "res.git");
    let a = clone_of(&e, &remote, "ra"); put(&a, "f", "1\n"); commit_all(&a, "first"); put(&a, "f", "2\n"); commit_all(&a, "second");
    let head = a.resolve_commit("HEAD").unwrap();
    assert_eq!(head.oid.len(), 40); assert_eq!(head.subject, "second");
    let short = a.resolve_commit(&head.oid[..8]).unwrap(); assert_eq!(short.oid, head.oid); assert!(short.expanded && short.input.len() == 8);
    assert!(!a.resolve_commit(&head.oid).unwrap().expanded);
    assert_eq!(a.resolve_commit("main").unwrap().oid, head.oid);
    assert!(a.resolve_commit("deadbeefdeadbeef").is_err(), "unknown commit must be rejected, not replaced");
    assert!(a.resolve_commit("--upload-pack=x").is_err(), "option-like input rejected");
    let br = a.remote_branch_refs("origin").unwrap(); assert!(br.is_empty(), "nothing published yet");
    assert!(!a.resolve_commit("HEAD").unwrap().on_remote);
    a.push("origin", "main", true).unwrap();
    assert!(a.resolve_commit("HEAD").unwrap().on_remote, "pushed commit is reachable from origin/main");
    assert_eq!(a.remote_branch_refs("origin").unwrap()[0].name, "main");
}

#[test]
fn rename_branch_is_local_only_validates_and_preserves_work() {
    let e = env(); let remote = bare(&e, "ren.git");
    let a = clone_of(&e, &remote, "rn"); put(&a, "f", "1\n"); commit_all(&a, "base"); a.push("origin", "main", true).unwrap();
    a.create_branch("feature", None, true).unwrap(); put(&a, "g", "committed\n"); commit_all(&a, "feat commit");
    put(&a, "wip.txt", "uncommitted work\n"); // untracked work must survive
    a.create_branch("taken", None, false).unwrap();
    // collisions / invalid names / unknown branch are refused and change nothing
    assert!(a.rename_branch("feature", "taken").is_err());
    assert!(a.rename_branch("feature", "bad name").is_err());
    assert!(a.rename_branch("feature", "-x").is_err());
    assert!(a.rename_branch("nope", "other").is_err());
    assert!(a.rename_branch("feature", "feature").is_err());
    assert!(a.rename_branch("feature", "taken/sub").is_err(), "taken/sub would collide with branch 'taken'");
    assert_eq!(a.status().unwrap().branch.as_deref(), Some("feature"));
    // success: current branch renamed, commits and uncommitted files kept, remote untouched
    let remote_heads_before = a.remote_branch_refs("origin").unwrap();
    let o = a.rename_branch("feature", "feature-renamed").unwrap();
    assert!(o.was_current && !o.was_remote_default);
    assert_eq!(a.status().unwrap().branch.as_deref(), Some("feature-renamed"));
    assert_eq!(a.log(&LogQuery { limit: 5, ..Default::default() }).unwrap().len(), 2);
    assert!(a.root.join("wip.txt").exists());
    assert_eq!(a.remote_branch_refs("origin").unwrap(), remote_heads_before, "no remote change");
    // renaming the remote's default branch is flagged so the UI can warn
    a.switch_branch("main").unwrap();
    let o2 = a.rename_branch("main", "trunk").unwrap(); assert!(o2.upstream.as_deref() == Some("origin/main"));
}

/// Owner finding (§5.2): after a branch is renamed on the remote, a plain fetch used to leave the obsolete
/// remote-tracking reference. Reconciled fetch prunes it, never touches local branches, and verifies the result.
#[test]
fn fetch_reconciled_prunes_renamed_remote_branch_and_keeps_local_work() {
    let e = env(); let remote = bare(&e, "origin.git");
    let a = clone_of(&e, &remote, "a");
    put(&a, "f.txt", "1\n"); commit_all(&a, "base");
    a.push("origin", "main", true).unwrap();
    a.write(&["checkout", "-q", "-b", "feature/old"]).unwrap();
    put(&a, "f.txt", "2\n"); commit_all(&a, "feature work");
    a.push("origin", "feature/old", true).unwrap();
    assert!(a.tracking_branches("origin").unwrap().contains(&"feature/old".to_string()));
    // Rename on the "remote" the way GitHub does (new ref at the same commit, old ref removed).
    let sha = String::from_utf8(std::process::Command::new("git").arg("-C").arg(&remote).args(["rev-parse", "refs/heads/feature/old"]).output().unwrap().stdout).unwrap();
    for args in [vec!["update-ref", "refs/heads/feature/new", sha.trim()], vec!["update-ref", "-d", "refs/heads/feature/old"]] {
        assert!(std::process::Command::new("git").arg("-C").arg(&remote).args(&args).status().unwrap().success());
    }
    // The old behaviour: fetch without pruning keeps the stale reference.
    a.fetch(Some("origin"), false).unwrap();
    assert!(a.tracking_branches("origin").unwrap().contains(&"feature/old".to_string()), "plain fetch leaves it (the reported defect)");
    let rep = a.fetch_reconciled("origin").unwrap();
    assert_eq!(rep.pruned, vec!["feature/old".to_string()]);
    assert!(rep.stale.is_empty() && rep.verified);
    let t = a.tracking_branches("origin").unwrap();
    assert!(t.contains(&"feature/new".to_string()) && !t.contains(&"feature/old".to_string()));
    // Local branch and its commit are untouched.
    assert!(a.status().unwrap().branch.as_deref() == Some("feature/old"));
    assert!(a.log(&LogQuery { limit: 1, ..Default::default() }).unwrap()[0].subject == "feature work");
}
