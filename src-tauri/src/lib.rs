pub mod session;
pub mod cache;
pub mod oauth;
pub mod gcal;
pub mod credentials;
pub mod models;
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .run(tauri::generate_context!()).expect("캘린더를 시작할 수 없습니다.");
}


