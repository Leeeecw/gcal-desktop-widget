#[cfg(test)]
mod tests {
    use super::*;
    fn grant(id:&str)->OAuthTokens{
        OAuthTokens{access_token:"a".repeat(2048),refresh_token:Some("r".repeat(512)),expires_at_epoch:123,session_id:id.into()}
    }
    #[test]
    fn validates_desktop_before_write(){
        assert!(parse_installed_client_secret_json(r#"{"web":{}}"#).err().unwrap().contains("데스크톱 앱(Desktop app)"));
        for bad in ["{}", "not json",r#"{"installed":{"client_id":"","client_secret":"sec"}}"#,r#"{"installed":{"client_id":"cid","client_secret":" "}}"#]{
            assert!(parse_installed_client_secret_json(bad).is_err())
        }
        let c=parse_installed_client_secret_json(r#"{"installed":{"client_id":"cid","client_secret":"sec","redirect_uris":["http://localhost"]}}"#).unwrap();
        assert_eq!(c.client_id,"cid")
    }
    fn roundtrip(s:&dyn SecretStore){
        let c=OAuthClientCredentials{client_id:"cid".into(),client_secret:"sec".into()};
        s.save_client_credentials(&c).unwrap();
        s.save_tokens(&grant("A")).unwrap();
        assert!(s.load_tokens().unwrap().unwrap()==grant("A"));
        s.clear_tokens().unwrap();
        assert!(s.load_tokens().unwrap().is_none());
        assert!(s.load_client_credentials().unwrap().unwrap()==c)
    }
    #[test]
    fn token_entries_fit_windows_limit(){
        let s=InMemorySecretStore::default();
        roundtrip(&s);
        s.save_tokens(&grant("A")).unwrap();
        assert_eq!(s.read(ACCESS).unwrap().unwrap().len(),2048);
        assert_eq!(s.read(REFRESH).unwrap().unwrap().len(),512);
        let mut b=grant("B");
        b.access_token="x".repeat(2561);
        assert!(s.save_tokens(&b).is_err());
        assert!(s.load_tokens().unwrap().unwrap()==grant("A"));
        *s.fail.lock().unwrap()=Some(REFRESH);
        assert!(s.save_tokens(&grant("B")).is_err());
        assert!(s.load_tokens().unwrap().is_none());
    }
    #[cfg(windows)]
    #[test]
    fn windows_native_roundtrip(){
        struct Cleanup(KeyringSecretStore);
        impl Drop for Cleanup{fn drop(&mut self){
            let _=self.0.clear_tokens();
            let _=self.0.clear_client_credentials();
        }}
        let test=Cleanup(KeyringSecretStore(format!("gcal-test-{}",uuid::Uuid::new_v4())));
        roundtrip(&test.0);
        test.0.save_tokens(&grant("test")).unwrap();
        let reopened=KeyringSecretStore(test.0.0.clone());
        assert!(reopened.load_tokens().unwrap().unwrap()==grant("test"));
    }
}
