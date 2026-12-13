use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct OAuthClientCredentials {
    pub client_id: String,
    pub client_secret: String,
}
#[derive(Clone, PartialEq)]
pub struct OAuthTokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at_epoch: i64,
    pub session_id: String,
}
pub fn parse_installed_client_secret_json(raw: &str) -> Result<OAuthClientCredentials, String> {
    #[derive(Deserialize)]
    struct Config {
        installed: OAuthClientCredentials,
    }
    let Config { installed } = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
        .map_err(|_| "Google 데스크톱 앱(Desktop app)용 JSON 파일을 선택해 주세요.".to_string())?;
    installed.validated()
}
impl OAuthClientCredentials {
    pub fn validated(mut self) -> Result<Self, String> {
        self.client_id = self.client_id.trim().into();
        self.client_secret = self.client_secret.trim().into();
        if self.client_id.is_empty() || self.client_secret.is_empty() {
            return Err("클라이언트 ID와 보안 비밀번호를 모두 입력해 주세요.".into());
        }
        let valid_id = self.client_id.strip_suffix(".apps.googleusercontent.com")
            .and_then(|name| name.split_once('-'))
            .is_some_and(|(project, suffix)| {
                !project.is_empty() && project.bytes().all(|b| b.is_ascii_digit())
                    && !suffix.is_empty()
                    && suffix.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            });
        if !valid_id || self.client_secret.contains(char::is_whitespace) {
            return Err("Google Cloud의 데스크톱 앱용 인증 파일을 불러오세요. 계정 이메일과 비밀번호는 입력하지 마세요.".into());
        }
        self.encode()?;
        Ok(self)
    }
    fn encode(&self) -> Result<Vec<u8>, String> {
        let data = serde_json::to_vec(self).map_err(|_| STORAGE.to_string())?;
        check(&data)?;
        Ok(data)
    }
}
pub trait SecretStore: Send + Sync {
    fn load_client_credentials(&self) -> Result<Option<OAuthClientCredentials>, String>;
    fn save_client_credentials(&self, c: &OAuthClientCredentials) -> Result<(), String>;
    fn clear_client_credentials(&self) -> Result<(), String>;
    fn load_tokens(&self) -> Result<Option<OAuthTokens>, String>;
    fn save_tokens(&self, t: &OAuthTokens) -> Result<(), String>;
    fn clear_tokens(&self) -> Result<(), String>;
}
const CLIENT: &str = "oauth_client";
const ACCESS: &str = "oauth_access_token";
const REFRESH: &str = "oauth_refresh_token";
const SESSION: &str = "calendar_session_id";
const EXPIRY: &str = "oauth_expires_at_epoch";
const STORAGE: &str = "Windows 자격 증명 관리자에 접근하지 못했습니다.";
static TRANSACTION: Mutex<()> = Mutex::new(());
fn check(data: &[u8]) -> Result<(), String> {
    if data.is_empty() || data.len() > 2560 {
        return Err("자격 증명의 길이가 올바르지 않습니다.".into());
    }
    Ok(())
}
trait Entries: Send + Sync {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, String>;
    fn write(&self, key: &str, bytes: Option<&[u8]>) -> Result<(), String>;
    fn string(&self, key: &str) -> Result<Option<String>, String> {
        self.read(key)?
            .map(|v| String::from_utf8(v).map_err(|_| STORAGE.to_string()))
            .transpose()
    }
    fn erase_grant(&self) -> Result<(), String> {
        let mut result = Ok(());
        for k in [EXPIRY, SESSION, ACCESS, REFRESH] {
            result = result.and(self.write(k, None))
        }
        result
    }
}
impl<T: Entries> SecretStore for T {
    fn load_client_credentials(&self) -> Result<Option<OAuthClientCredentials>, String> {
        self.read(CLIENT)?
            .map(|v| serde_json::from_slice(&v).map_err(|_| STORAGE.to_string()))
            .transpose()
    }
    fn save_client_credentials(&self, c: &OAuthClientCredentials) -> Result<(), String> {
        self.write(CLIENT, Some(&c.encode()?))
    }
    fn clear_client_credentials(&self) -> Result<(), String> {
        self.write(CLIENT, None)
    }
    fn load_tokens(&self) -> Result<Option<OAuthTokens>, String> {
        let _guard = TRANSACTION.lock().map_err(|_| STORAGE.to_string())?;
        let Some(bytes) = self.read(EXPIRY)? else {
            return Ok(None);
        };
        let Ok(expiry) = <[u8; 8]>::try_from(bytes) else {
            return Ok(None);
        };
        let Some(session_id) = self.string(SESSION)? else {
            return Ok(None);
        };
        let Some(access_token) = self.string(ACCESS)? else {
            return Ok(None);
        };
        if session_id.is_empty() || access_token.is_empty() {
            return Ok(None);
        }
        Ok(Some(OAuthTokens {
            session_id,
            access_token,
            refresh_token: self.string(REFRESH)?,
            expires_at_epoch: i64::from_le_bytes(expiry),
        }))
    }
    fn save_tokens(&self, t: &OAuthTokens) -> Result<(), String> {
        let _guard = TRANSACTION.lock().map_err(|_| STORAGE.to_string())?;
        let access = t.access_token.as_bytes();
        let session = t.session_id.as_bytes();
        let refresh = t.refresh_token.as_deref().map(str::as_bytes);
        check(access)?;
        check(session)?;
        if let Some(r) = refresh {
            check(r)?
        }
        self.write(EXPIRY, None)?;
        let result = self
            .write(ACCESS, Some(access))
            .and_then(|_| self.write(REFRESH, refresh))
            .and_then(|_| self.write(SESSION, Some(session)))
            .and_then(|_| self.write(EXPIRY, Some(&t.expires_at_epoch.to_le_bytes())));
        if result.is_err() {
            let _ = self.erase_grant();
        }
        result
    }
    fn clear_tokens(&self) -> Result<(), String> {
        let _guard = TRANSACTION.lock().map_err(|_| STORAGE.to_string())?;
        self.erase_grant()
    }
}

#[cfg(windows)]
pub struct KeyringSecretStore(pub String);
#[cfg(windows)]
impl Entries for KeyringSecretStore {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, String> {
        match keyring::Entry::new(&self.0, key).and_then(|e| e.get_secret()) {
            Ok(data) => Ok(Some(data)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(STORAGE.into()),
        }
    }
    fn write(&self, key: &str, bytes: Option<&[u8]>) -> Result<(), String> {
        let entry = keyring::Entry::new(&self.0, key).map_err(|_| STORAGE.to_string())?;
        match bytes.map_or_else(|| entry.delete_credential(), |v| entry.set_secret(v)) {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) if bytes.is_none() => Ok(()),
            _ => Err(STORAGE.into()),
        }
    }
}
#[cfg(test)]
#[derive(Default)]
pub struct InMemorySecretStore {
    data: Mutex<std::collections::HashMap<String, Vec<u8>>>,
    pub(crate) fail: Mutex<Option<&'static str>>,
    pub refuse_delete: std::sync::atomic::AtomicBool,
}
#[cfg(test)]
impl Entries for InMemorySecretStore {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.data.lock().unwrap().get(key).cloned())
    }
    fn write(&self, key: &str, bytes: Option<&[u8]>) -> Result<(), String> {
        let mut data = self.data.lock().unwrap();
        if let Some(v) = bytes {
            if *self.fail.lock().unwrap() == Some(key) {
                return Err(STORAGE.into());
            }
            data.insert(key.into(), v.to_vec());
        } else {
            if self.refuse_delete.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(STORAGE.into());
            }
            data.remove(key);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn grant(id: &str) -> OAuthTokens {
        OAuthTokens {
            access_token: "a".repeat(2048),
            refresh_token: Some("r".repeat(512)),
            expires_at_epoch: 123,
            session_id: id.into(),
        }
    }
    #[test]
    fn rejects_account_names_and_incomplete_oauth_ids() {
        for client_id in ["person@example.invalid", "123-", "test.apps.googleusercontent.com",
            "123-a.apps.googleusercontent.com.bad", "123-a b.apps.googleusercontent.com"] {
            assert!(OAuthClientCredentials {
                client_id: client_id.into(), client_secret: "fixture".into(),
            }.validated().is_err());
        }
    }
    #[test]
    fn validates_desktop_before_write() {
        assert!(parse_installed_client_secret_json(r#"{"web":{}}"#)
            .err()
            .unwrap()
            .contains("데스크톱 앱(Desktop app)"));
        for bad in [
            "{}",
            "not json",
            r#"{"installed":{"client_id":"","client_secret":"sec"}}"#,
            r#"{"installed":{"client_id":"cid","client_secret":" "}}"#,
        ] {
            assert!(parse_installed_client_secret_json(bad).is_err())
        }
        let c=parse_installed_client_secret_json(r#"{"installed":{"client_id":"123-example.apps.googleusercontent.com","client_secret":"sec","redirect_uris":["http://localhost"]}}"#).unwrap();
        assert_eq!(c.client_id, "123-example.apps.googleusercontent.com")
    }
    fn roundtrip(s: &dyn SecretStore) {
        let c = OAuthClientCredentials {
            client_id: "cid".into(),
            client_secret: "sec".into(),
        };
        s.save_client_credentials(&c).unwrap();
        s.save_tokens(&grant("A")).unwrap();
        assert!(s.load_tokens().unwrap().unwrap() == grant("A"));
        s.clear_tokens().unwrap();
        assert!(s.load_tokens().unwrap().is_none());
        assert!(s.load_client_credentials().unwrap().unwrap() == c)
    }
    #[test]
    fn token_entries_fit_windows_limit() {
        let s = InMemorySecretStore::default();
        roundtrip(&s);
        s.save_tokens(&grant("A")).unwrap();
        assert_eq!(s.read(ACCESS).unwrap().unwrap().len(), 2048);
        assert_eq!(s.read(REFRESH).unwrap().unwrap().len(), 512);
        let mut b = grant("B");
        b.access_token = "x".repeat(2561);
        assert!(s.save_tokens(&b).is_err());
        assert!(s.load_tokens().unwrap().unwrap() == grant("A"));
        *s.fail.lock().unwrap() = Some(REFRESH);
        assert!(s.save_tokens(&grant("B")).is_err());
        assert!(s.load_tokens().unwrap().is_none());
    }
    #[cfg(windows)]
    #[test]
    fn windows_native_roundtrip() {
        struct Cleanup(KeyringSecretStore);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = self.0.clear_tokens();
                let _ = self.0.clear_client_credentials();
            }
        }
        let test = Cleanup(KeyringSecretStore(format!(
            "gcal-test-{}",
            uuid::Uuid::new_v4()
        )));
        roundtrip(&test.0);
        test.0.save_tokens(&grant("test")).unwrap();
        let reopened = KeyringSecretStore(test.0 .0.clone());
        assert!(reopened.load_tokens().unwrap().unwrap() == grant("test"));
    }
}
