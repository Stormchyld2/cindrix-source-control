//! Development / end-to-end bridge: exposes the same `Service` over loopback HTTP so the real UI can be driven
//! in a plain browser against real repositories (Playwright). Binds 127.0.0.1 only and requires a bearer token.
//! Not part of the shipped application.
use cindrix_core::{Service, ServiceConfig};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;

fn main() {
    let data = PathBuf::from(std::env::args().nth(1).expect("usage: sc-devserver <data-dir> [port] [token]"));
    let port: u16 = std::env::args().nth(2).and_then(|p| p.parse().ok()).unwrap_or(7071);
    let token = std::env::args().nth(3).unwrap_or_else(|| "dev".into());
    let svc = Arc::new(Service::new(ServiceConfig {
        data_dir: data, askpass_exe: std::env::current_exe().unwrap(), creds: Box::new(cindrix_credentials::MemoryStore::default()),
        github_base: std::env::var("SC_GITHUB_BASE").ok().map(|b| (b.clone(), b)), app_version: "dev".into() }));
    let l = TcpListener::bind(("127.0.0.1", port)).expect("bind");
    eprintln!("sc-devserver listening on 127.0.0.1:{port}");
    for s in l.incoming().flatten() {
        let svc = svc.clone(); let token = token.clone();
        std::thread::spawn(move || handle(s, &svc, &token));
    }
}

fn handle(mut s: std::net::TcpStream, svc: &Service, token: &str) {
    let mut buf = Vec::new(); let mut tmp = [0u8; 8192];
    let (head_end, len) = loop {
        let n = s.read(&mut tmp).unwrap_or(0); if n == 0 { return; } buf.extend_from_slice(&tmp[..n]);
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..p]).to_ascii_lowercase();
            let cl = head.lines().find_map(|l| l.strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
            if buf.len() >= p + 4 + cl { break (p + 4, cl); }
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let first = head.lines().next().unwrap_or("").to_string();
    let path = first.split(' ').nth(1).unwrap_or("/").to_string();
    let method = first.split(' ').next().unwrap_or("").to_string();
    let cors = "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: content-type, authorization\r\nAccess-Control-Allow-Methods: POST, OPTIONS\r\n";
    if method == "OPTIONS" { let _ = s.write_all(format!("HTTP/1.1 204 No Content\r\n{cors}Content-Length: 0\r\n\r\n").as_bytes()); return; }
    let authed = head.lines().any(|l| l.to_ascii_lowercase().starts_with("authorization:") && l.trim().ends_with(&format!("Bearer {token}")));
    let (code, body) = if !authed { (401, "{\"kind\":\"unauthorized\",\"message\":\"bad token\"}".to_string()) } else {
        let req: serde_json::Value = serde_json::from_slice(&buf[head_end..head_end + len]).unwrap_or_default();
        let op = path.trim_start_matches("/call/").to_string();
        let op_id = req.get("op_id").and_then(|v| v.as_str()).map(String::from);
        if op == "cancel" { if let Some(i) = &op_id { svc.cancel(i); } (200, "{}".into()) } else {
            match svc.call(&op, req.get("args").cloned().unwrap_or_default(), op_id.as_deref()) {
                Ok(v) => (200, v.to_string()), Err(e) => (400, serde_json::to_string(&e).unwrap()) }
        }
    };
    let _ = s.write_all(format!("HTTP/1.1 {code} X\r\n{cors}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
}
