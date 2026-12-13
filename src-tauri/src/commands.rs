use crate::{
    credentials::*, gcal::GcalClient, models::*, oauth, session::Session, win_desktop as desktop,
};
use std::sync::Arc;
use tauri::{State, WebviewWindow};
use tauri_plugin_opener::OpenerExt;

pub struct Backend {
    pub auth: Arc<Session>,
    pub google: GcalClient,
    pub updater: crate::updater::UpdateManager,
}
#[tauri::command]
pub fn get_auth_status(state: State<'_, Backend>) -> AuthState {
    state.auth.status()
}
fn read_client_secret_file(path: &std::path::Path) -> ApiResult<OAuthClientCredentials> {
    if !path
        .extension()
        .is_some_and(|v| v.eq_ignore_ascii_case("json"))
        || !path
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() < 256 * 1024)
    {
        return Err(ApiErrorPayload::new(
            AppErrorKind::InvalidCredentials,
            "데스크톱 앱의 JSON 파일을 선택해 주세요.",
        ));
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|_| ApiErrorPayload::api("인증 파일을 열 수 없습니다."))?;
    parse_installed_client_secret_json(&raw)
        .map_err(|e| ApiErrorPayload::new(AppErrorKind::InvalidCredentials, &e))
}
#[tauri::command]
pub fn import_client_secret_file(state: State<'_, Backend>, path: String) -> ApiResult<AuthState> {
    let c = read_client_secret_file(std::path::Path::new(&path))?;
    state.auth.replace_client(c)
}
#[tauri::command]
pub fn save_client_credentials(
    state: State<'_, Backend>,
    client_id: String,
    client_secret: String,
) -> ApiResult<AuthState> {
    state.auth.replace_client(OAuthClientCredentials {
        client_id,
        client_secret,
    })
}
#[tauri::command]
pub async fn start_oauth_login(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
) -> ApiResult<AuthState> {
    if state.auth.store.load_client_credentials()?.is_none() {
        return Err(ApiErrorPayload::api("먼저 인증 정보를 등록해 주세요."));
    }
    let n = state.auth.retire(AuthStatus::SignedOut, false)?;
    let mut attempts = state.auth.subscribe_attempt();
    let candidate = oauth::run_loopback_login(
        state.auth.store.as_ref(),
        oauth::TOKEN_URL,
        |url| {
            app.opener()
                .open_url(url, None::<&str>)
                .map_err(|_| "기본 브라우저를 열 수 없습니다.".to_string())
        },
        async move {
            let _ = attempts.wait_for(|&v| v != n).await;
        },
    )
    .await?;
    state.auth.activate(n, &candidate)
}
#[tauri::command]
pub fn sign_out(state: State<'_, Backend>, clear_client: bool) -> ApiResult<AuthState> {
    let status = if clear_client || state.auth.status().status == AuthStatus::NeedsCredentials {
        AuthStatus::NeedsCredentials
    } else {
        AuthStatus::SignedOut
    };
    state.auth.retire(status, clear_client)?;
    Ok(state.auth.status())
}
#[tauri::command]
pub fn get_cached_events(
    state: State<'_, Backend>,
    view: ViewRequest,
) -> ApiResult<Option<Vec<CalendarEvent>>> {
    state.auth.cached(&view)
}
#[tauri::command]
pub async fn list_events(
    state: State<'_, Backend>,
    view: ViewRequest,
    time_min: String,
    time_max: String,
) -> ApiResult<Vec<CalendarEvent>> {
    state.auth.register(&view)?;
    let g = state.auth.grant(&view.session_id)?;
    let events = state.google.list_events(&g, &time_min, &time_max).await?;
    state.auth.commit(&view, &events)?;
    Ok(events)
}
#[tauri::command]
pub async fn create_event(
    state: State<'_, Backend>,
    session_id: String,
    input: EventInput,
) -> ApiResult<CalendarEvent> {
    let g = state.auth.grant(&session_id)?;
    let event = state.google.create_event(&g, &input).await?;
    g.after_write()?;
    Ok(event)
}
#[tauri::command]
pub async fn update_event(
    state: State<'_, Backend>,
    session_id: String,
    event_id: String,
    patch: EventPatch,
) -> ApiResult<CalendarEvent> {
    let g = state.auth.grant(&session_id)?;
    let event = state.google.update_event(&g, &event_id, &patch).await?;
    g.after_write()?;
    Ok(event)
}
#[tauri::command]
pub async fn delete_event(
    state: State<'_, Backend>,
    session_id: String,
    event_id: String,
) -> ApiResult<()> {
    let g = state.auth.grant(&session_id)?;
    state.google.delete_event(&g, &event_id).await?;
    g.after_write()
}
#[tauri::command]
pub fn get_window_prefs(window: WebviewWindow) -> WindowPrefs {
    desktop::prefs(&window)
}
#[tauri::command]
pub fn set_window_locked(window: WebviewWindow, locked: bool) -> ApiResult<WindowPrefs> {
    desktop::set_lock(&window, locked)
}
#[tauri::command]
pub async fn check_update(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
) -> ApiResult<Option<UpdateInfo>> {
    state.updater.check(&app).await
}
#[tauri::command]
pub async fn install_update(
    window: WebviewWindow,
    state: State<'_, Backend>,
) -> ApiResult<()> {
    state.updater.install(&window).await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn client_secret_file_validates_extension_size_and_payload() {
        let dir = tempfile::tempdir().unwrap();
        let valid = r#"{"installed":{"client_id":"123-example.apps.googleusercontent.com","client_secret":"sec"}}"#;

        let wrong_ext = dir.path().join("client.txt");
        std::fs::write(&wrong_ext, valid).unwrap();
        assert_eq!(
            read_client_secret_file(&wrong_ext).err().unwrap().kind,
            AppErrorKind::InvalidCredentials
        );

        let missing = dir.path().join("missing.json");
        assert_eq!(
            read_client_secret_file(&missing).err().unwrap().kind,
            AppErrorKind::InvalidCredentials
        );

        let huge = dir.path().join("huge.json");
        std::fs::write(&huge, vec![b' '; 256 * 1024]).unwrap();
        assert_eq!(
            read_client_secret_file(&huge).err().unwrap().kind,
            AppErrorKind::InvalidCredentials
        );

        let upper = dir.path().join("CLIENT.JSON");
        std::fs::write(&upper, valid).unwrap();
        let creds = read_client_secret_file(&upper).unwrap();
        assert_eq!(creds.client_id, "123-example.apps.googleusercontent.com");
        assert_eq!(creds.client_secret, "sec");
    }
}
