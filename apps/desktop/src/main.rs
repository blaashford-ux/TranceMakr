#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod sound_card;

use base64::Engine;
use std::sync::{Arc, Mutex};
use studio::session::HandSet;
use studio::{lock, Session, Shared};
use tauri::{Manager, State};

/// Run work away from the window so it stays responsive.
async fn with<T: Send + 'static>(
    shared: State<'_, Shared>,
    work: impl FnOnce(&mut Session) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let shared = shared.inner().clone();
    tauri::async_runtime::spawn_blocking(move || work(&mut lock(&shared)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn view(shared: State<'_, Shared>, selected: String) -> Result<serde_json::Value, String> {
    with(shared, move |s| Ok(s.view(&selected))).await
}

/// Buttons do exactly what Claude's tools do.
#[tauri::command]
async fn tool(
    shared: State<'_, Shared>,
    name: String,
    args: serde_json::Value,
) -> Result<String, String> {
    with(shared, move |s| {
        studio::server::dispatch(s, &name, args).map(|r| r.text)
    })
    .await
}

#[tauri::command]
async fn set_control(shared: State<'_, Shared>, change: HandSet) -> Result<u64, String> {
    with(shared, move |s| s.hand_set(change)).await
}

#[tauri::command]
async fn picture(shared: State<'_, Shared>, sound: String) -> Result<String, String> {
    with(shared, move |s| {
        let png = s.picture(&sound)?;
        Ok(format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(png)
        ))
    })
    .await
}

/// Add the bundled connector to Claude Desktop's settings.
#[tauri::command]
fn connect_claude(app: tauri::AppHandle) -> Result<String, String> {
    let bridge = app
        .path()
        .resource_dir()
        .map_err(|e| e.to_string())?
        .join("trancemakr-bridge.exe");
    if !bridge.is_file() {
        return Err("the Claude connector is missing; reinstall TranceMakr".into());
    }
    // Windows may hand back a "\\?\" path, which other programs can trip over.
    let bridge = bridge.to_string_lossy();
    let bridge = bridge.strip_prefix(r"\\?\").unwrap_or(&bridge);
    let folder = |name: &str| {
        std::env::var_os(name)
            .map(std::path::PathBuf::from)
            .ok_or_else(|| format!("Windows did not say where {name} is"))
    };
    let folders = studio::claude::folders(&folder("APPDATA")?, &folder("LOCALAPPDATA")?);
    studio::claude::connect(&folders, std::path::Path::new(bridge))
}

/// Show the folder that reference tracks go in.
#[tauri::command]
fn open_references() -> Result<String, String> {
    let dir = studio::projects_dir()
        .ok_or("cannot find your Documents folder")?
        .join("references");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer")
        .arg(&dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok("Put a WAV, FLAC or MP3 in the folder that opened.".into())
}

/// Tell the connector where this program is.
fn remember_location() {
    if let (Ok(exe), Some(file)) = (std::env::current_exe(), studio::app_path_file()) {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = std::fs::write(file, exe.to_string_lossy().as_bytes()) {
            eprintln!("Claude may not be able to open the app: {e}");
        }
    }
}

fn main() {
    let result = tauri::Builder::default()
        // A second launch just brings the first window forward.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let dir = studio::projects_dir().ok_or("cannot find your Documents folder")?;
            let session = Session::open(dir, sound_card::open())?;
            let shared: Shared = Arc::new(Mutex::new(session));
            app.manage(shared.clone());
            remember_location();
            let link = studio::link_file().ok_or("cannot find your home folder")?;
            tauri::async_runtime::spawn(async move {
                if let Err(e) = studio::link::serve(shared, &link).await {
                    eprintln!("connector link failed: {e}");
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            view,
            tool,
            set_control,
            picture,
            connect_claude,
            open_references
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("TranceMakr could not start: {e}");
        std::process::exit(1);
    }
}
