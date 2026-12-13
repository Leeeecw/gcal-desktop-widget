use crate::{cache::*, credentials::*, models::*};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tokio::sync::{watch, Mutex as AsyncMutex};

// A failed credential deletion must survive an application restart. The marker
// contains only the desired logged-out state, never a token or account name.
const RETIREMENT: &str = "retirement.json";

#[derive(serde::Serialize, serde::Deserialize)]
struct Retirement {
    status: AuthStatus,
    reset: bool,
}

impl Retirement {
    fn finish(&self, store: &dyn SecretStore, dir: &Path) -> Result<(), String> {
        let tokens = store.clear_tokens();
        let client = if self.reset { store.clear_client_credentials() } else { Ok(()) };
        let events = clear_event_cache(dir);
        tokens.and(client).and(events)?;
        if self.status != AuthStatus::Expired {
            match std::fs::remove_file(dir.join(RETIREMENT)) {
                Ok(()) => (),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(_) => return Err("로그아웃 기록을 정리할 수 없습니다.".into()),
            }
        }
        Ok(())
    }

    fn recover(store: &dyn SecretStore, dir: &Path) -> Option<(AuthStatus, Option<String>)> {
        let bytes = match std::fs::read(dir.join(RETIREMENT)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(_) => return Some((AuthStatus::SignedOut, Some("로그아웃 기록을 확인할 수 없습니다.".into()))),
            Ok(data) => data,
        };
        let mut action = serde_json::from_slice::<Self>(&bytes)
            .unwrap_or(Self { status: AuthStatus::SignedOut, reset: false });
        if action.status == AuthStatus::SignedIn {
            action.status = AuthStatus::SignedOut;
        }
        let error = action.finish(store, dir).err();
        Some((action.status, error))
    }
}

struct State {
    status: AuthStatus,
    id: Option<String>,
    attempt: u64,
    latest: Option<ViewRequest>,
    counter: u64,
    refresh: Arc<AsyncMutex<()>>,
    message: Option<String>,
}
impl State {
    fn auth(&self) -> AuthState {
        AuthState {
            status: self.status.clone(),
            session_id: self.id.clone(),
            last_request_id: self.id.as_ref().map(|_| self.counter),
            email: None,
            message: self.message.clone(),
        }
    }
    fn check(&self, id: &str) -> ApiResult<()> {
        if self.id.as_deref() == Some(id) {
            Ok(())
        } else {
            Err(ApiErrorPayload::stale())
        }
    }
}
pub struct Session {
    pub store: Arc<dyn SecretStore>,
    dir: PathBuf,
    state: Mutex<State>,
    attempt_tx: watch::Sender<u64>,
    notify: Box<dyn Fn(String, AuthState) + Send + Sync>,
}
pub struct ActiveGrant {
    pub core: Arc<Session>,
    pub id: String,
    pub refresh: Arc<AsyncMutex<()>>,
}
impl Session {
    pub fn new(
        store: Arc<dyn SecretStore>,
        dir: PathBuf,
        notify: impl Fn(String, AuthState) + Send + Sync + 'static,
    ) -> Arc<Self> {
        let (status, id, message) = if let Some((status, message)) = Retirement::recover(store.as_ref(), &dir) {
            (status, None, message)
        } else {
            let loaded = store.load_client_credentials().and_then(|c| match c {
                None => Ok((AuthStatus::NeedsCredentials, None)),
                Some(_) => Ok(match store.load_tokens()? {
                    Some(t) => (AuthStatus::SignedIn, Some(t.session_id)),
                    None => (AuthStatus::SignedOut, None),
                }),
            });
            let message = loaded.as_ref().err().cloned();
            let (status, id) = loaded.unwrap_or((AuthStatus::NeedsCredentials, None));
            if id.is_none() {
                let _ = clear_event_cache(&dir);
            }
            (status, id, message)
        };
        let (attempt_tx, _) = watch::channel(0);
        Arc::new(Self {
            store,
            dir,
            attempt_tx,
            notify: Box::new(notify),
            state: Mutex::new(State {
                status,
                id,
                message,
                latest: None,
                counter: 0,
                attempt: 0,
                refresh: Arc::default(),
            }),
        })
    }
    pub fn status(&self) -> AuthState {
        self.state.lock().unwrap().auth()
    }
    fn invalidate(&self, s: &mut State, status: AuthStatus, reset: bool) -> ApiResult<u64> {
        s.attempt += 1;
        let _ = self.attempt_tx.send(s.attempt);
        s.latest = None;
        let id = s.id.take();
        s.status = status;
        s.message = None;
        let action = Retirement { status: s.status.clone(), reset };
        let saved = atomic(&self.dir, RETIREMENT, &action);
        if let Some(ref old) = id {
            (self.notify)(old.clone(), s.auth())
        }
        // Always attempt cleanup, even when the file system is unavailable.
        let cleared = action.finish(self.store.as_ref(), &self.dir);
        if let Err(e) = cleared.and(saved) {
            s.message = Some(e.clone());
            if let Some(old) = id {
                (self.notify)(old, s.auth())
            }
            return Err(e.into());
        }
        Ok(s.attempt)
    }
    pub fn retire(&self, status: AuthStatus, reset: bool) -> ApiResult<u64> {
        self.invalidate(&mut self.state.lock().unwrap(), status, reset)
    }
    pub fn subscribe_attempt(&self) -> watch::Receiver<u64> {
        self.attempt_tx.subscribe()
    }
    pub fn replace_client(&self, c: OAuthClientCredentials) -> ApiResult<AuthState> {
        let c = c.validated()?;
        let mut s = self.state.lock().unwrap();
        self.store.save_client_credentials(&c)?;
        self.invalidate(&mut s, AuthStatus::SignedOut, false)?;
        Ok(s.auth())
    }
    pub fn activate(&self, n: u64, t: &OAuthTokens) -> ApiResult<AuthState> {
        let mut s = self.state.lock().unwrap();
        if n != s.attempt || s.id.is_some() {
            return Err(ApiErrorPayload::stale());
        }
        self.store.save_tokens(t)?;
        s.id = Some(t.session_id.clone());
        s.status = AuthStatus::SignedIn;
        s.refresh = Arc::default();
        s.counter = 0;
        s.message = None;
        Ok(s.auth())
    }
    pub fn grant(self: &Arc<Self>, id: &str) -> ApiResult<ActiveGrant> {
        let s = self.state.lock().unwrap();
        s.check(id)?;
        Ok(ActiveGrant {
            core: self.clone(),
            id: id.into(),
            refresh: s.refresh.clone(),
        })
    }
    pub fn register(&self, v: &ViewRequest) -> ApiResult<()> {
        let mut s = self.state.lock().unwrap();
        s.check(&v.session_id)?;
        if v.month_key.len() != 7
            || format!("{}-01", v.month_key)
                .parse::<chrono::NaiveDate>()
                .is_err()
            || v.request_id == 0
            || v.request_id > 9_007_199_254_740_991
            || v.request_id < s.counter
            || (v.request_id == s.counter && s.latest.as_ref() != Some(v))
        {
            return Err(ApiErrorPayload::stale());
        }
        s.counter = v.request_id;
        s.latest = Some(v.clone());
        Ok(())
    }
    pub fn cached(&self, v: &ViewRequest) -> ApiResult<Option<Vec<CalendarEvent>>> {
        self.register(v)?;
        let s = self.state.lock().unwrap();
        if s.latest.as_ref() != Some(v) {
            return Err(ApiErrorPayload::stale());
        }
        Ok(load_cached_month(&self.dir, v)?)
    }
    pub fn commit(&self, v: &ViewRequest, events: &[CalendarEvent]) -> ApiResult<()> {
        let s = self.state.lock().unwrap();
        if s.latest.as_ref() != Some(v) {
            return Err(ApiErrorPayload::stale());
        }
        Ok(save_cached_month(&self.dir, v, events)?)
    }
}
impl ActiveGrant {
    pub fn current(&self) -> ApiResult<()> {
        self.core.state.lock().unwrap().check(&self.id)
    }
    pub fn snapshot(&self) -> ApiResult<(OAuthTokens, OAuthClientCredentials)> {
        let s = self.core.state.lock().unwrap();
        s.check(&self.id)?;
        let tokens = self
            .core
            .store
            .load_tokens()?
            .filter(|t| t.session_id == self.id)
            .ok_or_else(ApiErrorPayload::stale)?;
        let client = self
            .core
            .store
            .load_client_credentials()?
            .ok_or_else(ApiErrorPayload::stale)?;
        Ok((tokens, client))
    }
    pub fn finish_refresh(&self, result: ApiResult<OAuthTokens>) -> ApiResult<String> {
        let mut s = self.core.state.lock().unwrap();
        s.check(&self.id)?;
        match result {
            Ok(t) if t.session_id == self.id => {
                if let Err(e) = self.core.store.save_tokens(&t) {
                    self.core.invalidate(&mut s, AuthStatus::Expired, false)?;
                    return Err(e.into());
                }
                Ok(t.access_token)
            }
            Ok(_) => Err(ApiErrorPayload::stale()),
            Err(e) => {
                if e.kind == AppErrorKind::AuthExpired {
                    self.core.invalidate(&mut s, AuthStatus::Expired, false)?;
                }
                Err(e)
            }
        }
    }
    pub fn expire_if_current(&self, token: &str) -> ApiResult<()> {
        let mut s = self.core.state.lock().unwrap();
        s.check(&self.id)?;
        if self
            .core
            .store
            .load_tokens()?
            .is_some_and(|t| t.access_token == token && t.session_id == self.id)
        {
            self.core.invalidate(&mut s, AuthStatus::Expired, false)?;
            Ok(())
        } else {
            Err(ApiErrorPayload::stale())
        }
    }
    pub fn after_write(&self) -> ApiResult<()> {
        let mut s = self.core.state.lock().unwrap();
        s.check(&self.id)?;
        s.latest = None;
        if let Err(e) = clear_event_cache(&self.core.dir) {
            s.message = Some(e)
        }
        Ok(())
    }
}
#[cfg(test)]
pub fn test_login(expiry: i64) -> (tempfile::TempDir, ActiveGrant) {
    let store = Arc::new(InMemorySecretStore::default());
    store
        .save_client_credentials(&OAuthClientCredentials {
            client_id: "id".into(),
            client_secret: "secret".into(),
        })
        .unwrap();
    store
        .save_tokens(&OAuthTokens {
            access_token: "old".into(),
            refresh_token: Some("initial".into()),
            session_id: "A".into(),
            expires_at_epoch: expiry,
        })
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let core = Session::new(store, dir.path().into(), |_, _| {});
    (dir, core.grant("A").unwrap())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_removal_cannot_restore_retired_login_after_restart() {
        use std::sync::atomic::Ordering;
        for reason in [AuthStatus::SignedOut, AuthStatus::Expired] {
            let dir = tempfile::tempdir().unwrap();
            let store = Arc::new(InMemorySecretStore::default());
            store.save_client_credentials(&OAuthClientCredentials {
                client_id: "fake".into(), client_secret: "fake".into(),
            }).unwrap();
            store.save_tokens(&OAuthTokens {
                access_token: "fake".into(), refresh_token: None,
                session_id: "retired".into(), expires_at_epoch: 12,
            }).unwrap();
            let start = || Session::new(store.clone(), dir.path().into(), |_, _| {});
            let app = start();
            store.refuse_delete.store(true, Ordering::SeqCst);
            assert!(app.retire(reason.clone(), false).is_err());
            assert!(store.load_tokens().unwrap().is_some());
            drop(app);
            let blocked = start().status();
            assert_eq!(blocked.status, reason);
            assert!(blocked.session_id.is_none());
            assert!(blocked.message.is_some());
            store.refuse_delete.store(false, Ordering::SeqCst);
            let recovered = start();
            assert_eq!(recovered.status().status, reason);
            assert!(store.load_tokens().unwrap().is_none());
            assert!(store.load_client_credentials().unwrap().is_some());
            let n = recovered.retire(AuthStatus::SignedOut, false).unwrap();
            recovered.activate(n, &OAuthTokens {
                access_token: "new".into(), refresh_token: None,
                session_id: "new".into(), expires_at_epoch: 123,
            }).unwrap();
            assert_eq!(start().status().session_id.as_deref(), Some("new"));
        }
    }
    #[test]
    fn failed_client_save_preserves_existing_auth_status() {
        let valid = OAuthClientCredentials {
            client_id: "123-example.apps.googleusercontent.com".into(),
            client_secret: "secret".into(),
        };

        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(InMemorySecretStore::default());
        let session = Session::new(store.clone(), dir.path().into(), |_, _| {});
        assert_eq!(session.status().status, AuthStatus::NeedsCredentials);
        *store.fail.lock().unwrap() = Some("oauth_client");
        assert!(session.replace_client(valid.clone()).is_err());
        assert_eq!(session.status().status, AuthStatus::NeedsCredentials);

        *store.fail.lock().unwrap() = None;
        session.replace_client(valid.clone()).unwrap();
        let n = session.retire(AuthStatus::SignedOut, false).unwrap();
        session
            .activate(
                n,
                &OAuthTokens {
                    access_token: "tok".into(),
                    refresh_token: None,
                    session_id: "active".into(),
                    expires_at_epoch: 123,
                },
            )
            .unwrap();
        *store.fail.lock().unwrap() = Some("oauth_client");
        assert!(session.replace_client(valid).is_err());
        assert_eq!(session.status().status, AuthStatus::SignedIn);
        assert_eq!(session.status().session_id.as_deref(), Some("active"));
    }
    #[test]
    fn stale_views_and_retired_logins_never_commit() {
        let (d, g) = test_login(0);
        let c = &g.core;
        let a = ViewRequest {
            session_id: "A".into(),
            month_key: "2026-12".into(),
            request_id: 1,
        };
        let b = ViewRequest {
            request_id: 2,
            month_key: "2027-01".into(),
            ..a.clone()
        };
        let back = ViewRequest {
            request_id: 3,
            ..a.clone()
        };
        c.register(&a).unwrap();
        c.register(&b).unwrap();
        assert!(c.commit(&a, &[]).is_err());
        c.register(&back).unwrap();
        assert!(c.register(&a).is_err());
        assert!(c.commit(&a, &[]).is_err());
        c.commit(&back, &[]).unwrap();
        assert!(load_cached_month(d.path(), &back).unwrap().is_some());
        g.after_write().unwrap();
        assert!(c.commit(&back, &[]).is_err());
        assert!(c.register(&back).is_err());
        let first = c.retire(AuthStatus::SignedOut, false).unwrap();
        c.retire(AuthStatus::SignedOut, false).unwrap();
        assert!(c
            .activate(
                first,
                &OAuthTokens {
                    session_id: "B".into(),
                    access_token: "a".into(),
                    refresh_token: None,
                    expires_at_epoch: 10
                }
            )
            .is_err());
        assert!(g.current().is_err());
        assert!(load_cached_month(d.path(), &back).unwrap().is_none());
        assert!(c.store.load_client_credentials().unwrap().is_some());
    }
}
