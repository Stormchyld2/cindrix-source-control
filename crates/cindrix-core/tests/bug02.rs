//! BUG-02 regression tests (owner acceptance, build 1b69e17): after the data folder was deleted the app showed
//! "GitHub: Not connected" although a valid token was still in secure storage. The stored credential is the source
//! of truth; account metadata must be rebuilt from it, but never against an explicit Disconnect.
mod common;
use cindrix_core::*;
use cindrix_credentials::{CredError, CredentialStore, MemoryStore, Secret};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

const TOKEN: &str = "github_pat_SECRETVALUE_0123456789";

/// A store that survives Service instances (like Windows Credential Manager survives a deleted data folder).
#[derive(Clone, Default)]
struct Shared(Arc<MemoryStore>);
impl CredentialStore for Shared {
    fn get(&self, a: &str) -> Result<Option<Secret>, CredError> { self.0.get(a) }
    fn set(&self, a: &str, s: &Secret) -> Result<(), CredError> { self.0.set(a, s) }
    fn delete(&self, a: &str) -> Result<(), CredError> { self.0.delete(a) }
    fn backend(&self) -> &'static str { "test" }
    fn is_secure(&self) -> bool { true }
}
struct Broken;
impl CredentialStore for Broken {
    fn get(&self, _: &str) -> Result<Option<Secret>, CredError> { Err(CredError::Os(5)) }
    fn set(&self, _: &str, _: &Secret) -> Result<(), CredError> { Err(CredError::Os(5)) }
    fn delete(&self, _: &str) -> Result<(), CredError> { Err(CredError::Os(5)) }
    fn backend(&self) -> &'static str { "broken" }
    fn is_secure(&self) -> bool { true }
}

// 0 = healthy, 1 = token rejected (401), 2 = forbidden (403), 3 = unreachable (server not answering usefully)
struct Env { _d: tempfile::TempDir, data: PathBuf, mode: Arc<AtomicU8>, srv: common::Server, creds: Shared }
fn env() -> Env {
    let d = tempfile::tempdir().unwrap(); let data = d.path().join("CindrixData");
    let mode = Arc::new(AtomicU8::new(0)); let m2 = mode.clone();
    let srv = common::serve(move |r, _| match (m2.load(Ordering::SeqCst), r.path.as_str()) {
        (1, _) => (401, vec![], br#"{"message":"Bad credentials"}"#.to_vec()),
        (2, _) => (403, vec![], br#"{"message":"Resource not accessible by personal access token"}"#.to_vec()),
        (_, "/user") => common::j(json!({"login":"me","id":1,"name":"Me","avatar_url":null})),
        (_, p) if p.starts_with("/user/repos") => common::j(json!([{"id":1,"name":"priv","full_name":"me/priv","private":true,"is_template":false,"default_branch":"main","html_url":"u","clone_url":"c","description":null,"pushed_at":null,"updated_at":null,"fork":false,"archived":false,"owner":{"login":"me"}}])),
        _ => (404, vec![], b"{}".to_vec()),
    });
    Env { _d: d, data, mode, srv, creds: Shared::default() }
}
fn svc(e: &Env, base: Option<String>) -> Service {
    let b = base.unwrap_or_else(|| e.srv.base.clone());
    Service::new(ServiceConfig { data_dir: e.data.clone(), askpass_exe: PathBuf::from("askpass"), creds: Box::new(e.creds.clone()), github_base: Some((b.clone(), b)), app_version: "test".into() })
}
fn st(s: &Service) -> Value { s.call("github.status", json!({}), None).unwrap() }
fn no_secret(v: &Value, e: &Env) {
    assert!(!v.to_string().contains("SECRETVALUE"), "secret leaked in response: {v}");
    if let Ok(t) = fs::read_to_string(e.data.join("settings.json")) { assert!(!t.contains("SECRETVALUE"), "secret leaked to settings.json"); }
}

#[test]
fn credential_is_recovered_and_metadata_rebuilt_after_settings_loss() {
    let e = env(); let s = svc(&e, None);
    assert_eq!(s.call("github.connect", json!({"token": TOKEN}), None).unwrap()["state"], "connected");
    drop(s);
    fs::remove_dir_all(&e.data).unwrap(); // the owner's accident: CindrixData deleted, Credential Manager untouched
    let s = svc(&e, None);
    let v = st(&s);
    assert_eq!(v["state"], "connected", "{v}"); assert_eq!(v["connected"], true);
    assert_eq!(v["recovered"], true); assert_eq!(v["account"]["login"], "me"); assert_eq!(v["credential_present"], true);
    no_secret(&v, &e);
    // metadata persisted again; the next status is an ordinary connected state, and the repo list is live
    let again = st(&s); assert_eq!(again["recovered"], false); assert_eq!(again["state"], "connected");
    let l = s.call("remote_repos.list", json!({"refresh": true}), None).unwrap();
    assert_eq!(l["source"], "live"); assert_eq!(l["stale"], false); assert_eq!(l["repos"][0]["full_name"], "me/priv");
    no_secret(&l, &e);
}

#[test]
fn ordinary_restart_keeps_connection_without_recovery() {
    let e = env(); let s = svc(&e, None);
    s.call("github.connect", json!({"token": TOKEN}), None).unwrap(); drop(s);
    let s2 = svc(&e, None); let v = st(&s2);
    assert_eq!(v["state"], "connected"); assert_eq!(v["recovered"], false); assert_eq!(v["account"]["login"], "me");
}

#[test]
fn explicit_disconnect_is_respected_even_after_settings_loss() {
    let e = env(); let s = svc(&e, None);
    s.call("github.connect", json!({"token": TOKEN}), None).unwrap();
    s.call("github.disconnect", json!({}), None).unwrap();
    assert_eq!(st(&s)["state"], "disconnected");
    drop(s); fs::remove_dir_all(&e.data).unwrap();
    let s = svc(&e, None); let v = st(&s);
    assert_eq!(v["state"], "disconnected"); assert_eq!(v["credential_present"], false);
}

#[test]
fn offline_keeps_saved_credential_and_reports_it_honestly() {
    let e = env(); let s = svc(&e, None);
    s.call("github.connect", json!({"token": TOKEN}), None).unwrap(); drop(s);
    // with saved metadata
    let off = svc(&e, Some("http://127.0.0.1:9".into())); let v = st(&off);
    assert_eq!(v["state"], "offline"); assert_eq!(v["credential_present"], true); assert_eq!(v["account"]["login"], "me");
    // metadata lost AND offline: must not claim "disconnected", must not invent an account, must not write one
    fs::remove_dir_all(&e.data).unwrap();
    let off = svc(&e, Some("http://127.0.0.1:9".into())); let v = st(&off);
    assert_eq!(v["state"], "offline", "{v}"); assert_eq!(v["credential_present"], true); assert!(v["account"].is_null());
    assert!(v["message"].as_str().unwrap().contains("saved token"));
    no_secret(&v, &e);
    // back online: automatic recovery
    let on = svc(&e, None); assert_eq!(st(&on)["state"], "connected");
    // offline local work is unaffected: the git info operation still works
    assert!(off.call("git.info", json!({}), None).is_ok());
}

#[test]
fn rejected_and_permission_limited_credentials_are_distinguished() {
    let e = env(); let s = svc(&e, None);
    s.call("github.connect", json!({"token": TOKEN}), None).unwrap();
    e.mode.store(1, Ordering::SeqCst);
    let v = st(&s); assert_eq!(v["state"], "expired"); assert_eq!(v["connected"], false); assert_eq!(v["credential_present"], true);
    assert!(v["message"].as_str().unwrap().contains("rejected")); no_secret(&v, &e);
    e.mode.store(2, Ordering::SeqCst);
    let v = st(&s); assert_eq!(v["state"], "permission_limited"); assert!(v["message"].as_str().unwrap().contains("permissions")); no_secret(&v, &e);
    // settings lost + rejected token: reported as rejected, nothing recovered
    e.mode.store(1, Ordering::SeqCst); drop(s); fs::remove_dir_all(&e.data).unwrap();
    let s = svc(&e, None); let v = st(&s); assert_eq!(v["state"], "expired"); assert!(v["account"].is_null());
    // listing with a rejected token: cached/empty list is marked stale with a typed reason, never silent
    let l = s.call("remote_repos.list", json!({"refresh": true}), None).unwrap();
    assert_eq!(l["stale"], true); assert_eq!(l["source"], "cached"); assert_eq!(l["error"]["kind"], "unauthorized"); no_secret(&l, &e);
}

#[test]
fn unreadable_credential_store_is_reported_not_swallowed() {
    let e = env();
    let s = Service::new(ServiceConfig { data_dir: e.data.clone(), askpass_exe: PathBuf::from("a"), creds: Box::new(Broken), github_base: Some((e.srv.base.clone(), e.srv.base.clone())), app_version: "t".into() });
    let v = st(&s); assert_eq!(v["state"], "credential_error"); assert!(v["message"].as_str().unwrap().contains("could not be read"));
    assert!(!v.to_string().contains("SECRETVALUE"));
}

/// Native Windows: the REAL Credential Manager keeps the token while the data folder is deleted. Ignored by
/// default so a developer's own stored credential is never touched; CI runs it explicitly on a clean runner.
#[test]
#[ignore = "touches the real Windows Credential Manager; CI only (SC_ALLOW_CREDMAN_WRITE=1)"]
fn native_credential_manager_survives_data_folder_loss() {
    assert_eq!(std::env::var("SC_ALLOW_CREDMAN_WRITE").as_deref(), Ok("1"), "set SC_ALLOW_CREDMAN_WRITE=1 to run");
    let e = env();
    let mk = |base: &str| Service::new(ServiceConfig { data_dir: e.data.clone(), askpass_exe: PathBuf::from("a"), creds: cindrix_credentials::default_store(), github_base: Some((base.into(), base.into())), app_version: "t".into() });
    assert!(cindrix_credentials::default_store().get("github-token").unwrap().is_none(), "refusing to run: a github-token credential already exists on this machine");
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let s = mk(&e.srv.base);
        assert_eq!(s.call("github.connect", json!({"token": TOKEN}), None).unwrap()["state"], "connected");
        drop(s); fs::remove_dir_all(&e.data).unwrap();
        let s = mk(&e.srv.base); let v = st(&s);
        assert_eq!(v["state"], "connected", "{v}"); assert_eq!(v["recovered"], true); assert_eq!(v["auth_storage"].as_str().map(|x| x.to_lowercase().contains("windows")), Some(true), "{v}");
        no_secret(&v, &e);
        s.call("github.disconnect", json!({}), None).unwrap();
        assert!(cindrix_credentials::default_store().get("github-token").unwrap().is_none());
        drop(s); fs::remove_dir_all(&e.data).unwrap();
        assert_eq!(st(&mk(&e.srv.base))["state"], "disconnected");
    }));
    let _ = cindrix_credentials::default_store().delete("github-token");
    if let Err(p) = result { std::panic::resume_unwind(p); }
}
