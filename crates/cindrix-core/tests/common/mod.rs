#![allow(dead_code)]
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub struct Req { pub method: String, pub path: String, pub headers: Vec<(String, String)>, pub body: Vec<u8> }
pub type Handler = Arc<dyn Fn(&Req, &str) -> (u16, Vec<(String, String)>, Vec<u8>) + Send + Sync>;

pub struct Server { pub base: String, pub log: Arc<Mutex<Vec<Req>>> }
pub fn serve(handler: impl Fn(&Req, &str) -> (u16, Vec<(String, String)>, Vec<u8>) + Send + Sync + 'static) -> Server {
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
pub fn j(v: serde_json::Value) -> (u16, Vec<(String, String)>, Vec<u8>) { (200, vec![("Content-Type".into(), "application/json".into())], serde_json::to_vec(&v).unwrap()) }
