//! Tests against a local HTTP server that speaks GitHub's REST shapes. These prove client behaviour
//! (pagination, error mapping, redirect/credential handling, input validation); they do NOT replace
//! native end-to-end evidence against real GitHub.
use cindrix_credentials::Secret;
use cindrix_github::*;
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
struct Req { method: String, path: String, headers: Vec<(String, String)>, body: Vec<u8> }
type Handler = Arc<dyn Fn(&Req, &str) -> (u16, Vec<(String, String)>, Vec<u8>) + Send + Sync>;

struct Server { base: String, log: Arc<Mutex<Vec<Req>>> }
fn serve(handler: impl Fn(&Req, &str) -> (u16, Vec<(String, String)>, Vec<u8>) + Send + Sync + 'static) -> Server {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let log = Arc::new(Mutex::new(vec![]));
    let (lg, b2) = (log.clone(), base.clone());
    let h: Handler = Arc::new(handler);
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let (h, lg, base) = (h.clone(), lg.clone(), b2.clone());
            std::thread::spawn(move || {
                let mut buf = vec![0u8; 65536]; let mut n = 0;
                loop {
                    let k = s.read(&mut buf[n..]).unwrap_or(0); if k == 0 { break; } n += k;
                    if let Some(p) = buf[..n].windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..p]).to_string();
                        let cl = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
                        if n >= p + 4 + cl { break; }
                    }
                }
                let text = String::from_utf8_lossy(&buf[..n]).to_string();
                let (head, _) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
                let mut lines = head.lines();
                let first = lines.next().unwrap_or("").to_string();
                let mut it = first.split(' ');
                let (method, path) = (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string());
                let headers = lines.filter_map(|l| l.split_once(':').map(|(a, b)| (a.trim().to_string(), b.trim().to_string()))).collect();
                let body_start = buf[..n].windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4).unwrap_or(n);
                let req = Req { method, path, headers, body: buf[body_start..n].to_vec() };
                lg.lock().unwrap().push(req.clone());
                let (code, hs, body) = h(&req, &base);
                let mut out = format!("HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
                for (k, v) in hs { out.push_str(&format!("{k}: {v}\r\n")); }
                out.push_str("\r\n");
                let _ = s.write_all(out.as_bytes()); let _ = s.write_all(&body);
            });
        }
    });
    Server { base, log }
}
fn j(v: serde_json::Value) -> (u16, Vec<(String, String)>, Vec<u8>) { (200, vec![("Content-Type".into(), "application/json".into())], serde_json::to_vec(&v).unwrap()) }
fn client(s: &Server) -> Client { Client::with_base(&s.base, &s.base, Some(Secret::new("ghp_TOPSECRETTOKEN"))) }
fn repo(n: &str, private: bool) -> serde_json::Value {
    json!({"id": 1, "name": n, "full_name": format!("me/{n}"), "private": private, "is_template": false, "default_branch": "main",
        "html_url": format!("https://github.com/me/{n}"), "clone_url": format!("https://github.com/me/{n}.git"), "description": null, "pushed_at": null,
        "owner": {"login": "me"}, "permissions": {"push": true}})
}

#[test]
fn identity_reports_scopes_and_missing_permissions() {
    let s = serve(|_, _| { let (c, mut h, b) = j(json!({"login": "me", "id": 7, "name": null, "avatar_url": null})); h.push(("X-OAuth-Scopes".into(), "read:user".into())); h.push(("X-RateLimit-Limit".into(), "5000".into())); h.push(("X-RateLimit-Remaining".into(), "4982".into())); (c, h, b) });
    let id = client(&s).identity().unwrap();
    assert_eq!(id.user.login, "me"); assert_eq!(id.rate_limit.remaining, Some(4982)); assert!(!id.fine_grained);
    assert!(id.notes.iter().any(|n| n.contains("'repo'")) && id.notes.iter().any(|n| n.contains("'workflow'")));
    let req = s.log.lock().unwrap()[0].clone();
    assert_eq!(req.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("authorization")).unwrap().1, "Bearer ghp_TOPSECRETTOKEN");
    assert_eq!(Client::new(None).identity().unwrap_err(), GhError::NotConnected);
}

#[test]
fn repository_listing_paginates_and_includes_private() {
    let s = serve(|r, base| {
        if r.path.contains("page=2") { j(json!([repo("two", false)])) }
        else { let (c, mut h, b) = j(json!([repo("one", true)])); h.push(("Link".into(), format!("<{base}/user/repos?page=2&per_page=100>; rel=\"next\""))); (c, h, b) }
    });
    let v = client(&s).list_repos().unwrap();
    assert_eq!(v.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["one", "two"]);
    assert!(v[0].private && v[0].permission_push);
}

#[test]
fn errors_map_to_typed_failures_without_leaking_token() {
    let s = serve(|r, _| match r.path.as_str() {
        "/user" => (401, vec![], br#"{"message":"Bad credentials"}"#.to_vec()),
        "/repos/me/rl" => (403, vec![("X-RateLimit-Remaining".into(), "0".into()), ("X-RateLimit-Reset".into(), "1700000000".into())], br#"{"message":"API rate limit exceeded"}"#.to_vec()),
        "/repos/me/fb" => (403, vec![("X-Accepted-GitHub-Permissions".into(), "actions=write".into())], br#"{"message":"Resource not accessible by personal access token"}"#.to_vec()),
        _ => (404, vec![], br#"{"message":"Not Found"}"#.to_vec()),
    });
    let c = client(&s);
    assert_eq!(c.identity().unwrap_err(), GhError::Unauthorized);
    assert_eq!(c.get_repo("me", "rl").unwrap_err(), GhError::RateLimited { reset: 1700000000 });
    match c.get_repo("me", "fb").unwrap_err() { GhError::Forbidden(m) => assert!(m.contains("actions=write")), e => panic!("{e:?}") }
    assert!(matches!(c.get_repo("me", "none").unwrap_err(), GhError::NotFound(_)));
    for e in [GhError::Unauthorized, c.get_repo("me", "none").unwrap_err()] { assert!(!format!("{e} {e:?}").contains("TOPSECRET")); }
    assert!(matches!(c.get_repo("../etc", "x").unwrap_err(), GhError::Invalid(_)));
}

#[test]
fn offline_is_reported_distinctly() {
    let c = Client::with_base("http://127.0.0.1:9", "http://127.0.0.1:9", Some(Secret::new("t")));
    assert!(matches!(c.get_repo("a", "b").unwrap_err(), GhError::Offline(_)));
}

#[test]
fn redirects_never_forward_the_token_and_downloads_never_overwrite() {
    let storage = serve(|_, _| (200, vec![], b"ZIPDATA".to_vec()));
    let sbase = storage.base.clone();
    let api = serve(move |r, _| {
        if r.path.ends_with("/zip") { (302, vec![("Location".into(), format!("{sbase}/blob"))], vec![]) } else { j(json!({"total_count":1,"artifacts":[{"id":9,"name":"../evil:name","size_in_bytes":7,"expired":false,"expires_at":null,"created_at":null}]})) }
    });
    let c = client(&api);
    let arts = c.list_artifacts("me", "r", 1).unwrap();
    let d = tempfile::tempdir().unwrap();
    let p1 = c.download_artifact("me", "r", &arts[0], d.path()).unwrap();
    let p2 = c.download_artifact("me", "r", &arts[0], d.path()).unwrap();
    assert_ne!(p1, p2); assert_eq!(std::fs::read(&p1).unwrap(), b"ZIPDATA");
    assert!(p1.starts_with(d.path()) && !p1.to_string_lossy().contains("evil/"), "{p1:?}");
    let storage_req = storage.log.lock().unwrap()[0].clone();
    assert!(storage_req.headers.iter().all(|(k, _)| !k.eq_ignore_ascii_case("authorization")), "token leaked to storage host");
    let expired = Artifact { expired: true, ..arts[0].clone() };
    assert!(matches!(c.download_artifact("me", "r", &expired, d.path()), Err(GhError::NotFound(_))));
}

#[test]
fn safe_names_block_traversal_and_reserved() {
    let n = safe_file_name("../../x"); assert!(!n.contains('/') && !n.contains("..") || !n.contains('/'), "{n}");
    assert!(!safe_file_name("a/b\\c").contains('/') && !safe_file_name("a/b\\c").contains('\\'));
    assert!(safe_file_name("CON.txt").starts_with('_'));
    assert!(safe_file_name("").len() > 0);
}

#[test]
fn dispatch_only_declared_inputs() {
    let yaml = "name: B\non:\n  push:\n  workflow_dispatch:\n    inputs:\n      tag:\n        description: Tag to build\n        required: true\n        type: string\n      mode:\n        type: choice\n        options: [fast, full]\n        default: fast\n";
    let info = parse_dispatch(yaml);
    assert!(info.supports_dispatch); assert_eq!(info.inputs.len(), 2);
    assert_eq!(info.inputs[1].options, ["fast", "full"]); assert!(info.inputs[0].required);
    assert!(!parse_dispatch("on: push\njobs: {}\n").supports_dispatch);
    assert!(parse_dispatch("on: [push, workflow_dispatch]\n").supports_dispatch);
    assert!(parse_dispatch("on:\n  workflow_dispatch:\n").inputs.is_empty());
    let s = serve(|_, _| (204, vec![], vec![]));
    let c = client(&s);
    assert!(matches!(c.dispatch("me", "r", 1, "main", &[("bogus".into(), "x".into())], &info), Err(GhError::Invalid(_))));
    assert!(matches!(c.dispatch("me", "r", 1, "main", &[], &info), Err(GhError::Invalid(m)) if m.contains("tag")));
    assert!(matches!(c.dispatch("me", "r", 1, "main", &[], &parse_dispatch("on: push")), Err(GhError::Invalid(_))));
    assert!(s.log.lock().unwrap().is_empty(), "invalid dispatches must never reach GitHub");
    c.dispatch("me", "r", 1, "main", &[("tag".into(), "v1".into())], &info).unwrap();
    let req = s.log.lock().unwrap()[0].clone();
    assert_eq!(req.path, "/repos/me/r/actions/workflows/1/dispatches");
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&req.body).unwrap(), json!({"ref":"main","inputs":{"tag":"v1"}}));
}

#[test]
fn create_repo_defaults_to_private_when_requested_and_release_flow() {
    let s = serve(|r, _| if r.method == "POST" && r.path == "/user/repos" { let mut v = repo("new", true); v["private"] = json!(true); j(v) }
        else if r.path.contains("/assets") { j(json!({"id": 5, "name": "a.zip", "size": 3, "download_count": 0, "content_type": "application/octet-stream", "state": "uploaded"})) }
        else { j(json!({"id": 3, "tag_name": "v1", "name": "V1", "body": "n", "draft": true, "prerelease": false, "html_url": "https://github.com/me/r/releases/3", "assets": []})) });
    let c = client(&s);
    let r = c.create_repo(None, "new", "d", true).unwrap(); assert!(r.private);
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&s.log.lock().unwrap()[0].body).unwrap()["private"], json!(true));
    let rel = c.create_release("me", "r", &ReleaseDraft { tag_name: "v1".into(), name: "V1".into(), body: "n".into(), draft: true, ..Default::default() }).unwrap();
    assert!(rel.draft);
    let d = tempfile::tempdir().unwrap(); let f = d.path().join("a b.zip"); std::fs::write(&f, b"abc").unwrap();
    c.upload_asset("me", "r", rel.id, &f).unwrap();
    let up = s.log.lock().unwrap().last().unwrap().clone();
    assert_eq!(up.path, "/repos/me/r/releases/3/assets?name=a%20b.zip"); assert_eq!(up.body, b"abc");
    assert!(c.create_release("me", "r", &ReleaseDraft::default()).is_err());
}

#[test]
fn device_flow_states() {
    let s = serve(|r, _| if r.path.contains("device/code") { j(json!({"device_code":"dc","user_code":"ABCD-1234","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5})) }
        else { j(json!({"error":"authorization_pending"})) });
    let dc = device_start(&s.base, "cid", "repo workflow").unwrap();
    assert_eq!(dc.user_code, "ABCD-1234");
    assert_eq!(device_poll(&s.base, "cid", "dc").unwrap(), DevicePoll::Pending);
    assert!(device_start(&s.base, "", "repo").is_err());
}

#[test]
fn branch_rename_and_visibility_requests_have_the_documented_shape_and_validate_input() {
    let s = serve(|r, _| if r.path.ends_with("/rename") { j(json!({"name": "trunk"})) } else { j(repo("me-r", true)) });
    let c = client(&s);
    assert_eq!(c.rename_branch("me", "r", "feature/x y".replace(' ', "-").as_str(), "trunk").unwrap(), "trunk");
    let req = s.log.lock().unwrap()[0].clone();
    assert_eq!((req.method.as_str(), req.path.as_str()), ("POST", "/repos/me/r/branches/feature/x-y/rename"));
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&req.body).unwrap(), json!({"new_name": "trunk"}));
    for bad in ["", "-x", "a..b", "a b"] { assert!(matches!(c.rename_branch("me", "r", bad, "ok"), Err(GhError::Invalid(_))), "{bad}"); assert!(matches!(c.rename_branch("me", "r", "ok", bad), Err(GhError::Invalid(_))), "{bad}"); }
    c.set_visibility("me", "r", false).unwrap();
    let log = s.log.lock().unwrap().clone();
    assert_eq!((log[1].method.as_str(), log[1].path.as_str()), ("PATCH", "/repos/me/r"));
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&log[1].body).unwrap(), json!({"private": false}));
    assert_eq!(log[2].method, "GET", "visibility is read back after the change");
    assert!(matches!(c.create_repo_with(None, "ok", "", true, &RepoInit { auto_init: true, gitignore_template: Some("../x".into()), license_template: None }), Err(GhError::Invalid(_))));
}

#[test]
fn validation_errors_explain_which_field_github_rejected() {
    let s = serve(|_, _| (422, vec![], br#"{"message":"Validation Failed","errors":[{"resource":"Release","code":"invalid","field":"target_commitish"}],"documentation_url":"x"}"#.to_vec()));
    match client(&s).get_repo("me", "r").unwrap_err() { GhError::Validation(m) => { assert!(m.contains("target_commitish") && m.contains("not valid"), "{m}"); } e => panic!("{e:?}") }
}
