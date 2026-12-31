//! Remote repository browsing (directive §11.3): read-only listing and file viewing through GitHub's contents API shapes
//! (local mock). Proves request shape, input validation, text/binary/too-large handling and that nothing is cloned or written.
mod common;
use base64::Engine;
use cindrix_core::*;
use cindrix_credentials::MemoryStore;
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[test]
fn remote_browse_lists_folders_first_and_shows_text_but_not_binary_or_huge_files() {
    let d = tempfile::tempdir().unwrap(); let log = Arc::new(Mutex::new(Vec::<String>::new())); let l2 = log.clone();
    let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    let (text, bin) = (b64("# Title\nhello\n".as_bytes()), b64(&[0u8, 1, 2, 3]));
    let srv = common::serve(move |r, _| {
        l2.lock().unwrap().push(format!("{} {}", r.method, r.path));
        match r.path.as_str() {
            "/user" => common::j(json!({"login":"me","id":1,"name":"Me","avatar_url":null})),
            p if p.starts_with("/repos/me/box/contents/?ref=main") || p.starts_with("/repos/me/box/contents?ref=main") => common::j(json!([
                {"name":"README.md","path":"README.md","type":"file","size":14}, {"name":"src","path":"src","type":"dir","size":0}, {"name":"Zed","path":"Zed","type":"dir","size":0}, {"name":"a.txt","path":"a.txt","type":"file","size":3}])),
            p if p.contains("/contents/README.md") => common::j(json!({"name":"README.md","path":"README.md","type":"file","size":14,"html_url":"https://github.com/me/box/blob/main/README.md","content":text,"encoding":"base64"})),
            p if p.contains("/contents/logo.png") => common::j(json!({"name":"logo.png","path":"logo.png","type":"file","size":4,"html_url":"https://github.com/me/box/blob/main/logo.png","content":bin,"encoding":"base64"})),
            p if p.contains("/contents/big.bin") => common::j(json!({"name":"big.bin","path":"big.bin","type":"file","size":5_000_000,"html_url":"https://github.com/me/box/blob/main/big.bin","content":"","encoding":"none"})),
            _ => (404, vec![], br#"{"message":"Not Found"}"#.to_vec()),
        }
    });
    let s = Service::new(ServiceConfig { data_dir: d.path().join("data"), askpass_exe: PathBuf::from("askpass"), creds: Box::new(MemoryStore::default()), github_base: Some((srv.base.clone(), srv.base.clone())), app_version: "t".into() });
    s.call("github.connect", json!({"token":"github_pat_x"}), None).unwrap();
    let c = |args: serde_json::Value| s.call("remote_repos.contents", args, None);
    let dir = c(json!({"owner":"me","name":"box","ref":"main","path":""})).unwrap();
    let names: Vec<_> = dir["entries"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(names, vec!["src", "Zed", "a.txt", "README.md"], "folders first, then files, each alphabetical ignoring case");
    let f = c(json!({"owner":"me","name":"box","ref":"main","path":"README.md"})).unwrap();
    assert_eq!(f["kind"], "file"); assert_eq!(f["text"], "# Title\nhello\n"); assert!(f["html_url"].as_str().unwrap().contains("github.com"));
    assert_eq!(c(json!({"owner":"me","name":"box","ref":"main","path":"logo.png"})).unwrap()["binary"], true);
    let big = c(json!({"owner":"me","name":"box","ref":"main","path":"big.bin"})).unwrap(); assert_eq!(big["too_large"], true); assert!(big.get("text").is_none());
    for bad in ["../secret", "a/../b", "/abs", "a\\b"] { assert!(c(json!({"owner":"me","name":"box","ref":"main","path":bad})).is_err(), "{bad} must be refused"); }
    assert!(c(json!({"owner":"me","name":"box","ref":"a..b","path":""})).is_err());
    assert!(log.lock().unwrap().iter().all(|l| l.starts_with("GET ")), "browsing only reads: {:?}", log.lock().unwrap());
    assert!(!d.path().join("data").join("repos").exists() || std::fs::read_dir(d.path().join("data").join("repos")).unwrap().count() == 0, "nothing is cloned");
}
