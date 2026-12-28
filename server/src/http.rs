//! From the network to a route and back. What each address does is in app.rs.
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::Response;
use include_dir::{Dir, include_dir};
use percent_encoding::percent_decode_str;
use serde_json::{Value, json};

use crate::app::{App, COOKIE, ROUTES, Route};
use crate::auth::{self, Need, User};
use crate::util::*;

static WEB: Dir = include_dir!("$CARGO_MANIFEST_DIR/../web/dist");

pub struct Request {
    pub user: Option<User>,
    /// What was sent as JSON, or null.
    pub body: Value,
    /// What was sent as a file.
    pub file: Vec<u8>,
    pub query: Row,
    params: Vec<(&'static str, String)>,
    pub token: String,
    pub from: From,
}
/// Where a request comes from.
#[derive(Clone)]
pub struct From {
    /// Through the Cloudflare tunnel, that is, from outside the shop.
    pub tunnel: bool,
    /// A browser on the host computer itself.
    pub here: bool,
    pub ip: String,
}
impl Request {
    pub fn me(&self) -> Res<&User> {
        self.user.as_ref().ok_or_else(|| fail("login_required").status(401))
    }
    pub fn param(&self, name: &str) -> &str {
        self.params.iter().find(|p| p.0 == name).map_or("", |p| &p.1)
    }
    pub fn id(&self) -> Res<i64> {
        self.param("id").parse().ok().filter(|n| *n > 0).ok_or_else(not_found)
    }
}

pub enum Content {
    Bytes(Vec<u8>),
    File(std::path::PathBuf),
}
pub struct Reply {
    pub mime: String,
    pub content: Content,
    pub headers: Vec<(&'static str, String)>,
}
impl Reply {
    pub fn new(mime: &str, bytes: Vec<u8>) -> Self {
        Reply { mime: mime.into(), content: Content::Bytes(bytes), headers: vec![] }
    }
    pub fn header(mut self, name: &'static str, value: String) -> Self {
        self.headers.push((name, value));
        self
    }
    pub fn download(self, name: &str) -> Self {
        self.header("Content-Disposition", format!("attachment; filename=\"{name}\""))
    }
}
impl std::convert::From<Value> for Reply {
    fn from(v: Value) -> Self {
        Reply::new("application/json; charset=utf-8", v.to_string().into_bytes())
    }
}

fn head<'a>(h: &'a HeaderMap, name: &str) -> &'a str {
    h.get(name).and_then(|v| v.to_str().ok()).unwrap_or("")
}
fn origin(ip: IpAddr, h: &HeaderMap) -> From {
    // cloudflared runs on this computer, so tunnel traffic also arrives from loopback; its headers tell the two apart.
    let local = ip.to_canonical().is_loopback();
    let tunnel = local && ["cf-connecting-ip", "cf-ray", "x-forwarded-for"].iter().any(|n| h.contains_key(*n));
    let host = head(h, "host");
    let name = host.rsplit_once(':').filter(|(_, p)| p.bytes().all(|b| b.is_ascii_digit())).map_or(host, |x| x.0);
    let outside = head(h, "cf-connecting-ip");
    From {
        tunnel,
        here: local && !tunnel && ["localhost", "127.0.0.1", "[::1]"].contains(&name),
        ip: if !tunnel { ip.to_canonical().to_string() } else if outside.is_empty() { "tunnel".into() } else { outside.into() },
    }
}
fn cookie(h: &HeaderMap) -> String {
    h.get_all(header::COOKIE).iter().filter_map(|c| c.to_str().ok()).flat_map(|c| c.split(';')).find_map(|c| c.trim().strip_prefix(COOKIE)?.strip_prefix('=')).unwrap_or("").to_string()
}
fn decode(s: &str) -> String {
    percent_decode_str(s).decode_utf8_lossy().into_owned()
}
fn query(q: &str) -> Row {
    q.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').unwrap_or((p, ""))).map(|(k, v)| (decode(&k.replace('+', " ")), decode(&v.replace('+', " ")).into())).collect()
}

fn find(method: &Method, path: &str) -> Option<(&'static Route, Vec<(&'static str, String)>)> {
    let parts: Vec<&str> = path.split('/').collect();
    let fits = |r: &&'static Route| {
        let want: Vec<&'static str> = r.path.split('/').collect();
        r.method == method.as_str() && want.len() == parts.len() && want.iter().zip(&parts).all(|(w, p)| if w.starts_with(':') { !p.is_empty() } else { w == p })
    };
    // Fixed addresses win over ones with a changing part.
    let r = ROUTES.iter().filter(fits).min_by_key(|r| r.path.matches(':').count())?;
    Some((r, r.path.split('/').zip(&parts).filter_map(|(w, p)| Some((w.strip_prefix(':')?, decode(p)))).collect()))
}

/// The built web pages. Unknown addresses without a file ending get the start page, which does its own routing.
fn page(path: &str) -> Res<Reply> {
    let name = decode(path.trim_start_matches('/'));
    let last = name.rsplit('/').next().unwrap_or("");
    let file = match WEB.get_file(&name) {
        Some(f) => f,
        None if path.starts_with("/api/") || last.contains('.') => return Err(not_found()),
        None => WEB.get_file("index.html").ok_or_else(not_found)?,
    };
    let mime = match file.path().extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "json" => "application/json; charset=utf-8",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    };
    // Files in assets have their content's fingerprint in the name, so they never change.
    let cache = if file.path().starts_with("assets") { "public, max-age=31536000, immutable" } else { "no-cache" };
    Ok(Reply::new(mime, file.contents().to_vec()).header("Cache-Control", cache.into()))
}

async fn answer(app: Arc<App>, ip: IpAddr, req: axum::extract::Request) -> Res<Reply> {
    let (parts, body) = req.into_parts();
    let (h, path) = (&parts.headers, parts.uri.path().to_string());
    let from = origin(ip, h);
    if from.tunnel && !app.remote.enabled() {
        return Err(fail("remote_disabled").status(403));
    }
    let method = if parts.method == Method::HEAD { Method::GET } else { parts.method.clone() };
    if method != Method::GET && h.contains_key(header::ORIGIN) {
        let o = head(h, "origin");
        if o.split_once("://").map(|x| x.1) != Some(head(h, "host")) {
            return Err(fail("bad_origin").status(403));
        }
    }
    let Some((route, params)) = find(&method, &path) else {
        return if method == Method::GET { page(&path) } else { Err(not_found()) };
    };
    // Who is asking is settled before anything they sent is read.
    let token = cookie(h);
    let (a, t) = (app.clone(), token.clone());
    let user = blocking(move || auth::user(&a.db(), &t)).await?;
    if !matches!(route.need, Need::Open) {
        let u = user.as_ref().ok_or_else(|| fail("login_required").status(401))?;
        if !u.allowed(route.need) {
            return Err(fail("forbidden").status(403));
        }
    }
    let too_large = || fail("file_too_large").status(413);
    if head(h, "content-length").parse::<usize>().is_ok_and(|n| n > route.limit) {
        return Err(too_large());
    }
    let data = to_bytes(body, route.limit).await.map_err(|_| too_large())?;
    let kind = head(h, "content-type").split(';').next().unwrap_or("").trim().to_lowercase();
    let mut r = Request { user, body: Value::Null, file: vec![], query: query(parts.uri.query().unwrap_or("")), params, token, from };
    match kind.as_str() {
        _ if data.is_empty() => {}
        "application/json" => r.body = serde_json::from_slice(&data).map_err(|_| fail("invalid_input"))?,
        "application/octet-stream" => r.file = data.into(),
        _ => return Err(fail("invalid_input").status(415)),
    }
    blocking(move || (route.run)(&app, &r)).await
}

/// Runs work that uses the database or the disk without holding up other connections.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    tokio::task::spawn_blocking(f).await.map_err(AppError::internal)?
}

async fn respond(app: Arc<App>, ip: IpAddr, req: axum::extract::Request) -> Response {
    let api = req.uri().path().starts_with("/api/");
    let (status, reply) = match answer(app, ip, req).await {
        Ok(r) => (200, r),
        Err(e) => {
            if e.status >= 500 {
                eprintln!("{}: {}", e.code, e.cause);
            }
            let body = if e.details.is_null() { json!({ "code": e.code }) } else { json!({ "code": e.code, "details": e.details }) };
            (e.status, body.into())
        }
    };
    let mut b = Response::builder().status(StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR))
        .header("X-Content-Type-Options", "nosniff").header("X-Frame-Options", "DENY").header("Referrer-Policy", "same-origin")
        .header("Content-Security-Policy", "default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; worker-src 'self' blob:; frame-ancestors 'none'")
        .header("Content-Type", reply.mime);
    if api && !reply.headers.iter().any(|h| h.0 == "Cache-Control") {
        b = b.header("Cache-Control", "no-store");
    }
    for (k, v) in reply.headers {
        b = b.header(k, v);
    }
    let body = match reply.content {
        Content::Bytes(v) => Body::from(v),
        Content::File(p) => match tokio::fs::File::open(p).await {
            Ok(f) => {
                if let Ok(m) = f.metadata().await {
                    b = b.header("Content-Length", m.len());
                }
                Body::from_stream(tokio_util::io::ReaderStream::with_capacity(f, 256 * 1024))
            }
            Err(_) => {
                b = b.status(404);
                Body::empty()
            }
        },
    };
    b.body(body).unwrap_or_else(|_| Response::builder().status(500).body(Body::empty()).expect("an empty answer"))
}

/// `ip` may replace the sender's address; only the tests do that.
pub async fn serve(app: Arc<App>, listener: tokio::net::TcpListener, ip: fn(&HeaderMap, IpAddr) -> IpAddr) -> std::io::Result<()> {
    let handler = move |req: axum::extract::Request| {
        let from = req.extensions().get::<ConnectInfo<SocketAddr>>().map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |c| c.0.ip());
        respond(app.clone(), ip(req.headers(), from), req)
    };
    axum::serve(listener, Router::new().fallback(handler).into_make_service_with_connect_info::<SocketAddr>()).await
}
