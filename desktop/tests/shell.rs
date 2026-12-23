#[test]
fn desktop_registers_real_ipc_and_embeds_ui() {
    let main = std::fs::read_to_string("src/main.rs").unwrap();
    assert!(main.contains("tauri::generate_handler![dispatch]"));
    let cfg = std::fs::read_to_string("tauri.conf.json").unwrap();
    assert!(cfg.contains("../web/dist"));
}
