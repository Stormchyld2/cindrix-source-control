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

/// Saved outer position/size of each native panel window, so a panel reopens where it was left (e.g. on a second monitor).
fn panel_state_path(app: &tauri::AppHandle) -> Option<PathBuf> { use tauri::Manager; app.try_state::<AppState>().map(|_| data_dir().ok()).flatten().map(|d| d.join("panel-windows.json")) }

fn load_panel_state(app: &tauri::AppHandle, panel: &str) -> Option<(i32, i32, u32, u32)> {
    let v: Value = serde_json::from_slice(&std::fs::read(panel_state_path(app)?).ok()?).ok()?;
    let e = v.get(panel)?; Some((e.get("x")?.as_i64()? as i32, e.get("y")?.as_i64()? as i32, e.get("w")?.as_u64()? as u32, e.get("h")?.as_u64()? as u32))
}

fn save_panel_state(app: &tauri::AppHandle, panel: &str, win: &tauri::WebviewWindow) {
    let (Some(path), Ok(pos), Ok(size)) = (panel_state_path(app), win.outer_position(), win.inner_size()) else { return };
    if pos.x < -30000 || pos.y < -30000 { return; } // minimised windows report sentinel positions: never persist them
    let mut v: Value = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| serde_json::json!({}));
    v[panel] = serde_json::json!({ "x": pos.x, "y": pos.y, "w": size.width, "h": size.height });
    if let Ok(b) = serde_json::to_vec_pretty(&v) { let tmp = path.with_extension("tmp"); if std::fs::write(&tmp, b).is_ok() { let _ = std::fs::rename(&tmp, &path); } }
}

/// True when the saved rectangle still intersects a connected monitor (a disconnected second monitor must not strand a window off screen).
fn on_a_monitor(app: &tauri::AppHandle, x: i32, y: i32, w: u32, h: u32) -> bool {
    let Ok(mons) = app.available_monitors() else { return false };
    mons.iter().any(|m| { let p = m.position(); let s = m.size(); let (mx, my, mw, mh) = (p.x, p.y, s.width as i32, s.height as i32);
        x + 80 < mx + mw && x + w as i32 - 80 > mx && y >= my - 10 && y + 40 < my + mh && (h > 0) })
}

/// Open (or focus) a tool panel in its own native window. The window shares the one running service, so terminals, tasks and output
/// are the same sessions the main window shows. Only the three known panels can be opened.
#[tauri::command]
async fn sc_open_panel(app: tauri::AppHandle, panel: String, repo: String) -> Result<(), String> {
    use tauri::Manager;
    if !["terminal", "output", "problems"].contains(&panel.as_str()) { return Err("Unknown panel.".into()); }
    let label = format!("panel-{panel}");
    if let Some(w) = app.get_webview_window(&label) { let _ = w.unminimize(); return w.set_focus().map_err(|e| e.to_string()); }
    // The panel and workspace are handed to the new window as an initialization script (a query string on a Tauri app path is not reliable).
    let safe_repo: String = repo.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    let init = format!("window.__SC_PANEL__ = {};", serde_json::json!({ "panel": panel, "repo": safe_repo }));
    let title = match panel.as_str() { "terminal" => "Terminal", "output" => "Output", _ => "Problems" };
    // Derive the new window from the main window's own configuration. On Windows every WebView2 window sharing a user-data folder must be
    // created with identical environment options; a builder made from scratch differs (observed on native Windows: HRESULT 0x8007139F).
    let mut cfg = app.config().app.windows.first().cloned().ok_or_else(|| "The main window configuration is missing.".to_string())?;
    cfg.label = label.clone(); cfg.url = tauri::WebviewUrl::App("index.html".into()); cfg.title = format!("{title} - Cindrix Source Control");
    cfg.width = 820.0; cfg.height = 460.0; cfg.min_width = Some(360.0); cfg.min_height = Some(200.0); cfg.decorations = true; cfg.resizable = true; cfg.maximized = false; cfg.center = true; cfg.create = true; cfg.x = None; cfg.y = None;
    let mut b = tauri::WebviewWindowBuilder::from_config(&app, &cfg).map_err(|e| e.to_string())?.initialization_script(&init);
    let mut placed = false;
    if let Some((x, y, w, h)) = load_panel_state(&app, &panel) { if on_a_monitor(&app, x, y, w, h) { b = b.inner_size(w as f64, h as f64).position(x as f64, y as f64); placed = true; } }
    if !placed { b = b.center(); }
    let win = b.build().map_err(|e| e.to_string())?;
    let (a2, p2, w2) = (app.clone(), panel.clone(), win.clone());
    win.on_window_event(move |ev| { if matches!(ev, tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) | tauri::WindowEvent::CloseRequested { .. }) { save_panel_state(&a2, &p2, &w2); } });
    Ok(())
}

#[tauri::command]
fn sc_panel_open(app: tauri::AppHandle, panel: String) -> bool { use tauri::Manager; app.get_webview_window(&format!("panel-{panel}")).is_some() }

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
        .invoke_handler(tauri::generate_handler![sc_call, sc_cancel, sc_open_url, sc_reveal, sc_open_panel, sc_panel_open])
        .build(tauri::generate_context!())
        .expect("error while building Cindrix Source Control")
        .run(|app, event| {
            // Quitting the application ends any process it started (Terminal sessions, task runs); nothing is left running unseen.
            if let tauri::RunEvent::Exit = event { use tauri::Manager; if let Some(st) = app.try_state::<AppState>() { st.service.shutdown(); } }
        });
}
