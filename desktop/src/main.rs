#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use fes_desktop::Worker;
use serde_json::Value;
use tauri::{Manager, State};

#[tauri::command]
async fn dispatch(request: Value, worker: State<'_, Worker>) -> Result<Value, String> {
    worker
        .send(request)
        .await
        .map_err(|_| "SESSION_CHANGED".to_owned())
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            #[cfg(all(feature = "ipc-test", debug_assertions))]
            let dir = std::env::var_os("M1_TEST_DIR")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| dir.join("ipc-test"));
            app.manage(Worker::new(dir.join("slots"))?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![dispatch])
        .run(tauri::generate_context!())
        .expect("failed to run Fantasy Economic Simulator");
}
