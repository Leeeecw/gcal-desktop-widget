use crate::{credentials::*, models::*, session::ActiveGrant};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::Utc;
use rand::{rngs::OsRng, RngCore};
use reqwest::Client;
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
    time::timeout,
};
use url::Url;

pub const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub fn client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("HTTP 초기화 오류")
}
pub struct PkcePair {
    pub verifier: String,
    pub challenge: String,
}
fn random() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}
pub fn generate_pkce() -> PkcePair {
    let verifier = random();
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    PkcePair {
        verifier,
        challenge,
    }
}
pub fn build_authorize_url(
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    challenge: &str,
) -> String {
    let mut url = Url::parse("https://accounts.google.com/o/oauth2/v2/auth").unwrap();
    url.query_pairs_mut().extend_pairs([
        ("client_id", client_id),
        ("redirect_uri", redirect_uri),
        ("state", state),
        ("response_type", "code"),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("access_type", "offline"),
        ("prompt", "consent"),
        ("scope", "https://www.googleapis.com/auth/calendar.events"),
    ]);
    url.into()
}
fn invalid() -> ApiErrorPayload {
    ApiErrorPayload::new(
        AppErrorKind::InvalidCredentials,
        "데스크톱 앱 인증 정보를 확인해 주세요.",
    )
}
pub fn response_error(status: u16, body: &serde_json::Value) -> ApiErrorPayload {
    let reason = body
        .pointer("/error/errors/0/reason")
        .and_then(|v| v.as_str());
    if status == 429
        || (status == 403 && matches!(reason, Some("rateLimitExceeded" | "userRateLimitExceeded")))
    {
        ApiErrorPayload::new(
            AppErrorKind::RateLimited,
            "요청 한도를 초과했습니다. 잠시 후 다시 시도해 주세요.",
        )
    } else if status >= 500 {
        ApiErrorPayload::api("Google 서비스가 일시적으로 응답하지 않습니다.")
    } else {
        ApiErrorPayload::api(&format!("Google 요청에 실패했습니다. ({status})"))
    }
}
#[derive(serde::Deserialize)]
struct Reply {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: i64,
}
async fn exchange(
    http: &Client,
    endpoint: &str,
    c: &OAuthClientCredentials,
    fields: &[(&str, &str)],
    old: Option<&OAuthTokens>,
) -> ApiResult<OAuthTokens> {
    let mut form = vec![
        ("client_id", c.client_id.as_str()),
        ("client_secret", c.client_secret.as_str()),
    ];
    form.extend_from_slice(fields);
    let res = http
        .post(endpoint)
        .form(&form)
        .send()
        .await
        .map_err(|_| ApiErrorPayload::offline())?;
    let status = res.status();
    let value = res
        .json::<serde_json::Value>()
        .await
        .map_err(|_| ApiErrorPayload::api("인증 응답을 확인할 수 없습니다."))?;
    if !status.is_success() {
        return Err(match value["error"].as_str() {
            Some("invalid_grant") if old.is_some() => ApiErrorPayload::expired(),
            Some("invalid_client" | "invalid_grant") => invalid(),
            _ => response_error(status.as_u16(), &value),
        });
    }
    let r: Reply = serde_json::from_value(value).map_err(|_| invalid())?;
    if r.access_token.is_empty() || r.expires_in <= 0 {
        return Err(invalid());
    }
    Ok(OAuthTokens {
        access_token: r.access_token,
        refresh_token: r
            .refresh_token
            .filter(|s| !s.trim().is_empty())
            .or_else(|| old.and_then(|t| t.refresh_token.clone())),
        session_id: old
            .map(|t| t.session_id.clone())
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
        expires_at_epoch: Utc::now().timestamp().saturating_add(r.expires_in),
    })
}
async fn callback(listener: TcpListener, state: &str) -> ApiResult<String> {
    use tokio::io::AsyncReadExt;
    loop {
        let (mut stream, _) = listener
            .accept()
            .await
            .map_err(|_| ApiErrorPayload::offline())?;
        let mut line = String::new();
        let got_line = {
            let mut reader = BufReader::new((&mut stream).take(8192));
            if matches!(
                timeout(Duration::from_secs(3), reader.read_line(&mut line)).await,
                Ok(Ok(n)) if n > 0
            ) {
                // Drain remaining HTTP headers so closing the socket on Windows avoids TCP RST.
                let mut header = String::new();
                let _ = timeout(Duration::from_secs(2), async {
                    loop {
                        header.clear();
                        match reader.read_line(&mut header).await {
                            Ok(0) | Err(_) => break,
                            Ok(_) if header == "\r\n" || header == "\n" => break,
                            Ok(_) => {}
                        }
                    }
                })
                .await;
                true
            } else {
                false
            }
        };
        if !got_line {
            continue;
        }
        let Some(target) = line
            .strip_prefix("GET /?")
            .and_then(|s| s.split_whitespace().next())
        else {
            let _ = stream
                .write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await;
            let _ = stream.shutdown().await;
            continue;
        };
        let params: std::collections::HashMap<_, _> =
            url::form_urlencoded::parse(target.as_bytes())
                .into_owned()
                .collect();
        let valid = params.get("state").is_some_and(|s| s == state);
        let code = params.get("code").filter(|s| valid && !s.is_empty());
        let msg = if code.is_some() {
            "인증 요청을 받았습니다. 이 창을 닫고 캘린더로 돌아가세요."
        } else {
            "로그인을 완료하지 못했습니다. 캘린더로 돌아가세요."
        };
        let body = format!(
            "<!doctype html><html lang=ko><title>월간 캘린더</title><p>{msg}</p></html>"
        );
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=UTF-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(response.as_bytes()).await;
        let _ = stream.shutdown().await;
        if valid {
            return code
                .cloned()
                .ok_or_else(|| ApiErrorPayload::api("로그인을 취소했습니다."));
        }
    }
}
pub async fn run_loopback_login<F, C>(
    store: &dyn SecretStore,
    token_endpoint: &str,
    open_browser: F,
    cancel: C,
) -> ApiResult<OAuthTokens>
where
    F: FnOnce(&str) -> Result<(), String>,
    C: std::future::Future<Output = ()>,
{
    let c = store.load_client_credentials()?.ok_or_else(invalid)?;
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|_| ApiErrorPayload::api("로컬 인증 창을 시작할 수 없습니다."))?;
    let redirect = format!(
        "http://{}/",
        listener
            .local_addr()
            .map_err(|_| ApiErrorPayload::offline())?
    );
    let pkce = generate_pkce();
    let state = random();
    open_browser(&build_authorize_url(
        &c.client_id,
        &redirect,
        &state,
        &pkce.challenge,
    ))?;
    let code = tokio::select! {
        res = timeout(Duration::from_secs(180), callback(listener, &state)) => {
            res.map_err(|_| ApiErrorPayload::api("로그인 시간이 지났습니다. 다시 시도해 주세요."))??
        }
        _ = cancel => return Err(ApiErrorPayload::stale()),
    };
    exchange(
        &client(),
        token_endpoint,
        &c,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("code_verifier", &pkce.verifier),
            ("redirect_uri", &redirect),
        ],
        None,
    )
    .await
}
pub async fn ensure_valid_access_token(
    http: &Client,
    g: &ActiveGrant,
    endpoint: &str,
) -> ApiResult<String> {
    access(http, g, endpoint, None).await
}
pub async fn access(
    http: &Client,
    g: &ActiveGrant,
    endpoint: &str,
    rejected: Option<&str>,
) -> ApiResult<String> {
    let _serial = g.refresh.lock().await;
    let (t, c) = g.snapshot()?;
    if rejected.map_or(t.expires_at_epoch > Utc::now().timestamp() + 60, |v| {
        v != t.access_token
    }) {
        return Ok(t.access_token);
    }
    let Some(refresh) = &t.refresh_token else {
        return g.finish_refresh(Err(ApiErrorPayload::expired()));
    };
    let result = exchange(
        http,
        endpoint,
        &c,
        &[("grant_type", "refresh_token"), ("refresh_token", refresh)],
        Some(&t),
    )
    .await;
    g.finish_refresh(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::test_login;
    #[test]
    fn pkce_and_authorize_url() {
        let p = generate_pkce();
        assert_eq!(
            p.challenge,
            URL_SAFE_NO_PAD.encode(Sha256::digest(p.verifier.as_bytes()))
        );
        let url = build_authorize_url("a", "http://127.0.0.1:1/", "s", &p.challenge);
        for flag in [
            "state=s",
            "S256",
            "access_type=offline",
            "prompt=consent",
            "calendar.events",
            p.challenge.as_str(),
        ] {
            assert!(url.contains(flag))
        }
    }
    #[tokio::test]
    async fn refresh_continuity_and_expiry() {
        let (_dir, grant) = test_login(0);
        let mut server = mockito::Server::new_async().await;
        let http = client();
        for (body, expected) in [
            ("", "initial"),
            (r#","refresh_token":"next""#, "next"),
            ("", "next"),
            (r#","refresh_token":null"#, "next"),
            (r#","refresh_token":" ""#, "next"),
        ] {
            let m = server
                .mock("POST", "/")
                .with_body(format!(
                    r#"{{"access_token":"renewed","expires_in":1{body}}}"#
                ))
                .expect(1)
                .create_async()
                .await;
            assert_eq!(
                ensure_valid_access_token(&http, &grant, &server.url())
                    .await
                    .unwrap(),
                "renewed"
            );
            m.assert_async().await;
            let tokens = grant.core.store.load_tokens().unwrap().unwrap();
            assert_eq!(tokens.refresh_token.as_deref(), Some(expected));
            assert_eq!(tokens.session_id, "A");
        }
        let _m = server
            .mock("POST", "/")
            .with_status(400)
            .with_body(r#"{"error":"invalid_grant"}"#)
            .create_async()
            .await;
        assert_eq!(
            ensure_valid_access_token(&http, &grant, &server.url())
                .await
                .unwrap_err()
                .kind,
            AppErrorKind::AuthExpired
        );
        assert_eq!(grant.core.status().status, AuthStatus::Expired);
        assert!(grant.core.store.load_tokens().unwrap().is_none());
        assert!(grant
            .core
            .store
            .load_client_credentials()
            .unwrap()
            .is_some());
    }
    async fn http_get(addr: std::net::SocketAddr, path: &str) -> String {
        use tokio::io::AsyncReadExt;
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nUser-Agent: test\r\n\r\n");
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        reply
    }
    fn parse_auth_redirect(url: &str) -> (std::net::SocketAddr, String) {
        let parsed = Url::parse(url).unwrap();
        let redirect = parsed
            .query_pairs()
            .find(|(k, _)| k == "redirect_uri")
            .unwrap()
            .1
            .into_owned();
        let state = parsed
            .query_pairs()
            .find(|(k, _)| k == "state")
            .unwrap()
            .1
            .into_owned();
        let addr = Url::parse(&redirect)
            .unwrap()
            .socket_addrs(|| None)
            .unwrap()[0];
        (addr, state)
    }
    #[tokio::test]
    async fn loopback_callback_validates_state_cancel_and_exchanges_code() {
        let store = InMemorySecretStore::default();
        store
            .save_client_credentials(&OAuthClientCredentials {
                client_id: "123-example.apps.googleusercontent.com".into(),
                client_secret: "secret".into(),
            })
            .unwrap();
        let mut server = mockito::Server::new_async().await;
        let token_mock = server
            .mock("POST", "/")
            .with_body(r#"{"access_token":"live","refresh_token":"ref","expires_in":3600}"#)
            .expect(1)
            .create_async()
            .await;
        let tokens = run_loopback_login(
            &store,
            &server.url(),
            |url| {
                let (addr, state) = parse_auth_redirect(url);
                tokio::spawn(async move {
                    assert!(http_get(addr, "/favicon.ico")
                        .await
                        .starts_with("HTTP/1.1 404"));
                    assert!(http_get(addr, "/?state=wrong&code=bad")
                        .await
                        .contains("완료하지 못했습니다"));
                    let ok = http_get(addr, &format!("/?state={state}&code=good")).await;
                    assert!(ok.contains("Content-Length:"));
                    assert!(ok.contains("인증 요청을 받았습니다"));
                });
                Ok(())
            },
            std::future::pending(),
        )
        .await
        .unwrap();
        assert_eq!(tokens.access_token, "live");
        assert_eq!(tokens.refresh_token.as_deref(), Some("ref"));
        token_mock.assert_async().await;

        let Err(cancelled) = run_loopback_login(
            &store,
            &server.url(),
            |url| {
                let (addr, state) = parse_auth_redirect(url);
                tokio::spawn(async move {
                    let reply =
                        http_get(addr, &format!("/?state={state}&error=access_denied")).await;
                    assert!(reply.contains("완료하지 못했습니다"));
                });
                Ok(())
            },
            std::future::pending(),
        )
        .await
        else {
            panic!("expected cancelled login error");
        };
        assert!(cancelled.message.contains("취소"));
    }
    #[tokio::test]
    async fn loopback_login_stops_when_cancelled() {
        let store = InMemorySecretStore::default();
        store
            .save_client_credentials(&OAuthClientCredentials {
                client_id: "123-example.apps.googleusercontent.com".into(),
                client_secret: "secret".into(),
            })
            .unwrap();
        let (tx, mut rx) = tokio::sync::watch::channel(0u64);
        let (addr_tx, addr_rx) = tokio::sync::oneshot::channel();
        let Err(err) = run_loopback_login(
            &store,
            "http://127.0.0.1:1",
            |url| {
                let (addr, _) = parse_auth_redirect(url);
                let _ = addr_tx.send(addr);
                let _ = tx.send(1);
                Ok(())
            },
            async move {
                let _ = rx.wait_for(|&v| v != 0).await;
            },
        )
        .await
        else {
            panic!("expected stale error on cancellation");
        };
        assert_eq!(err, ApiErrorPayload::stale());
        let addr = addr_rx.await.unwrap();
        assert!(tokio::net::TcpStream::connect(addr).await.is_err());
    }
    #[tokio::test]
    async fn single_flight_and_late_responses() {
        let (_dir, g) = test_login(0);
        let mut server = mockito::Server::new_async().await;
        let m = server
            .mock("POST", "/")
            .with_body(r#"{"access_token":"one","expires_in":3600}"#)
            .expect(1)
            .create_async()
            .await;
        let (h, url) = (client(), server.url());
        let (a, b) = tokio::join!(
            ensure_valid_access_token(&h, &g, &url),
            ensure_valid_access_token(&h, &g, &url)
        );
        assert_eq!(a.unwrap(), b.unwrap());
        m.assert_async().await;
        let old = g.core.store.load_tokens().unwrap().unwrap();
        let n = g.core.retire(AuthStatus::SignedOut, false).unwrap();
        let new = OAuthTokens {
            session_id: "B".into(),
            ..old.clone()
        };
        g.core.activate(n, &new).unwrap();
        assert!(g.finish_refresh(Err(ApiErrorPayload::expired())).is_err());
        assert!(g.finish_refresh(Ok(old)).is_err());
        assert!(g.core.store.load_tokens().unwrap().unwrap() == new)
    }
}
