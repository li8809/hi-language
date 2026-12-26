//! Tauri 2 适配器入口：把 hi_host 的三个 command 注册进 IPC。
mod hi_host;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            hi_host::hi_run,
            hi_host::hi_compile,
            hi_host::hi_run_file,
            hi_host::hi_version
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
