//! LIVE tests against the real GitHub REST API. Ignored by default; CI runs them with the job's own
//! short-lived token against this repository (`SC_LIVE_GITHUB_TOKEN`, `SC_LIVE_REPO=owner/name`).
//! They only read existing data, plus create-and-delete ONE clearly named draft prerelease
//! (`sc-verify-<timestamp>`); existing releases, tags and branches are never touched.
use cindrix_credentials::Secret;
use cindrix_github::*;

fn live() -> Option<(Client, String, String)> {
    let tok = std::env::var("SC_LIVE_GITHUB_TOKEN").ok()?;
    let repo = std::env::var("SC_LIVE_REPO").ok()?;
    let (o, r) = repo.split_once('/')?;
    Some((Client::new(Some(Secret::new(tok))), o.into(), r.into()))
}

#[test]
#[ignore = "live GitHub; run with SC_LIVE_GITHUB_TOKEN and SC_LIVE_REPO"]
fn live_repo_runs_jobs_logs_and_artifacts() {
    let (c, o, r) = live().expect("SC_LIVE_* env must be set");
    let repo = c.get_repo(&o, &r).expect("get_repo");
    assert_eq!(repo.full_name.to_lowercase(), format!("{o}/{r}").to_lowercase());
    assert!(!c.list_branches(&o, &r).unwrap().is_empty());
    // Pick a completed run that has artifacts (the repo's own earlier CI runs).
    let runs = c.list_runs(&o, &r, None, None, 30).expect("list_runs");
    assert!(!runs.is_empty(), "repository has no workflow runs");
    let mut checked_logs = false; let mut checked_art = false;
    for run in runs.iter().filter(|x| x.status.as_deref() == Some("completed")) {
        let jobs = c.list_jobs(&o, &r, run.id).expect("list_jobs");
        // Jobs that never started (e.g. blocked by an Actions budget) or whose logs expired have no log: that is a
        // normal state the app reports as "no log available", so skip them and read one that has a log.
        if !checked_logs { for j in &jobs {
            match c.job_log(&o, &r, j.id) {
                Ok(log) => { assert!(!log.is_empty()); checked_logs = true; break; }
                Err(GhError::NotFound(_)) => continue,
                Err(e) => panic!("job_log: {e:?}"),
            } } }
        if !checked_art {
            let arts = c.list_artifacts(&o, &r, run.id).expect("list_artifacts");
            if let Some(a) = arts.iter().find(|a| !a.expired && a.size_in_bytes < 20_000_000) {
                let d = tempfile::tempdir().unwrap();
                let p = c.download_artifact(&o, &r, a, d.path()).expect("download_artifact");
                assert!(std::fs::metadata(&p).unwrap().len() > 0);
                // never overwrites: a second download gets a different name
                let p2 = c.download_artifact(&o, &r, a, d.path()).unwrap(); assert_ne!(p, p2);
                checked_art = true;
            }
        }
        if checked_logs && checked_art { break; }
    }
    assert!(checked_logs, "no job log could be read");
    assert!(checked_art, "no downloadable artifact found");
}

#[test]
#[ignore = "live GitHub; run with SC_LIVE_GITHUB_TOKEN and SC_LIVE_REPO"]
fn live_draft_release_lifecycle_leaves_existing_releases_untouched() {
    let (c, o, r) = live().expect("SC_LIVE_* env must be set");
    let before: Vec<u64> = c.list_releases(&o, &r).unwrap().iter().map(|x| x.id).collect();
    let tag = format!("sc-verify-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs());
    let draft = ReleaseDraft { tag_name: tag.clone(), target_commitish: None, name: format!("SC verification {tag} (temporary)"), body: "Temporary verification release; deleted automatically.".into(), draft: true, prerelease: true, make_latest: None };
    let rel = c.create_release(&o, &r, &draft).expect("create_release");
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        assert!(rel.draft && rel.prerelease);
        let d = tempfile::tempdir().unwrap(); let f = d.path().join("evidence.txt"); std::fs::write(&f, "hello release asset").unwrap();
        let asset = c.upload_asset(&o, &r, rel.id, &f).expect("upload_asset");
        assert_eq!(asset.size, 19);
        // GitHub's release list is eventually consistent for brand-new drafts: poll briefly.
        let mut seen = false;
        for _ in 0..15 { if c.list_releases(&o, &r).unwrap().iter().any(|x| x.id == rel.id) { seen = true; break; } std::thread::sleep(std::time::Duration::from_secs(2)); }
        assert!(seen, "new draft release never appeared in the release list");
        let got = c.download_asset(&o, &r, &asset, d.path()).expect("download_asset");
        assert_eq!(std::fs::read_to_string(got).unwrap(), "hello release asset");
        let mut upd = draft.clone(); upd.body = "edited".into();
        assert_eq!(c.update_release(&o, &r, rel.id, &upd).unwrap().body.as_deref(), Some("edited"));
    }));
    // Always clean up the temporary draft, even if an assertion failed.
    c.request("DELETE", &format!("/repos/{o}/{r}/releases/{}", rel.id), None).expect("delete temporary release");
    if let Err(e) = result { std::panic::resume_unwind(e); }
    let after: Vec<u64> = c.list_releases(&o, &r).unwrap().iter().map(|x| x.id).collect();
    assert_eq!(before, after, "existing releases must be unchanged");
}

#[test]
#[ignore = "live GitHub; run with SC_LIVE_GITHUB_TOKEN and SC_LIVE_REPO"]
fn live_bad_token_maps_to_unauthorized_without_leaking_it() {
    let (_, o, r) = live().expect("SC_LIVE_* env must be set");
    let c = Client::new(Some(Secret::new("ghp_000000000000000000000000000000000000")));
    let e = c.get_repo(&o, &r).unwrap_err();
    assert!(matches!(e, GhError::Unauthorized), "{e:?}");
    assert!(!format!("{e:?} {e}").contains("ghp_0000"));
}
