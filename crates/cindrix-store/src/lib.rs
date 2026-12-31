//! JSON persistence for non-secret application state. No SQL, no SQLite, no secrets.
//!
//! Files are written atomically (temp file in the same directory, then rename) and a corrupt file is
//! never overwritten silently: it is moved aside as `*.corrupt-<n>` and defaults are used with a warning.

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("I/O error: {0}")]
    Io(String),
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    DataDir(String),
    #[error("a repository mapping for that folder already exists")]
    DuplicateMapping,
    #[error("unknown mapping")]
    UnknownMapping,
}
impl From<std::io::Error> for StoreError { fn from(e: std::io::Error) -> Self { StoreError::Io(e.to_string()) } }
pub type Result<T> = std::result::Result<T, StoreError>;

/// Make sure the application data folder exists and is writable. Never falls back to another location and
/// never removes or rewrites existing data: the only thing it creates is a uniquely named probe file that it
/// deletes again. Errors say what failed, where, and what the user can do.
pub fn ensure_data_dir(dir: &Path) -> Result<()> {
    let show = dir.display();
    let fix = "Check that the folder is not read-only, that you have permission to write to it, and that the drive is available. For a portable copy, move the application to a writable folder (for example one on your Desktop) or remove the 'cindrix-portable.flag' file to use the per-user data folder instead. Existing data was not changed.";
    if dir.exists() && !dir.is_dir() {
        return Err(StoreError::DataDir(format!("The data location '{show}' exists but is not a folder. {fix}")));
    }
    std::fs::create_dir_all(dir).map_err(|e| StoreError::DataDir(format!("Cindrix Source Control could not create its data folder '{show}': {e}. {fix}")))?;
    if !dir.is_dir() {
        return Err(StoreError::DataDir(format!("The data folder '{show}' could not be created. {fix}")));
    }
    let probe = dir.join(format!(".write-check-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let res = (|| -> std::io::Result<()> {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&probe)?;
        f.write_all(b"ok")?; f.sync_all()?; drop(f);
        std::fs::remove_file(&probe)
    })();
    if let Err(e) = res {
        let _ = std::fs::remove_file(&probe);
        return Err(StoreError::DataDir(format!("The data folder '{show}' is not writable: {e}. {fix}")));
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct EditorPrefs {
    pub font_family: String,
    pub font_size: u32,
    pub tab_size: u32,
    pub insert_spaces: bool,
    /// `off` | `on` | `bounded`
    pub word_wrap: String,
    pub minimap: bool,
    /// `on` | `off` | `relative`
    pub line_numbers: String,
    /// `none` | `selection` | `boundary` | `all`
    pub render_whitespace: String,
    /// `cindrix-dark` | `cindrix-light` | `high-contrast` | `classic-dark`
    pub theme: String,
    pub format_on_save: bool,
    pub format_on_paste: bool,
    pub bracket_colors: bool,
    pub ligatures: bool,
    pub smooth_scrolling: bool,
    /// Command id -> chord such as `Ctrl+Shift+S`. Only commands the editor defines are kept; anything else is dropped on save.
    pub keybindings: std::collections::BTreeMap<String, String>,
    /// Ids of installed declarative extensions the user switched off.
    pub disabled_extensions: Vec<String>,
}
impl Default for EditorPrefs {
    fn default() -> Self {
        EditorPrefs { font_family: "'Cascadia Code', Consolas, 'Courier New', monospace".into(), font_size: 14, tab_size: 2, insert_spaces: true, word_wrap: "off".into(), minimap: true,
            line_numbers: "on".into(), render_whitespace: "selection".into(), theme: "cindrix-dark".into(), format_on_save: false, format_on_paste: false, bracket_colors: true,
            ligatures: false, smooth_scrolling: false, keybindings: Default::default(), disabled_extensions: vec![] }
    }
}
pub const EDITOR_COMMANDS: &[&str] = &["save", "saveAll", "find", "replace", "goToLine", "formatDocument", "commandPalette", "toggleWordWrap", "commentLine"];
impl EditorPrefs {
    /// Clamp every value to what the editor supports, so a hand-edited settings file can never produce an unusable editor.
    pub fn sanitized(mut self) -> Self {
        let d = EditorPrefs::default();
        self.font_size = self.font_size.clamp(8, 40); self.tab_size = self.tab_size.clamp(1, 16);
        let pick = |v: &str, ok: &[&str], dflt: &str| if ok.contains(&v) { v.to_string() } else { dflt.to_string() };
        self.word_wrap = pick(&self.word_wrap, &["off", "on", "bounded"], "off"); self.line_numbers = pick(&self.line_numbers, &["on", "off", "relative"], "on");
        self.render_whitespace = pick(&self.render_whitespace, &["none", "selection", "boundary", "all"], "selection");
        let ext_theme = self.theme.starts_with("ext:") && self.theme.len() <= 140 && self.theme.chars().all(|c| c.is_ascii_alphanumeric() || " :-_.".contains(c));
        if !ext_theme { self.theme = pick(&self.theme, &["cindrix-dark", "cindrix-light", "high-contrast", "classic-dark"], "cindrix-dark"); }
        self.font_family = self.font_family.chars().filter(|c| !c.is_control() && !";{}<>".contains(*c)).take(200).collect::<String>().trim().to_string();
        if self.font_family.is_empty() { self.font_family = d.font_family; }
        self.disabled_extensions.retain(|x| x.len() <= 64 && x.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))); self.disabled_extensions.truncate(200);
        self.keybindings.retain(|k, v| EDITOR_COMMANDS.contains(&k.as_str()) && v.len() <= 40 && v.chars().all(|c| c.is_ascii_alphanumeric() || "+-=[];',./\\ ".contains(c)));
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Preferences {
    pub theme: String,
    pub interface_scale: u32,
    pub diff_view: String,
    pub default_branch_name: String,
    pub workspace_location: String,
    pub default_repo_view: String,
    pub restore_last_workspace: bool,
    pub check_updates: bool,
    pub confirm_destructive: bool,
    pub file_icons: bool,
    pub show_ahead_behind: bool,
    pub auto_refresh: bool,
    pub git_path: Option<String>,
    pub pull_strategy: String,
    pub git_user_name: String,
    pub git_user_email: String,
    /// `app-token`: Git transport uses the stored GitHub token via an askpass helper; `git-helper`: native credential helper / SSH only.
    pub git_transport: String,
    pub github_client_id: String,
    pub last_screen: String,
    /// Main navigation tray: `true` = collapsed icon-only (the first-launch default), `false` = expanded with labels.
    pub nav_collapsed: bool,
    /// Optional modules the user switched off in Settings (ids: files, environment, code_testing, panels). Data is never deleted by turning one off.
    pub disabled_modules: Vec<String>,
    /// Code editor configuration (font, indentation, theme, behaviour, keyboard shortcuts).
    pub editor: EditorPrefs,
}
impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            theme: "dark-cindrix".into(), interface_scale: 100, diff_view: "side-by-side".into(), default_branch_name: "main".into(),
            workspace_location: String::new(), default_repo_view: "list".into(), restore_last_workspace: true, check_updates: false,
            confirm_destructive: true, file_icons: true, show_ahead_behind: true, auto_refresh: true, git_path: None,
            pull_strategy: "merge".into(), git_user_name: String::new(), git_user_email: String::new(), git_transport: "app-token".into(), github_client_id: String::new(), last_screen: "repositories".into(), nav_collapsed: true, disabled_modules: vec![], editor: EditorPrefs::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RepoMapping {
    pub id: String,
    pub display_name: String,
    pub local_path: String,
    /// `owner/name` when linked to a GitHub repository.
    pub remote_full_name: Option<String>,
    pub remote_url: Option<String>,
    pub auto_open: bool,
    pub added_at: String,
    pub last_opened: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemoteRepoMeta {
    pub id: u64,
    pub full_name: String,
    pub owner: String,
    pub name: String,
    pub private: bool,
    pub is_template: bool,
    pub default_branch: String,
    pub html_url: String,
    pub clone_url: String,
    pub description: Option<String>,
    pub pushed_at: Option<String>,
    pub permission_push: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct RepoCache {
    /// Unix seconds of the last successful live fetch. Cached data must be shown as stale.
    pub fetched_at: Option<u64>,
    pub repos: Vec<RemoteRepoMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct GithubAccount { pub login: String, pub name: Option<String>, pub avatar_url: Option<String>, pub scopes: Vec<String>, pub connected_at: String }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub version: u32,
    pub preferences: Preferences,
    pub mappings: Vec<RepoMapping>,
    pub active_mapping: Option<String>,
    pub github: Option<GithubAccount>,
    pub repo_cache: RepoCache,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { version: SCHEMA_VERSION, preferences: Preferences::default(), mappings: vec![], active_mapping: None, github: None, repo_cache: RepoCache::default() }
    }
}

pub struct Loaded<T> { pub value: T, pub warning: Option<String> }

/// Atomic JSON write: serialize, write to a sibling temp file, flush, rename over the target.
pub fn write_json<T: Serialize>(path: &Path, v: &T) -> Result<()> {
    let dir = path.parent().ok_or_else(|| StoreError::Invalid("no parent directory".into()))?;
    std::fs::create_dir_all(dir)?;
    let tmp = path.with_extension("json.tmp");
    let data = serde_json::to_vec_pretty(v).map_err(|e| StoreError::Invalid(e.to_string()))?;
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&data)?;
        f.sync_all()?;
    }
    // Windows `rename` replaces an existing file when the target is not open without sharing.
    std::fs::rename(&tmp, path).map_err(|e| { let _ = std::fs::remove_file(&tmp); StoreError::from(e) })
}

pub fn read_json<T: DeserializeOwned + Default>(path: &Path) -> Result<Loaded<T>> {
    if !path.exists() { return Ok(Loaded { value: T::default(), warning: None }); }
    let bytes = std::fs::read(path)?;
    match serde_json::from_slice::<T>(&bytes) {
        Ok(v) => Ok(Loaded { value: v, warning: None }),
        Err(e) => {
            let mut n = 1;
            let aside = loop {
                let c = path.with_extension(format!("json.corrupt-{n}"));
                if !c.exists() { break c; }
                n += 1;
            };
            std::fs::rename(path, &aside)?;
            Ok(Loaded { value: T::default(), warning: Some(format!("Settings file was unreadable ({e}); it was kept as {} and defaults are in use.", aside.display())) })
        }
    }
}

/// Settings file manager rooted at an application data directory.
pub struct SettingsStore { path: PathBuf }
impl SettingsStore {
    pub fn new(dir: &Path) -> Self { SettingsStore { path: dir.join("settings.json") } }
    pub fn path(&self) -> &Path { &self.path }
    pub fn load(&self) -> Result<Loaded<Settings>> {
        let mut l = read_json::<Settings>(&self.path)?;
        if l.value.version > SCHEMA_VERSION {
            return Err(StoreError::Invalid(format!("settings were written by a newer version (schema {})", l.value.version)));
        }
        l.value.version = SCHEMA_VERSION;
        Ok(l)
    }
    pub fn save(&self, s: &Settings) -> Result<()> { write_json(&self.path, s) }
    pub fn update<R>(&self, f: impl FnOnce(&mut Settings) -> Result<R>) -> Result<R> {
        let mut s = self.load()?.value;
        let r = f(&mut s)?;
        self.save(&s)?;
        Ok(r)
    }
}

fn norm(p: &str) -> String { p.replace('/', "\\").trim_end_matches('\\').to_ascii_lowercase() }

impl Settings {
    /// Add a mapping. A folder that is already mapped is never repointed: callers get `DuplicateMapping`.
    pub fn add_mapping(&mut self, m: RepoMapping) -> Result<()> {
        if self.mappings.iter().any(|x| norm(&x.local_path) == norm(&m.local_path)) { return Err(StoreError::DuplicateMapping); }
        self.mappings.push(m);
        Ok(())
    }
    /// Forget a mapping. Local files are never touched.
    pub fn remove_mapping(&mut self, id: &str) -> Result<()> {
        let n = self.mappings.len();
        self.mappings.retain(|m| m.id != id);
        if self.mappings.len() == n { return Err(StoreError::UnknownMapping); }
        if self.active_mapping.as_deref() == Some(id) { self.active_mapping = None; }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(id: &str, p: &str) -> RepoMapping { RepoMapping { id: id.into(), display_name: id.into(), local_path: p.into(), remote_full_name: None, remote_url: None, auto_open: false, added_at: "t".into(), last_opened: None } }
    #[test]
    fn editor_prefs_are_clamped_and_unknown_shortcuts_dropped() {
        let mut e = EditorPrefs { font_size: 400, tab_size: 0, word_wrap: "sideways".into(), theme: "neon".into(), font_family: "Fira; } body {".into(), ..Default::default() };
        e.keybindings.insert("save".into(), "Ctrl+Alt+S".into()); e.keybindings.insert("rm -rf".into(), "Ctrl+X".into()); e.keybindings.insert("find".into(), "Ctrl+<script>".into());
        let c = e.sanitized();
        assert_eq!((c.font_size, c.tab_size, c.word_wrap.as_str(), c.theme.as_str()), (40, 1, "off", "cindrix-dark"));
        assert!(!c.font_family.contains(';') && !c.font_family.contains('}')); assert_eq!(c.keybindings.len(), 1); assert!(c.keybindings.contains_key("save"));
        let old: Preferences = serde_json::from_str(r#"{"theme":"x"}"#).unwrap(); assert_eq!(old.editor, EditorPrefs::default(), "settings files from older versions load with editor defaults");
    }
    #[test]
    fn data_dir_created_then_reused_without_touching_existing_data() {
        let d = tempfile::tempdir().unwrap(); let dir = d.path().join("CindrixData").join("nested");
        ensure_data_dir(&dir).unwrap(); assert!(dir.is_dir());
        std::fs::write(dir.join("settings.json"), "{\"keep\":true}").unwrap();
        std::fs::write(dir.join("other.txt"), "x").unwrap();
        ensure_data_dir(&dir).unwrap(); // existing directory
        assert_eq!(std::fs::read_to_string(dir.join("settings.json")).unwrap(), "{\"keep\":true}");
        let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names.len(), 2, "no probe file may be left behind: {names:?}");
    }
    #[test]
    fn data_dir_invalid_paths_are_errors_not_redirects() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("afile"); std::fs::write(&file, "x").unwrap();
        // the target itself is a file
        let e = ensure_data_dir(&file).unwrap_err().to_string(); assert!(e.contains("not a folder"), "{e}");
        // a parent component is a file
        let e = ensure_data_dir(&file.join("CindrixData")).unwrap_err().to_string(); assert!(e.contains("could not create"), "{e}");
        assert!(e.contains("Existing data was not changed"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "x");
        // illegal characters / empty path
        #[cfg(windows)] assert!(ensure_data_dir(&d.path().join("bad<>name|?")).is_err());
        assert!(ensure_data_dir(Path::new("")).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn data_dir_not_writable_is_reported() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap(); let dir = d.path().join("ro"); std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("settings.json"), "keep").unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        // root ignores permission bits; only assert when the OS actually denies writes
        let denied = std::fs::write(dir.join(".t"), "x").is_err();
        let r = ensure_data_dir(&dir);
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        if denied { let e = r.unwrap_err().to_string(); assert!(e.contains("not writable"), "{e}"); assert_eq!(std::fs::read_to_string(dir.join("settings.json")).unwrap(), "keep"); }
        else { eprintln!("running as a user that bypasses permissions; skipped assertion"); }
    }
    #[cfg(windows)]
    #[test]
    fn data_dir_not_writable_is_reported_windows_acl() {
        let d = tempfile::tempdir().unwrap(); let dir = d.path().join("ro"); std::fs::create_dir(&dir).unwrap();
        let p = dir.to_string_lossy().to_string();
        let ok = std::process::Command::new("icacls").args([&p, "/deny", "*S-1-1-0:(OI)(CI)(WD,AD)"]).status().unwrap().success();
        assert!(ok, "could not apply deny ACL for the test");
        let r = ensure_data_dir(&dir);
        let _ = std::process::Command::new("icacls").args([&p, "/remove:d", "*S-1-1-0"]).status();
        let e = r.expect_err("deny ACL must make the folder unwritable").to_string(); assert!(e.contains("not writable"), "{e}");
    }
    #[test]
    fn roundtrip_and_restart() {
        let d = tempfile::tempdir().unwrap();
        let s = SettingsStore::new(d.path());
        s.update(|x| { x.preferences.theme = "x".into(); x.add_mapping(m("a", "D:\\One")) }).unwrap();
        let again = SettingsStore::new(d.path()).load().unwrap().value;
        assert_eq!(again.preferences.theme, "x"); assert_eq!(again.mappings.len(), 1);
        assert!(!std::fs::read_to_string(s.path()).unwrap().to_lowercase().contains("ghp_"));
    }
    #[test]
    fn duplicate_folder_not_repointed_and_forget_keeps_files() {
        let mut s = Settings::default();
        s.add_mapping(m("a", "D:\\One")).unwrap();
        assert!(matches!(s.add_mapping(m("b", "d:/one/")), Err(StoreError::DuplicateMapping)));
        s.remove_mapping("a").unwrap();
        assert!(s.mappings.is_empty());
    }
    #[test]
    fn corrupt_file_kept_aside() {
        let d = tempfile::tempdir().unwrap();
        let s = SettingsStore::new(d.path());
        std::fs::write(s.path(), b"{not json").unwrap();
        let l = s.load().unwrap();
        assert!(l.warning.is_some());
        assert_eq!(l.value, Settings::default());
        assert!(d.path().join("settings.json.corrupt-1").exists());
        assert_eq!(std::fs::read(d.path().join("settings.json.corrupt-1")).unwrap(), b"{not json");
    }
    #[test]
    fn newer_schema_refused() {
        let d = tempfile::tempdir().unwrap();
        let s = SettingsStore::new(d.path());
        std::fs::write(s.path(), br#"{"version":99}"#).unwrap();
        assert!(s.load().is_err());
    }
    #[test]
    fn no_leftover_temp_file() {
        let d = tempfile::tempdir().unwrap();
        SettingsStore::new(d.path()).save(&Settings::default()).unwrap();
        assert!(!d.path().join("settings.json.tmp").exists());
    }
}
