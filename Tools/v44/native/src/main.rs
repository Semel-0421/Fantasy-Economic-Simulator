#![windows_subsystem = "windows"]
mod atlas;
mod bank;
#[cfg(test)]
mod bridge_tests;
mod business;
#[cfg(test)]
mod campaigns;
mod civic;
mod community;
mod counter;
mod crops;
mod equities;
mod holdings;
mod immediate;
mod insights;
mod invest;
mod journey;
mod money;
mod orders;
mod region;
#[cfg(test)]
mod region_tests;
mod research;
mod services;
mod session;
mod settlements;
#[cfg(test)]
mod share_sale_tests;
mod slot;
mod story;
mod trade;

#[cfg(not(test))]
use session::{Request, Session};
#[cfg(not(test))]
use std::sync::{Arc, Mutex};
#[cfg(not(test))]
use tauri::Manager;

#[cfg(not(test))]
#[tauri::command]
async fn desktop(
    req: Request,
    state: tauri::State<'_, Arc<Mutex<Session>>>,
) -> Result<serde_json::Value, String> {
    let state = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || {
        let mut session = state.lock().map_err(|_| "세션이 중단되었습니다.")?;
        Ok(session.handle(req))
    })
    .await
    .map_err(|_| "요청을 처리할 수 없습니다.")?
}

#[cfg(not(test))]
#[tauri::command]
fn resize_window(window: tauri::WebviewWindow, width: u32) -> Result<(), String> {
    if !matches!(width, 0 | 1280 | 1600 | 1920) {
        return Err("화면 크기를 선택하세요.".into());
    }
    window
        .set_fullscreen(width == 0)
        .map_err(|e| e.to_string())?;
    if width != 0 {
        window.unmaximize().map_err(|e| e.to_string())?;
        window
            .set_size(tauri::LogicalSize::new(width, width * 9 / 16))
            .map_err(|e| e.to_string())?;
        window.center().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(not(test))]
#[tauri::command]
fn title_window(window: tauri::WebviewWindow, english: bool) -> Result<(), String> {
    let title = if english {
        "Why Save the World When You Can Buy It?"
    } else {
        "세상을 살 수 있는데 굳이 구해야 할까?"
    };
    window.set_title(title).map_err(|e| e.to_string())
}

#[cfg(not(test))]
fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            #[cfg(debug_assertions)]
            let dir = std::env::var_os("FES_V44_TEST_DIR")
                .map(std::path::PathBuf::from)
                .unwrap_or(dir);
            let dir = dir.join("plan4-v1");
            let Some(profile) = slot::lease(&dir)? else {
                app.handle().exit(0);
                return Ok(());
            };
            app.manage(profile);
            app.manage(Arc::new(Mutex::new(Session::new(
                dir.join("free-p4-v2.slot"),
            ))));
            // Windows draws a new window white until it has something to paint.
            if let Some(window) = app.get_webview_window("main") {
                window.show()?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            desktop,
            resize_window,
            title_window
        ])
        .run(tauri::generate_context!())
        .expect("V44 desktop startup failed");
}
