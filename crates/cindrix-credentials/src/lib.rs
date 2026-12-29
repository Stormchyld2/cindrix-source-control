//! Secure credential abstraction. Secrets live only in the OS credential store; they are never
//! written to JSON settings, logs, repository files or command-line arguments.

use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Debug, thiserror::Error)]
pub enum CredError {
    #[error("secure credential storage is unavailable on this platform")]
    Unavailable,
    #[error("credential storage error (code {0})")]
    Os(u32),
    #[error("invalid credential data")]
    Invalid,
}

/// A secret string that never prints its value.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);
impl Secret {
    pub fn new(s: impl Into<String>) -> Self { Secret(s.into()) }
    pub fn expose(&self) -> &str { &self.0 }
}
impl std::fmt::Debug for Secret { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("Secret(<redacted>)") } }
impl std::fmt::Display for Secret { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("<redacted>") } }
impl Drop for Secret { fn drop(&mut self) { unsafe { for b in self.0.as_bytes_mut() { std::ptr::write_volatile(b, 0); } } } }

/// Host-independent interface; the Codex host can provide its own implementation.
pub trait CredentialStore: Send + Sync {
    fn get(&self, account: &str) -> Result<Option<Secret>, CredError>;
    fn set(&self, account: &str, secret: &Secret) -> Result<(), CredError>;
    fn delete(&self, account: &str) -> Result<(), CredError>;
    /// Human-readable name of the backing store for the Settings screen.
    fn backend(&self) -> &'static str;
    /// True when the backend is an OS-managed secure store.
    fn is_secure(&self) -> bool;
}

/// In-memory store for tests and for non-Windows development builds. Not persistent, not "secure".
#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, String>>);
impl CredentialStore for MemoryStore {
    fn get(&self, a: &str) -> Result<Option<Secret>, CredError> { Ok(self.0.lock().unwrap().get(a).cloned().map(Secret::new)) }
    fn set(&self, a: &str, s: &Secret) -> Result<(), CredError> { self.0.lock().unwrap().insert(a.into(), s.expose().into()); Ok(()) }
    fn delete(&self, a: &str) -> Result<(), CredError> { self.0.lock().unwrap().remove(a); Ok(()) }
    fn backend(&self) -> &'static str { "In-memory (not persisted)" }
    fn is_secure(&self) -> bool { false }
}

pub const TARGET_PREFIX: &str = "CindrixSourceControl/";

#[cfg(windows)]
pub use win::WindowsCredentialStore;

#[cfg(windows)]
mod win {
    use super::*;
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND, FALSE};
    use windows_sys::Win32::Security::Credentials::{CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC};

    /// Windows Credential Manager (generic credentials, persisted per user/machine).
    #[derive(Default)]
    pub struct WindowsCredentialStore;

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
    fn target(a: &str) -> Vec<u16> { wide(&format!("{TARGET_PREFIX}{a}")) }

    impl CredentialStore for WindowsCredentialStore {
        fn get(&self, account: &str) -> Result<Option<Secret>, CredError> {
            let t = target(account);
            let mut p: *mut CREDENTIALW = std::ptr::null_mut();
            unsafe {
                if CredReadW(t.as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) == FALSE {
                    let e = GetLastError();
                    return if e == ERROR_NOT_FOUND { Ok(None) } else { Err(CredError::Os(e)) };
                }
                let c = &*p;
                let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec();
                CredFree(p as *const _);
                String::from_utf8(bytes).map(|s| Some(Secret::new(s))).map_err(|_| CredError::Invalid)
            }
        }
        fn set(&self, account: &str, secret: &Secret) -> Result<(), CredError> {
            let mut t = target(account);
            let mut user = wide(account);
            let blob = secret.expose().as_bytes();
            let mut cred: CREDENTIALW = unsafe { std::mem::zeroed() };
            cred.Type = CRED_TYPE_GENERIC;
            cred.TargetName = t.as_mut_ptr();
            cred.CredentialBlobSize = blob.len() as u32;
            cred.CredentialBlob = blob.as_ptr() as *mut u8;
            cred.Persist = CRED_PERSIST_LOCAL_MACHINE;
            cred.UserName = user.as_mut_ptr();
            unsafe { if CredWriteW(&cred, 0) == FALSE { return Err(CredError::Os(GetLastError())); } }
            Ok(())
        }
        fn delete(&self, account: &str) -> Result<(), CredError> {
            let t = target(account);
            unsafe {
                if CredDeleteW(t.as_ptr(), CRED_TYPE_GENERIC, 0) == FALSE {
                    let e = GetLastError();
                    if e != ERROR_NOT_FOUND { return Err(CredError::Os(e)); }
                }
            }
            Ok(())
        }
        fn backend(&self) -> &'static str { "Windows Credential Manager" }
        fn is_secure(&self) -> bool { true }
    }
}

/// Platform default store: Windows Credential Manager on Windows, otherwise an explicit "unavailable" store.
pub fn default_store() -> Box<dyn CredentialStore> {
    #[cfg(windows)]
    { Box::new(WindowsCredentialStore) }
    #[cfg(not(windows))]
    { Box::new(UnavailableStore) }
}

/// Non-Windows placeholder: refuses to store secrets instead of silently using plaintext.
pub struct UnavailableStore;
impl CredentialStore for UnavailableStore {
    fn get(&self, _: &str) -> Result<Option<Secret>, CredError> { Ok(None) }
    fn set(&self, _: &str, _: &Secret) -> Result<(), CredError> { Err(CredError::Unavailable) }
    fn delete(&self, _: &str) -> Result<(), CredError> { Ok(()) }
    fn backend(&self) -> &'static str { "Unavailable (Windows Credential Manager required)" }
    fn is_secure(&self) -> bool { false }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn secret_never_prints() {
        let s = Secret::new("ghp_topsecret");
        assert!(!format!("{s:?}{s}").contains("topsecret"));
    }
    #[test]
    fn memory_roundtrip() {
        let m = MemoryStore::default();
        assert!(m.get("a").unwrap().is_none());
        m.set("a", &Secret::new("x")).unwrap();
        assert_eq!(m.get("a").unwrap().unwrap().expose(), "x");
        m.delete("a").unwrap(); assert!(m.get("a").unwrap().is_none());
    }
    /// Runs only on Windows CI: real Credential Manager round trip.
    #[cfg(windows)]
    #[test]
    fn windows_credential_manager_roundtrip() {
        let s = WindowsCredentialStore;
        let acct = format!("test-{}", std::process::id());
        s.set(&acct, &Secret::new("sekret-value-123")).unwrap();
        assert_eq!(s.get(&acct).unwrap().unwrap().expose(), "sekret-value-123");
        s.set(&acct, &Secret::new("rotated")).unwrap();
        assert_eq!(s.get(&acct).unwrap().unwrap().expose(), "rotated");
        s.delete(&acct).unwrap();
        assert!(s.get(&acct).unwrap().is_none());
        s.delete(&acct).unwrap();
    }
}
