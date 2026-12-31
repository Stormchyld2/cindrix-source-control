//! Standalone Tauri host. Thin: all behaviour lives in `cindrix-core`.
use cindrix_core::{Service, ServiceConfig};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

pub struct AppState { pub service: Arc<Service> }

/// Portable mode: when `cindrix-portable.flag` sits next to the executable, all data stays beside it.
/// Never falls back to another location: if no location can be determined this is an error.
pub fn data_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Cannot locate the application executable: {e}"))?;
    let dir = exe.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    if dir.join("cindrix-portable.flag").exists() { return Ok(dir.join("CindrixData")); }
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("XDG_DATA_HOME")).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share").into_os_string()))
        .map(PathBuf::from).ok_or_else(|| "Cannot determine the per-user data folder (APPDATA is not set).".to_string())?;
    Ok(base.join("CindrixSourceControl"))
}

/// Resolve and verify (create + writable) the data folder, or return an actionable message.
pub fn prepare_data_dir() -> Result<PathBuf, String> {
    let dir = data_dir()?;
    cindrix_store::ensure_data_dir(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub fn build_service(data_dir: PathBuf) -> Service {
    Service::new(ServiceConfig {
        data_dir,
        askpass_exe: std::env::current_exe().unwrap_or_default(),
        creds: cindrix_credentials::default_store(),
        github_base: None,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

#[tauri::command]
async fn sc_call(state: tauri::State<'_, AppState>, op: String, args: Value, op_id: Option<String>) -> Result<Value, Value> {
    let svc = state.service.clone();
    tauri::async_runtime::spawn_blocking(move || svc.call(&op, args, op_id.as_deref()))
        .await
        .map_err(|e| serde_json::json!({ "kind": "internal", "message": e.to_string() }))?
        .map_err(|e| serde_json::to_value(e).unwrap_or(Value::Null))
}

#[tauri::command]
fn sc_cancel(state: tauri::State<'_, AppState>, op_id: String) { state.service.cancel(&op_id); }

/// Open an https GitHub URL in the default browser. Other schemes and hosts are refused.
#[tauri::command]
fn sc_open_url(app: tauri::AppHandle, url: String) -> Result<(), String> {
    // GitHub pages, plus the official download pages of the tools the Environment page can help install (never arbitrary sites).
    const ALLOWED: &[&str] = &["https://github.com/", "https://docs.github.com/", "https://nodejs.org/", "https://git-scm.com/", "https://www.python.org/", "https://rust-lang.org/", "https://www.rust-lang.org/", "https://rustup.rs/", "https://visualstudio.microsoft.com/", "https://developer.microsoft.com/", "https://pnpm.io/", "https://www.npmjs.com/"];
    if !ALLOWED.iter().any(|p| url.starts_with(p)) { return Err("That address is not on the list of pages this app opens (GitHub and the official tool download pages).".into()); }
    tauri_plugin_opener::OpenerExt::opener(&app).open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Reveal a folder in Windows Explorer / the platform file manager.
#[tauri::command]
fn sc_reveal(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.is_absolute() || !p.exists() { return Err("That item does not exist.".into()); }
    // A file is shown selected inside its folder; a folder is opened.
    if p.is_file() { return tauri_plugin_opener::reveal_item_in_dir(&p).map_err(|e| e.to_string()); }
    tauri_plugin_opener::OpenerExt::opener(&app).open_path(path, None::<&str>).map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            use tauri::Manager;
            match prepare_data_dir() {
                Ok(dir) => {
                    app.manage(AppState { service: Arc::new(build_service(dir)) });
                    // The window is only created once the data folder is verified (config has `create: false`).
                    for w in app.config().app.windows.iter() { tauri::WebviewWindowBuilder::from_config(app.handle(), w)?.build()?; }
                    Ok(())
                }
                Err(msg) => {
                    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
                    eprintln!("{msg}");
                    app.dialog().message(msg).kind(MessageDialogKind::Error).title("Cindrix Source Control cannot start").blocking_show();
                    std::process::exit(2);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![sc_call, sc_cancel, sc_open_url, sc_reveal])
        .build(tauri::generate_context!())
        .expect("error while building Cindrix Source Control")
        .run(|app, event| {
            // Quitting the application ends any process it started (Terminal sessions, task runs); nothing is left running unseen.
            if let tauri::RunEvent::Exit = event { use tauri::Manager; if let Some(st) = app.try_state::<AppState>() { st.service.shutdown(); } }
        });
}
