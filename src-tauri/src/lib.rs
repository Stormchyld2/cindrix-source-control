//! Standalone Tauri host. Thin: all behaviour lives in `cindrix-core`.
use cindrix_core::{Service, ServiceConfig};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

pub struct AppState { pub service: Arc<Service> }

/// Portable mode: when `cindrix-portable.flag` sits next to the executable, all data stays beside it.
pub fn data_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    if dir.join("cindrix-portable.flag").exists() { return dir.join("CindrixData"); }
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("XDG_DATA_HOME")).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share").into_os_string()))
        .map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("CindrixSourceControl")
}

pub fn build_service() -> Service {
    // Create the data folder eagerly so portable mode is visible and writable from first launch.
    let _ = std::fs::create_dir_all(data_dir());
    Service::new(ServiceConfig {
        data_dir: data_dir(),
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
    if !(url.starts_with("https://github.com/") || url.starts_with("https://docs.github.com/")) { return Err("Only github.com links can be opened.".into()); }
    tauri_plugin_opener::OpenerExt::opener(&app).open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Reveal a folder in Windows Explorer / the platform file manager.
#[tauri::command]
fn sc_reveal(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.is_absolute() || !p.exists() { return Err("That folder does not exist.".into()); }
    tauri_plugin_opener::OpenerExt::opener(&app).open_path(path, None::<&str>).map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState { service: Arc::new(build_service()) })
        .invoke_handler(tauri::generate_handler![sc_call, sc_cancel, sc_open_url, sc_reveal])
        .run(tauri::generate_context!())
        .expect("error while running Cindrix Source Control");
}
