#[cfg(test)]
mod tests {
 use super::*;
 use crate::session::test_login;
 #[test]
 fn pkce_and_authorize_url(){
  let p=generate_pkce();
  assert_eq!(p.challenge,URL_SAFE_NO_PAD.encode(Sha256::digest(p.verifier.as_bytes())));
  let url=build_authorize_url("a","http://127.0.0.1:1/","s",&p.challenge);
  for flag in ["state=s","S256","access_type=offline","prompt=consent","calendar.events",p.challenge.as_str()]{assert!(url.contains(flag))}
 }
 #[tokio::test]
 async fn refresh_continuity_and_expiry(){
  let (_dir,grant)=test_login(0);
  let mut server=mockito::Server::new_async().await;
  let http=client();
  for (body,expected) in [("","initial"),(r#","refresh_token":"next""#,"next"),("","next"),(r#","refresh_token":null"#,"next"),(r#","refresh_token":" ""#,"next")]{
   let m=server.mock("POST","/").with_body(format!(r#"{{"access_token":"renewed","expires_in":1{body}}}"#)).expect(1).create_async().await;
   assert_eq!(ensure_valid_access_token(&http,&grant,&server.url()).await.unwrap(),"renewed");
   m.assert_async().await;
   let tokens=grant.core.store.load_tokens().unwrap().unwrap();
   assert_eq!(tokens.refresh_token.as_deref(),Some(expected));
   assert_eq!(tokens.session_id,"A");
  }
  let _m=server.mock("POST","/").with_status(400).with_body(r#"{"error":"invalid_grant"}"#).create_async().await;
  assert_eq!(ensure_valid_access_token(&http,&grant,&server.url()).await.unwrap_err().kind,AppErrorKind::AuthExpired);
  assert_eq!(grant.core.status().status,AuthStatus::Expired);
  assert!(grant.core.store.load_tokens().unwrap().is_none());
  assert!(grant.core.store.load_client_credentials().unwrap().is_some());
 }
 #[tokio::test]
 async fn single_flight_and_late_responses(){
  let (_dir,g)=test_login(0);
  let mut server=mockito::Server::new_async().await;
  let m=server.mock("POST","/").with_body(r#"{"access_token":"one","expires_in":3600}"#).expect(1).create_async().await;
  let (h,url)=(client(),server.url());
  let (a,b)=tokio::join!(ensure_valid_access_token(&h,&g,&url),ensure_valid_access_token(&h,&g,&url));
  assert_eq!(a.unwrap(),b.unwrap());m.assert_async().await;
  let old=g.core.store.load_tokens().unwrap().unwrap();
  let n=g.core.retire(AuthStatus::SignedOut,false).unwrap();
  let new=OAuthTokens{session_id:"B".into(),..old.clone()};
  g.core.activate(n,&new).unwrap();
  assert!(g.finish_refresh(Err(ApiErrorPayload::expired())).is_err());
  assert!(g.finish_refresh(Ok(old)).is_err());
  assert!(g.core.store.load_tokens().unwrap().unwrap()==new)
 }
}
