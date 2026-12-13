pub mod cache;
pub mod commands;
pub mod credentials;
pub mod gcal;
pub mod models;
pub mod oauth;
pub mod session;
pub mod updater;
pub mod win_desktop;

use commands::*;
use std::sync::Arc;
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, WindowEvent,
};
use tauri_plugin_autostart::ManagerExt;
use win_desktop as desktop;

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let main = app
        .get_webview_window("main")
        .ok_or("기본 창이 없습니다.")?;
    let dir = app.path().app_data_dir()?;
    let saved = cache::load_window_prefs(&dir);
    let handle = app.handle().clone();
    #[cfg(windows)]
    let store: Arc<dyn credentials::SecretStore> = Arc::new(credentials::KeyringSecretStore(
        "gcal-desktop-widget".into(),
    ));
    #[cfg(not(windows))]
    let store: Arc<dyn credentials::SecretStore> = Arc::new(Unsupported);
    let auth = session::Session::new(store, dir.clone(), move |id, state| {
        if let Some(message) = state.message.as_ref() {
            let _ = handle.emit("widget://warning", message);
            return;
        }
        let _ = handle.emit(
            "widget://auth-changed",
            serde_json::json!({"retiredId":id,"auth":state}),
        );
    });
    if updater::is_configured_pubkey(updater::configured_pubkey(app.handle())) {
        app.handle()
            .plugin(tauri_plugin_updater::Builder::new().build())?;
    }
    let needs_login = auth.status().status != models::AuthStatus::SignedIn;
    app.manage(Backend {
        auth,
        google: gcal::GcalClient::new("https://www.googleapis.com/calendar/v3", oauth::TOKEN_URL),
        updater: updater::UpdateManager::new(),
    });
    let item = |id: &str, label: &str| MenuItem::with_id(app, id, label, true, None::<&str>);
    let restore = item("restore", "표시/복구")?;
    let lock = CheckMenuItem::with_id(app, "lock", "위치 잠금", true, saved.locked, None::<&str>)?;
    let refresh = item("refresh", "지금 새로고침")?;
    let update = item("update", "업데이트 확인")?;
    let autostart = CheckMenuItem::with_id(
        app,
        "autostart",
        "Windows 시작 시 자동 실행",
        true,
        app.autolaunch().is_enabled().unwrap_or(false),
        None::<&str>,
    )?;
    let login = item("login", "Google 로그인 / 계정")?;
    let setup = item("setup", "인증 설정")?;
    let exit = item("exit", "종료")?;
    let menu = Menu::with_items(app, &[&restore, &login, &lock, &refresh, &update, &autostart, &setup, &exit])?;
    app.manage(desktop::Desktop::new(saved, dir, lock));
    let icon = app
        .default_window_icon()
        .ok_or("앱 아이콘이 없습니다.")?
        .clone();
    TrayIconBuilder::new()
        .icon(icon)
        .tooltip("월간 캘린더")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, ev| {
            let Some(w) = app.get_webview_window("main") else {
                return;
            };
            match ev.id().as_ref() {
                "restore" => desktop::reveal(&w, false),
                "lock" => {
                    let _ = desktop::set_lock(&w, !desktop::prefs(&w).locked);
                }
                "refresh" => {
                    let _ = w.emit("widget://refresh", ());
                }
                "update" => {
                    desktop::reveal(&w, false);
                    let _ = w.emit("widget://check-update", ());
                }
                "autostart" => {
                    let launch = app.autolaunch();
                    let result = if launch.is_enabled().unwrap_or(false) {
                        launch.disable()
                    } else {
                        launch.enable()
                    };
                    let _ = autostart.set_checked(launch.is_enabled().unwrap_or(false));
                    if result.is_err() {
                        let _ = w.emit("widget://warning", "자동 실행 설정을 저장할 수 없습니다.");
                    }
                }
                "login" => {
                    let signed_out = app.state::<Backend>().auth.status().status != models::AuthStatus::SignedIn;
                    desktop::reveal(&w, signed_out);
                    let _ = w.emit("widget://login", ());
                }
                "setup" => {
                    desktop::reveal(&w, false);
                    let _ = w.emit("widget://open-setup", ());
                }
                "exit" => {
                    desktop::flush(&w);
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                if let Some(w) = tray.app_handle().get_webview_window("main") {
                    desktop::reveal(&w, false);
                }
            }
        })
        .build(app)?;
    let win = main.clone();
    main.on_window_event(move |event| match event {
        WindowEvent::Moved(_)
        | WindowEvent::Resized(_)
        | WindowEvent::ScaleFactorChanged { .. } => desktop::debounce(&win),
        WindowEvent::Focused(false) => desktop::return_to_desktop(&win),
        WindowEvent::CloseRequested { .. } => desktop::flush(&win),
        _ => {}
    });
    desktop::apply_desktop_widget_style(&main);
    if needs_login {
        desktop::reveal(&main, true);
    } else {
        desktop::restore_desktop_widget(&main);
    }
    Ok(())
}

#[cfg(not(windows))]
struct Unsupported;
#[cfg(not(windows))]
impl credentials::SecretStore for Unsupported {
    fn load_client_credentials(
        &self,
    ) -> Result<Option<credentials::OAuthClientCredentials>, String> {
        Err("Windows에서 실행해 주세요.".into())
    }
    fn save_client_credentials(
        &self,
        _: &credentials::OAuthClientCredentials,
    ) -> Result<(), String> {
        Err("Windows에서 실행해 주세요.".into())
    }
    fn clear_client_credentials(&self) -> Result<(), String> {
        Err("Windows에서 실행해 주세요.".into())
    }
    fn load_tokens(&self) -> Result<Option<credentials::OAuthTokens>, String> {
        Ok(None)
    }
    fn save_tokens(&self, _: &credentials::OAuthTokens) -> Result<(), String> {
        Err("Windows에서 실행해 주세요.".into())
    }
    fn clear_tokens(&self) -> Result<(), String> {
        Ok(())
    }
}
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                desktop::reveal(&w, false)
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            get_auth_status,
            import_client_secret_file,
            save_client_credentials,
            start_oauth_login,
            sign_out,
            list_events,
            get_cached_events,
            create_event,
            update_event,
            delete_event,
            get_window_prefs,
            set_window_locked,
            check_update,
            install_update
        ])
        .run(tauri::generate_context!())
        .expect("캘린더를 시작할 수 없습니다.");
}
