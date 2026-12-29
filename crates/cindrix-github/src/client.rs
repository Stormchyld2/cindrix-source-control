use crate::error::{GhError, Result};
use cindrix_credentials::Secret;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::io::Read;
use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct RateLimit { pub limit: Option<u64>, pub remaining: Option<u64>, pub reset: Option<u64> }

pub struct Client {
    pub api_base: String,
    pub upload_base: String,
    token: Option<Secret>,
    agent: ureq::Agent,
    pub user_agent: String,
}

pub struct Response { pub status: u16, pub headers: Vec<(String, String)>, pub body: Vec<u8> }
impl Response {
    pub fn header(&self, n: &str) -> Option<&str> { self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| v.as_str()) }
    pub fn rate_limit(&self) -> RateLimit {
        let g = |n: &str| self.header(n).and_then(|v| v.parse().ok());
        RateLimit { limit: g("x-ratelimit-limit"), remaining: g("x-ratelimit-remaining"), reset: g("x-ratelimit-reset") }
    }
    pub fn json<T: DeserializeOwned>(&self) -> Result<T> {
        serde_json::from_slice(&self.body).map_err(|e| GhError::Http { status: self.status, message: format!("unreadable response: {e}") })
    }
    pub fn next_link(&self) -> Option<String> {
        self.header("link")?.split(',').find_map(|p| {
            let (u, rel) = p.split_once(';')?;
            rel.contains("rel=\"next\"").then(|| u.trim().trim_start_matches('<').trim_end_matches('>').to_string())
        })
    }
}

impl Client {
    pub fn new(token: Option<Secret>) -> Self {
        Self::with_base("https://api.github.com", "https://uploads.github.com", token)
    }
    pub fn with_base(api: &str, upload: &str, token: Option<Secret>) -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(60)))
            .build()
            .into();
        Client { api_base: api.trim_end_matches('/').into(), upload_base: upload.trim_end_matches('/').into(), token, agent, user_agent: "cindrix-source-control".into() }
    }
    pub fn has_token(&self) -> bool { self.token.is_some() }

    fn url(&self, path: &str) -> String {
        if path.starts_with("http://") || path.starts_with("https://") { path.to_string() } else { format!("{}{}", self.api_base, path) }
    }

    /// Core request. `auth` is attached only when the URL is on the configured API/upload host.
    pub fn request(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Response> {
        let url = self.url(path);
        let trusted = url.starts_with(&self.api_base) || url.starts_with(&self.upload_base);
        self.raw(method, &url, body, None, trusted)
    }

    pub fn raw(&self, method: &str, url: &str, json: Option<&Value>, bytes: Option<(&str, &[u8])>, with_auth: bool) -> Result<Response> {
        self.raw_accept(method, url, json, bytes, with_auth, "application/vnd.github+json")
    }

    pub fn raw_accept(&self, method: &str, url: &str, json: Option<&Value>, bytes: Option<(&str, &[u8])>, with_auth: bool, accept: &str) -> Result<Response> {
        let mut req = ureq::http::Request::builder().method(method).uri(url)
            .header("User-Agent", &self.user_agent)
            .header("Accept", accept)
            .header("X-GitHub-Api-Version", "2022-11-28");
        if with_auth {
            if let Some(t) = &self.token { req = req.header("Authorization", format!("Bearer {}", t.expose())); }
        }
        let resp = if let Some(v) = json {
            let r = req.header("Content-Type", "application/json").body(serde_json::to_vec(v).unwrap()).map_err(|e| GhError::Invalid(e.to_string()))?;
            self.agent.run(r)
        } else if let Some((ct, b)) = bytes {
            let r = req.header("Content-Type", ct).body(b.to_vec()).map_err(|e| GhError::Invalid(e.to_string()))?;
            self.agent.run(r)
        } else {
            let r = req.body(Vec::<u8>::new()).map_err(|e| GhError::Invalid(e.to_string()))?;
            self.agent.run(r)
        }.map_err(|e| GhError::Offline(crate::client::scrub(&e.to_string())))?;
        let status = resp.status().as_u16();
        let headers = resp.headers().iter().map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string())).collect();
        let mut body = Vec::new();
        resp.into_body().into_reader().take(256 * 1024 * 1024).read_to_end(&mut body).map_err(|e| GhError::Offline(e.to_string()))?;
        let r = Response { status, headers, body };
        check(&r)?;
        Ok(r)
    }

    pub fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T> { self.request("GET", path, None)?.json() }
    pub fn send_json<T: DeserializeOwned>(&self, method: &str, path: &str, body: &Value) -> Result<T> { self.request(method, path, Some(body))?.json() }

    /// Follow a redirect target WITHOUT credentials (log/artifact archives live on storage hosts).
    pub fn get_following_redirect(&self, path: &str) -> Result<Vec<u8>> { self.get_following_redirect_accept(path, "application/vnd.github+json") }

    pub fn get_following_redirect_accept(&self, path: &str, accept: &str) -> Result<Vec<u8>> {
        let url = self.url(path);
        let first = self.raw_no_check("GET", &url, true, accept)?;
        if (300..400).contains(&first.status) {
            let loc = first.header("location").ok_or_else(|| GhError::Http { status: first.status, message: "redirect without location".into() })?.to_string();
            let loopback_test = self.api_base.starts_with("http://127.0.0.1") && loc.starts_with("http://127.0.0.1");
            if !loc.starts_with("https://") && !loopback_test { return Err(GhError::Invalid("refusing non-HTTPS redirect".into())); }
            let second = self.raw_no_check("GET", &loc, false, accept)?;
            check(&second)?;
            return Ok(second.body);
        }
        check(&first)?;
        Ok(first.body)
    }

    fn raw_no_check(&self, method: &str, url: &str, with_auth: bool, accept: &str) -> Result<Response> {
        let mut req = ureq::http::Request::builder().method(method).uri(url).header("User-Agent", &self.user_agent).header("Accept", accept).header("X-GitHub-Api-Version", "2022-11-28");
        if with_auth { if let Some(t) = &self.token { req = req.header("Authorization", format!("Bearer {}", t.expose())); } }
        let resp = self.agent.run(req.body(Vec::<u8>::new()).map_err(|e| GhError::Invalid(e.to_string()))?).map_err(|e| GhError::Offline(scrub(&e.to_string())))?;
        let status = resp.status().as_u16();
        let headers = resp.headers().iter().map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string())).collect();
        let mut body = Vec::new();
        resp.into_body().into_reader().take(1024 * 1024 * 1024).read_to_end(&mut body).map_err(|e| GhError::Offline(e.to_string()))?;
        Ok(Response { status, headers, body })
    }

    /// Fetch all pages following `Link: rel="next"` (bounded). `extract` pulls the array out of each page body.
    pub fn paginate<T: DeserializeOwned>(&self, first: &str, max_pages: usize, extract: impl Fn(Value) -> Value) -> Result<Vec<T>> {
        let mut out = vec![];
        let mut next = Some(first.to_string());
        let mut n = 0;
        while let Some(u) = next.take() {
            if n >= max_pages { break; }
            let r = self.request("GET", &u, None)?;
            let v: Value = r.json()?;
            let arr = extract(v);
            let items: Vec<T> = serde_json::from_value(arr).map_err(|e| GhError::Http { status: r.status, message: format!("unexpected shape: {e}") })?;
            out.extend(items);
            next = r.next_link().filter(|l| l.starts_with(&self.api_base));
            n += 1;
        }
        Ok(out)
    }
}

pub(crate) fn scrub(s: &str) -> String {
    // Network error text can include URLs; never include credentials.
    let mut o = s.to_string();
    if let Some(i) = o.find("Bearer ") { o.truncate(i); }
    o
}

fn msg(r: &Response) -> String {
    let v = serde_json::from_slice::<Value>(&r.body).ok();
    let Some(v) = v else { return String::from_utf8_lossy(&r.body).chars().take(200).collect() };
    let mut out = v.get("message").and_then(|m| m.as_str()).unwrap_or("").to_string();
    // GitHub explains validation failures in `errors[]` (resource/field/code/message): surface them instead of the bare "Validation Failed".
    if let Some(errs) = v.get("errors").and_then(|e| e.as_array()) {
        let parts: Vec<String> = errs.iter().filter_map(|e| {
            if let Some(s) = e.as_str() { return Some(s.to_string()); }
            let field = e.get("field").and_then(|x| x.as_str()); let code = e.get("code").and_then(|x| x.as_str());
            let m = e.get("message").and_then(|x| x.as_str());
            let what = match (field, code) { (Some(f), Some(c)) => Some(format!("{f}: {}", explain_code(c))), (None, Some(c)) => Some(explain_code(c)), _ => None };
            match (what, m) { (Some(w), Some(m)) => Some(format!("{w} ({m})")), (Some(w), None) => Some(w), (None, Some(m)) => Some(m.to_string()), _ => None }
        }).collect();
        if !parts.is_empty() { out = format!("{out}: {}", parts.join("; ")); }
    }
    if out.is_empty() { String::from_utf8_lossy(&r.body).chars().take(200).collect() } else { out }
}
fn explain_code(c: &str) -> String {
    match c { "invalid" => "the value is not valid".into(), "missing" => "is missing".into(), "missing_field" => "is required".into(), "already_exists" => "already exists".into(), "custom" => "was rejected".into(), o => o.replace('_', " ") }
}

fn check(r: &Response) -> Result<()> {
    match r.status {
        200..=299 => Ok(()),
        401 => Err(GhError::Unauthorized),
        403 | 429 => {
            let rl = r.rate_limit();
            if rl.remaining == Some(0) || r.status == 429 || msg(r).to_ascii_lowercase().contains("rate limit") {
                return Err(GhError::RateLimited { reset: rl.reset.unwrap_or(0) });
            }
            let needed = r.header("x-accepted-github-permissions").map(|p| format!(" (needs: {p})")).unwrap_or_default();
            Err(GhError::Forbidden(format!("{}{}", msg(r), needed)))
        }
        404 => Err(GhError::NotFound(msg(r))),
        422 => Err(GhError::Validation(msg(r))),
        s => Err(GhError::Http { status: s, message: msg(r) }),
    }
}
