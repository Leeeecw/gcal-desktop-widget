#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthStatus {
    NeedsCredentials,
    SignedOut,
    SignedIn,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppErrorKind {
    AuthExpired,
    Offline,
    RateLimited,
    InvalidCredentials,
    ApiError,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEvent {
    pub id: String,
    pub title: String,
    pub all_day: bool,
    pub start_date: String,
    pub end_date: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_time: Option<String>,
    pub memo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_id: Option<String>,
    pub is_recurring_instance: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub html_link: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventInput {
    pub title: String,
    pub all_day: bool,
    pub start_date: String,
    pub end_date: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_time: Option<String>,
    pub memo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventEndpoint {
    pub date: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EventPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<EventEndpoint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<EventEndpoint>,
    // Absent leaves the color untouched; a JSON null restores the calendar default.
    #[serde(default, deserialize_with = "color_change", skip_serializing_if = "Option::is_none")]
    pub color_id: Option<Option<String>>,
}

fn color_change<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Option<String>>, D::Error> {
    <Option<String> as serde::Deserialize>::deserialize(deserializer).map(Some)
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthState {
    pub status: AuthStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_request_id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewRequest {
    pub session_id: String,
    pub month_key: String,
    pub request_id: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowPrefs {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiErrorPayload {
    pub kind: AppErrorKind,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub downloaded: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent: Option<u8>,
}

pub type ApiResult<T> = Result<T, ApiErrorPayload>;
impl ApiErrorPayload {
    pub fn new(kind: AppErrorKind, message: &str) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
    pub fn api(msg: &str) -> Self {
        Self::new(AppErrorKind::ApiError, msg)
    }
    pub fn stale() -> Self {
        Self::api("이미 지난 요청입니다.")
    }
    pub fn offline() -> Self {
        Self::new(AppErrorKind::Offline, "연결을 확인해 주세요.")
    }
    pub fn expired() -> Self {
        Self::new(AppErrorKind::AuthExpired, "다시 로그인해 주세요.")
    }
}
impl From<String> for ApiErrorPayload {
    fn from(msg: String) -> Self {
        Self::api(&msg)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json, Value};
    #[test]
    fn shared_contract() {
        use AppErrorKind::*;
        use AuthStatus::*;
        let f: Value = serde_json::from_str(include_str!("../../tests/fixtures/ipc.json")).unwrap();
        assert_eq!(
            json!([NeedsCredentials, SignedOut, SignedIn, Expired]),
            f["statuses"]
        );
        assert_eq!(
            json!([
                AuthExpired,
                Offline,
                RateLimited,
                InvalidCredentials,
                ApiError
            ]),
            f["errors"]
        );
        assert_eq!(
            json!(from_value::<AuthState>(f["authState"].clone()).unwrap()),
            f["authState"]
        );
        assert_eq!(
            json!(from_value::<ApiErrorPayload>(f["expiredError"].clone()).unwrap()),
            f["expiredError"]
        );
        assert_eq!(
            json!(from_value::<CalendarEvent>(f["event"].clone()).unwrap()),
            f["event"]
        );
        assert_eq!(
            json!(from_value::<UpdateInfo>(f["updateInfo"].clone()).unwrap()),
            f["updateInfo"]
        );
        assert_eq!(
            json!(from_value::<UpdateProgress>(f["updateProgress"].clone()).unwrap()),
            f["updateProgress"]
        );
    }
}
