//! BUG-01 regression coverage (owner acceptance, build ffb2f55): un-flagged `git --version` probes launched on
//! every operation made console windows flash and steal keyboard focus on Windows.
use std::path::Path;

fn rs_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() { if p.file_name().map(|n| n == "tests" || n == "target").unwrap_or(false) { continue; } rs_files(&p, out); }
        else if p.extension().map(|x| x == "rs").unwrap_or(false) { out.push(p); }
    }
}

/// Every non-test source file that starts a process must hide the console window via `hide_console`.
#[test]
fn every_process_spawn_site_hides_the_console_window() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![];
    rs_files(&root.join("crates"), &mut files); rs_files(&root.join("src-tauri/src"), &mut files);
    let mut bad = vec![];
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        // ignore anything after a `#[cfg(test)]` module marker: test helpers may spawn freely
        let prod = text.split("#[cfg(test)]").next().unwrap();
        let spawns = prod.matches("Command::new(").count();
        let hidden = prod.matches("hide_console(&mut").count();
        if hidden < spawns { bad.push(format!("{} ({spawns} spawns, {hidden} hide_console calls)", f.display())); }
    }
    assert!(bad.is_empty(), "these files start processes without hiding the console window: {bad:?}");
}

/// Discovery is cached: repeated runner creation must not launch more probe processes.
#[test]
fn git_discovery_is_cached_and_does_not_probe_per_operation() {
    use std::sync::atomic::Ordering;
    let _ = cindrix_git::GitRunner::discover().unwrap();
    let before = cindrix_git::DISCOVER_PROBES.load(Ordering::SeqCst);
    for _ in 0..200 { cindrix_git::GitRunner::discover().unwrap(); }
    assert_eq!(cindrix_git::DISCOVER_PROBES.load(Ordering::SeqCst), before, "discover() must not re-probe once Git is found");
}
