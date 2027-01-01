pub mod admin;
pub mod ai;
pub mod auth;
pub mod drive;
pub mod km;
pub mod seo;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        ConnectInfo, DefaultBodyLimit, Query, State,
    },
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    response::IntoResponse,
    routing::{delete, get, patch, post},
    Json, Router,
};
use futures_util::{SinkExt, StreamExt};
use rustflow_collab_protocol::{ClientMsg, DuelInfo, PeerInfo, ServerMsg};
use serde::Serialize;
use serde_json::json;
use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex as StdMutex,
    },
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, RwLock};
use tower_http::{
    compression::CompressionLayer,
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};

const DUEL_DURATION_MS: u64 = 5_000;
pub(crate) const MAX_ROOMS: usize = 1_024;
pub(crate) const MAX_CLIENTS_PER_ROOM: usize = 64;
const MAX_WS_MSG_BYTES: usize = 3 * 1024 * 1024;
const MAX_SNAPSHOT_BYTES: usize = 2 * 1024 * 1024;
const MAX_LOCKS_PER_ROOM: usize = 4_096;
const MAX_DUELS_PER_ROOM: usize = 4;
const MAX_DUEL_TAPS: u32 = 300;
const MAX_WS_PER_IP: usize = 32;
const MAX_WS_MSGS_PER_SEC: u32 = 120;
const SNAPSHOT_COOLDOWN: Duration = Duration::from_millis(500);
const WS_PING_INTERVAL: Duration = Duration::from_secs(30);
const WS_READ_TIMEOUT: Duration = Duration::from_secs(90);
const LOG_RING_CAP: usize = 500;
const LOG_MSG_MAX_CHARS: usize = 300;

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub static_dir: PathBuf,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 6129,
            static_dir: PathBuf::from("dist-wasm"),
        }
    }
}

pub(crate) struct ClientConn {
    pub(crate) seq: u64,
    pub(crate) info: PeerInfo,
    pub(crate) tx: mpsc::Sender<Arc<str>>,
}

pub(crate) struct ActiveDuel {
    info: DuelInfo,
    started_at: Instant,
}

#[derive(Default)]
pub(crate) struct RoomState {
    pub(crate) clients: HashMap<String, ClientConn>,
    pub(crate) snapshot: Option<String>,
    pub(crate) locks: HashMap<u64, String>,
    pub(crate) duels: HashMap<u64, ActiveDuel>,
}

impl RoomState {
    fn peer_list(&self) -> Vec<PeerInfo> {
        self.clients.values().map(|c| c.info.clone()).collect()
    }

    fn broadcast(&self, msg: &ServerMsg, exclude: Option<&str>) {
        if let Ok(text) = serde_json::to_string(msg) {
            let shared: Arc<str> = Arc::from(text);
            for (cid, conn) in &self.clients {
                if exclude.is_some_and(|ex| ex == cid) {
                    continue;
                }
                let _ = conn.tx.try_send(Arc::clone(&shared));
            }
        }
    }

    fn send_to(&self, client_id: &str, msg: &ServerMsg) {
        if let Some(conn) = self.clients.get(client_id) {
            if let Ok(text) = serde_json::to_string(msg) {
                let _ = conn.tx.try_send(Arc::from(text));
            }
        }
    }
}

struct IpWsGuard {
    state: Arc<AppState>,
    ip: IpAddr,
}

impl Drop for IpWsGuard {
    fn drop(&mut self) {
        if let Ok(mut map) = self.state.ws_per_ip.lock() {
            if let Some(cnt) = map.get_mut(&self.ip) {
                if *cnt <= 1 {
                    map.remove(&self.ip);
                } else {
                    *cnt -= 1;
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct LogEvent {
    pub ts: u64,
    pub level: &'static str,
    pub msg: String,
}

pub struct AppState {
    pub(crate) started_at: Instant,
    pub(crate) started_at_unix: u64,
    port: u16,
    next_client: AtomicU64,
    pub(crate) rooms: RwLock<HashMap<String, Arc<RwLock<RoomState>>>>,
    pub(crate) ws_per_ip: StdMutex<HashMap<IpAddr, usize>>,
    pub auth: auth::AuthStore,
    pub admin_emails: Vec<String>,
    pub admin_config: admin::AdminConfigStore,
    pub ai_tokens: ai::AiTokenStore,
    pub km: km::KmStore,
    pub http_requests_total: AtomicU64,
    pub http_errors_5xx: AtomicU64,
    pub ws_connections_total: AtomicU64,
    pub ws_rejected_total: AtomicU64,
    pub drive_saves_total: AtomicU64,
    pub drive_errors_total: AtomicU64,
    logs: StdMutex<VecDeque<LogEvent>>,
}

impl AppState {
    pub fn new(port: u16) -> Arc<Self> {
        let state = Arc::new(Self {
            started_at: Instant::now(),
            started_at_unix: auth::unix_now(),
            port,
            next_client: AtomicU64::new(1),
            rooms: RwLock::new(HashMap::new()),
            ws_per_ip: StdMutex::new(HashMap::new()),
            auth: auth::AuthStore::new(),
            admin_emails: admin::admin_emails_from_env(),
            admin_config: admin::AdminConfigStore::for_port(port),
            ai_tokens: ai::AiTokenStore::for_port(port),
            km: km::KmStore::for_port(port),
            http_requests_total: AtomicU64::new(0),
            http_errors_5xx: AtomicU64::new(0),
            ws_connections_total: AtomicU64::new(0),
            ws_rejected_total: AtomicU64::new(0),
            drive_saves_total: AtomicU64::new(0),
            drive_errors_total: AtomicU64::new(0),
            logs: StdMutex::new(VecDeque::with_capacity(LOG_RING_CAP)),
        });
        state.log_event(
            "info",
            format!("Server initialized (version {}, port {})", env!("CARGO_PKG_VERSION"), port),
        );
        state
    }

    pub fn is_admin_email(&self, email: &str) -> bool {
        let trimmed = email.trim();
        if trimmed.is_empty() {
            return false;
        }
        let lower = trimmed.to_ascii_lowercase();
        self.admin_emails.iter().any(|a| a == &lower)
    }

    pub fn log_event(&self, level: &'static str, msg: impl Into<String>) {
        let raw = msg.into();
        let truncated: String = raw.chars().take(LOG_MSG_MAX_CHARS).collect();
        let ev = LogEvent {
            ts: auth::unix_now(),
            level,
            msg: truncated,
        };
        if let Ok(mut buf) = self.logs.lock() {
            if buf.len() >= LOG_RING_CAP {
                buf.pop_front();
            }
            buf.push_back(ev);
        }
    }

    pub fn recent_logs(&self, max_events: usize) -> Vec<LogEvent> {
        let Ok(buf) = self.logs.lock() else {
            return Vec::new();
        };
        let skip = buf.len().saturating_sub(max_events);
        buf.iter().skip(skip).cloned().collect()
    }

    fn try_acquire_ip_ws(self: &Arc<Self>, ip: IpAddr) -> Option<IpWsGuard> {
        let mut map = self.ws_per_ip.lock().ok()?;
        let cnt = map.entry(ip).or_insert(0);
        if *cnt >= MAX_WS_PER_IP {
            return None;
        }
        *cnt += 1;
        Some(IpWsGuard {
            state: Arc::clone(self),
            ip,
        })
    }

    async fn get_or_create_room(&self, room_id: &str) -> Option<Arc<RwLock<RoomState>>> {
        {
            let guard = self.rooms.read().await;
            if let Some(room) = guard.get(room_id) {
                return Some(Arc::clone(room));
            }
        }
        let mut guard = self.rooms.write().await;
        if let Some(room) = guard.get(room_id) {
            return Some(Arc::clone(room));
        }
        if guard.len() >= MAX_ROOMS {
            return None;
        }
        let created = Arc::new(RwLock::new(RoomState::default()));
        guard.insert(room_id.to_string(), Arc::clone(&created));
        drop(guard);
        self.log_event("info", format!("Room created: {room_id}"));
        Some(created)
    }

    async fn cleanup_room_if_empty(&self, room_id: &str) {
        let mut guard = self.rooms.write().await;
        let should_remove = if let Some(room_arc) = guard.get(room_id) {
            let r = room_arc.read().await;
            r.clients.is_empty() && r.duels.is_empty()
        } else {
            false
        };
        if should_remove {
            guard.remove(room_id);
            drop(guard);
            self.log_event("info", format!("Room closed (empty): {room_id}"));
        }
    }
}

fn is_private_or_loopback(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || (v4.octets()[0] == 100 && (v4.octets()[1] & 0b1100_0000) == 64)
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_private_or_loopback(IpAddr::V4(v4));
            }
            v6.is_loopback()
                || v6.is_unspecified()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

fn trust_proxy_headers_env() -> bool {
    std::env::var("TRUST_PROXY_HEADERS")
        .ok()
        .is_some_and(|v| {
            let t = v.trim();
            t == "1" || t.eq_ignore_ascii_case("true")
        })
}

pub(crate) fn client_ip_with_trust(
    peer: Option<SocketAddr>,
    headers: &HeaderMap,
    trust_env: bool,
) -> IpAddr {
    let fallback = peer
        .map(|s| s.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    let peer_is_trusted = peer.is_some_and(|s| is_private_or_loopback(s.ip()));
    if !peer_is_trusted && !trust_env {
        return fallback;
    }

    if let Some(ip) = headers
        .get("cf-connecting-ip")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<IpAddr>().ok())
    {
        return ip;
    }

    let mut xff_ips: Vec<IpAddr> = Vec::new();
    for hdr in headers.get_all("x-forwarded-for") {
        let Ok(raw) = hdr.to_str() else {
            continue;
        };
        for part in raw.split(',') {
            if let Ok(ip) = part.trim().parse::<IpAddr>() {
                xff_ips.push(ip);
            }
        }
    }
    if let Some(&ip) = xff_ips.iter().rev().find(|&&ip| !is_private_or_loopback(ip)) {
        return ip;
    }

    if let Some(ip) = headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<IpAddr>().ok())
    {
        return ip;
    }

    fallback
}

pub fn client_ip(peer: Option<SocketAddr>, headers: &HeaderMap) -> IpAddr {
    client_ip_with_trust(peer, headers, trust_proxy_headers_env())
}

pub fn build_router(config: &ServerConfig) -> Router {
    let state = AppState::new(config.port);
    build_router_with_state(config, state)
}

pub fn build_router_with_state(config: &ServerConfig, state: Arc<AppState>) -> Router {
    let index_file = config.static_dir.join("index.html");
    let static_service = ServeDir::new(&config.static_dir).fallback(ServeFile::new(index_file));
    let is_https = state.auth.oauth.as_ref().is_some_and(|c| c.is_https());

    let router = Router::new()
        .route("/healthz", get(healthz))
        .route("/api/version", get(healthz))
        .route("/robots.txt", get(seo::robots_txt))
        .route("/sitemap.xml", get(seo::sitemap_xml))
        .route("/templates", get(seo::templates_index_page))
        .route("/templates/{slug}", get(seo::template_detail_page))
        .route("/km", get(km::km_index_page))
        .route("/km/{slug}", get(km::km_article_page))
        .route("/api/km/posts", get(km::list_posts).post(km::create_post))
        .route("/api/km/authors/{handle}", get(km::get_author_blog))
        .route(
            "/api/km/posts/{id}",
            get(km::get_post).put(km::update_post).delete(km::delete_post),
        )
        .route("/api/km/posts/{id}/clap", post(km::clap_post))
        .route("/api/config", get(admin::public_config))
        .route("/admin", get(admin::admin_page))
        .route("/api/admin/me", get(admin::admin_me))
        .route(
            "/api/admin/config",
            get(admin::admin_get_config).put(admin::admin_update_config),
        )
        .route("/api/admin/stats", get(admin::admin_stats))
        .route("/api/admin/system", get(admin::admin_system))
        .route("/api/admin/audit", get(admin::admin_audit))
        .route("/api/admin/broadcast", post(admin::admin_broadcast))
        .route("/api/admin/rooms", get(admin::admin_rooms))
        .route(
            "/api/admin/rooms/purge-empty",
            post(admin::admin_purge_empty_rooms),
        )
        .route("/api/admin/rooms/{room_id}/close", post(admin::admin_close_room))
        .route("/api/admin/sessions", get(admin::admin_sessions))
        .route(
            "/api/admin/sessions/revoke-others",
            post(admin::admin_revoke_other_sessions),
        )
        .route(
            "/api/admin/sessions/{id}/revoke",
            post(admin::admin_revoke_session),
        )
        .route("/api/admin/logs", get(admin::admin_logs))
        .route("/api/admin/security-posture", get(admin::admin_security_posture))
        .route("/api/admin/ai-tokens", get(admin::admin_ai_tokens))
        .route(
            "/api/admin/ai-tokens/{id}/revoke",
            post(admin::admin_revoke_ai_token),
        )
        .route("/api/admin/km-posts", get(admin::admin_km_posts))
        .route(
            "/api/admin/km-posts/{id}/moderate",
            post(admin::admin_moderate_km_post),
        )
        .route("/api/auth/google/login", get(auth::google_login))
        .route("/api/auth/google/callback", get(auth::google_callback))
        .route("/api/auth/me", get(auth::auth_me))
        .route("/api/auth/logout", post(auth::auth_logout))
        .route("/api/drive/list", get(drive::drive_list))
        .route("/api/drive/browse-folders", get(drive::drive_browse_folders))
        .route("/api/drive/root", post(drive::drive_set_root))
        .route("/api/drive/folders", post(drive::drive_create_folder))
        .route("/api/drive/diagrams", post(drive::drive_save_diagram))
        .route("/api/drive/diagrams/{id}", get(drive::drive_load_diagram))
        .route("/api/drive/items/{id}", patch(drive::drive_update_item))
        .route("/api/drive/items/{id}", delete(drive::drive_delete_item))
        .route("/api/ai/catalog", get(ai::ai_catalog))
        .route(
            "/api/ai/tokens",
            get(ai::ai_list_tokens).post(ai::ai_create_token),
        )
        .route("/api/ai/tokens/{id}", delete(ai::ai_revoke_token))
        .route(
            "/api/ai/rooms/{room_id}/scene",
            get(ai::ai_get_scene).delete(ai::ai_clear_scene),
        )
        .route("/api/ai/rooms/{room_id}/draw", post(ai::ai_draw_scene))
        .route("/api/ai/rooms/{room_id}/patch", post(ai::ai_patch_scene))
        .route("/api/mcp", post(ai::mcp_handler).options(ai::mcp_options))
        .route("/ws", get(ws_handler))
        .fallback_service(static_service)
        .with_state(Arc::clone(&state))
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024))
        .layer(axum::middleware::from_fn_with_state(
            Arc::clone(&state),
            csrf_and_origin_guard,
        ))
        .layer(axum::middleware::from_fn_with_state(
            Arc::clone(&state),
            http_metrics_middleware,
        ))
        .layer(axum::middleware::from_fn(static_cache_headers))
        .layer(axum::middleware::from_fn(frame_security_headers))
        .layer(CompressionLayer::new())
        .layer(SetResponseHeaderLayer::overriding(
            header::HeaderName::from_static("permissions-policy"),
            HeaderValue::from_static("camera=(), microphone=(), geolocation=(), payment=()"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ));

    if is_https {
        router.layer(SetResponseHeaderLayer::overriding(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=63072000; includeSubDomains"),
        ))
    } else {
        router
    }
}

fn parse_scheme_and_host(url: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = if let Some(r) = url.strip_prefix("https://") {
        ("https", r)
    } else if let Some(r) = url.strip_prefix("http://") {
        ("http", r)
    } else {
        return None;
    };
    let host = rest.split('/').next()?.trim();
    if host.is_empty() || host.contains('@') || host.contains(char::is_whitespace) {
        return None;
    }
    Some((scheme, host))
}

async fn csrf_and_origin_guard(
    State(state): State<Arc<AppState>>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let path = req.uri().path();
    let method = req.method();
    let is_mutating_api = path.starts_with("/api/")
        && path != "/api/mcp"
        && matches!(method, &Method::POST | &Method::PATCH | &Method::DELETE | &Method::PUT);
    let is_ws = path == "/ws";

    if is_mutating_api || is_ws {
        let headers = req.headers();
        let mut sfs_is_same_origin = false;
        if let Some(sfs_val) = headers.get("sec-fetch-site") {
            let Ok(sfs) = sfs_val.to_str() else {
                return (StatusCode::FORBIDDEN, "Malformed Sec-Fetch-Site header").into_response();
            };
            let sfs = sfs.trim();
            if sfs.eq_ignore_ascii_case("same-origin") {
                sfs_is_same_origin = true;
            } else if !sfs.eq_ignore_ascii_case("none") {
                return (StatusCode::FORBIDDEN, "Cross-site request blocked").into_response();
            }
        }

        let mut origin_verified = false;
        if let Some(origin_val) = headers.get(header::ORIGIN) {
            let Ok(origin_str) = origin_val.to_str() else {
                return (StatusCode::FORBIDDEN, "Malformed Origin header").into_response();
            };
            let Some((origin_scheme, origin_host)) = parse_scheme_and_host(origin_str.trim()) else {
                return (StatusCode::FORBIDDEN, "Invalid Origin header").into_response();
            };
            let configured_origin = if state.port != 0 {
                state
                    .auth
                    .oauth
                    .as_ref()
                    .and_then(|c| parse_scheme_and_host(&c.public_base_url))
            } else {
                None
            };
            if let Some((pub_scheme, pub_host)) = configured_origin {
                if !origin_scheme.eq_ignore_ascii_case(pub_scheme)
                    || !origin_host.eq_ignore_ascii_case(pub_host)
                {
                    return (StatusCode::FORBIDDEN, "Origin mismatch").into_response();
                }
            } else {
                let req_host = headers
                    .get(header::HOST)
                    .and_then(|v| v.to_str().ok())
                    .map(str::trim)
                    .unwrap_or("");
                if req_host.is_empty() || !origin_host.eq_ignore_ascii_case(req_host) {
                    return (StatusCode::FORBIDDEN, "Origin mismatch").into_response();
                }
            }
            origin_verified = true;
        }

        let has_cookie = headers.contains_key(header::COOKIE);
        let has_bearer = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| {
                let t = v.trim_start();
                t.len() > 7 && t[..7].eq_ignore_ascii_case("bearer ")
            });
        if has_cookie && !has_bearer && !origin_verified && !sfs_is_same_origin {
            return (StatusCode::FORBIDDEN, "Missing Origin or Sec-Fetch-Site header").into_response();
        }
    }
    next.run(req).await
}

async fn frame_security_headers(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let path = req.uri().path();
    let is_embed_view = path == "/"
        && req
            .uri()
            .query()
            .is_some_and(|q| q.split('&').any(|pair| pair == "embed=1"));
    let mut resp = next.run(req).await;
    if is_embed_view {
        resp.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self' data:; connect-src 'self' ws: wss:; object-src 'none'; base-uri 'self'; frame-ancestors *; form-action 'self'",
            ),
        );
        resp.headers_mut().remove(header::X_FRAME_OPTIONS);
    } else {
        resp.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self' data:; connect-src 'self' ws: wss:; object-src 'none'; base-uri 'self'; frame-ancestors 'self'; form-action 'self'",
            ),
        );
        resp.headers_mut()
            .insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("SAMEORIGIN"));
    }
    resp
}

async fn http_metrics_middleware(
    State(state): State<Arc<AppState>>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    state.http_requests_total.fetch_add(1, Ordering::Relaxed);
    let res = next.run(req).await;
    if res.status().is_server_error() {
        state.http_errors_5xx.fetch_add(1, Ordering::Relaxed);
    }
    res
}

async fn static_cache_headers(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let path = req.uri().path().to_string();
    let mut res = next.run(req).await;
    if path.starts_with("/api/") || path == "/healthz" || path == "/ws" || path == "/admin" {
        res.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        );
        return res;
    }
    if !res.headers().contains_key(header::CACHE_CONTROL) {
        let is_html = res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|ct| ct.to_ascii_lowercase().contains("text/html"));
        if is_html || path == "/sw.js" || path == "/manifest.webmanifest" {
            res.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("no-cache"),
            );
        } else if res.status() == StatusCode::OK && (path.ends_with(".wasm") || path.ends_with(".js")) {
            res.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
        } else if path == "/" || path.ends_with(".html") {
            res.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("no-cache"),
            );
        }
    }
    res
}

async fn healthz(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let body = json!({
        "status": "ok",
        "service": "bohat-drawio",
        "engine": "rust-axum",
        "version": env!("CARGO_PKG_VERSION"),
        "port": state.port,
        "uptimeSec": state.started_at.elapsed().as_secs(),
    });
    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(body),
    )
}

#[derive(serde::Deserialize)]
struct WsQuery {
    room: Option<String>,
}

pub(crate) fn validate_room_id(raw: Option<&str>) -> Option<String> {
    match raw {
        None | Some("") => Some("lobby".to_string()),
        Some(s) => {
            if !s.is_empty()
                && s.len() <= 48
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                Some(s.to_string())
            } else {
                None
            }
        }
    }
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    Query(query): Query<WsQuery>,
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    extensions: axum::http::Extensions,
) -> impl IntoResponse {
    let Some(room_id) = validate_room_id(query.room.as_deref()) else {
        return (StatusCode::BAD_REQUEST, "Invalid room ID").into_response();
    };
    let peer = extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0);
    let ip = client_ip(peer, &headers);
    let Some(ip_guard) = state.try_acquire_ip_ws(ip) else {
        state.ws_rejected_total.fetch_add(1, Ordering::Relaxed);
        state.log_event("warn", format!("WS rejected: IP cap reached for {ip}"));
        return (
            StatusCode::TOO_MANY_REQUESTS,
            "Too many WebSocket connections from this IP",
        )
            .into_response();
    };
    state.ws_connections_total.fetch_add(1, Ordering::Relaxed);
    ws.max_message_size(MAX_WS_MSG_BYTES)
        .max_frame_size(MAX_WS_MSG_BYTES)
        .on_upgrade(move |socket| handle_socket(socket, room_id, state, Some(ip_guard)))
        .into_response()
}

async fn handle_socket(
    socket: WebSocket,
    room_id: String,
    state: Arc<AppState>,
    _ip_guard: Option<IpWsGuard>,
) {
    let Some(room) = state.get_or_create_room(&room_id).await else {
        state.ws_rejected_total.fetch_add(1, Ordering::Relaxed);
        state.log_event("warn", format!("WS rejected: max rooms cap reached ({room_id})"));
        return;
    };
    let seq = state.next_client.fetch_add(1, Ordering::Relaxed);
    let client_id = format!("p{seq}");
    let palette = ["#3b82f6", "#ef4444", "#10b981", "#f59e0b", "#8b5cf6", "#ec4899"];
    let default_color = palette[(seq as usize) % palette.len()].to_string();

    let (mut ws_tx, mut ws_rx) = socket.split();
    let (tx, mut rx) = mpsc::channel::<Arc<str>>(32);

    {
        let mut r = room.write().await;
        if r.clients.len() >= MAX_CLIENTS_PER_ROOM {
            drop(r);
            state.ws_rejected_total.fetch_add(1, Ordering::Relaxed);
            state.log_event(
                "warn",
                format!("WS rejected: room '{room_id}' full ({MAX_CLIENTS_PER_ROOM} clients)"),
            );
            state.cleanup_room_if_empty(&room_id).await;
            return;
        }
        r.clients.insert(
            client_id.clone(),
            ClientConn {
                seq,
                info: PeerInfo {
                    id: client_id.clone(),
                    name: format!("Guest-{seq}"),
                    color: default_color,
                    cursor: None,
                },
                tx,
            },
        );
        let welcome = ServerMsg::Welcome {
            client_id: client_id.clone(),
            room_id: room_id.clone(),
            peers: r.peer_list(),
            locks: r.locks.clone(),
            snapshot: r.snapshot.clone(),
        };
        r.send_to(&client_id, &welcome);
        r.broadcast(&ServerMsg::Peers { peers: r.peer_list() }, Some(&client_id));
    }

    let write_task = tokio::spawn(async move {
        let mut ping_interval = tokio::time::interval(WS_PING_INTERVAL);
        ping_interval.tick().await;
        loop {
            tokio::select! {
                maybe_text = rx.recv() => {
                    let Some(text) = maybe_text else {
                        let _ = ws_tx.send(Message::Close(None)).await;
                        break;
                    };
                    if ws_tx.send(Message::Text(text.as_ref().into())).await.is_err() {
                        break;
                    }
                }
                _ = ping_interval.tick() => {
                    if ws_tx.send(Message::Ping(Vec::new().into())).await.is_err() {
                        break;
                    }
                }
            }
        }
    });

    let mut msg_window_start = Instant::now();
    let mut msg_window_count: u32 = 0;
    let mut last_snapshot_at: Option<Instant> = None;

    loop {
        let msg = match tokio::time::timeout(WS_READ_TIMEOUT, ws_rx.next()).await {
            Ok(Some(Ok(m))) => m,
            _ => break,
        };
        match msg {
            Message::Text(text) => {
                if msg_window_start.elapsed() >= Duration::from_secs(1) {
                    msg_window_start = Instant::now();
                    msg_window_count = 0;
                }
                msg_window_count = msg_window_count.saturating_add(1);
                if msg_window_count > MAX_WS_MSGS_PER_SEC {
                    break;
                }
                if text.len() > MAX_WS_MSG_BYTES {
                    if text.contains("\"snapshot\"") {
                        let r = room.read().await;
                        r.send_to(
                            &client_id,
                            &ServerMsg::Notice {
                                message: "Diagram snapshot is too large to sync (limit is 2 MiB). Save to Google Drive or reduce embedded images.".to_string(),
                            },
                        );
                    }
                    continue;
                }
                if text.len() > 4096
                    && !text.contains("\"snapshot\"")
                    && !(text.len() <= 65_536 && text.contains("\"sketch_live\""))
                {
                    continue;
                }
                if let Ok(parsed) = serde_json::from_str::<ClientMsg>(&text) {
                    if let ClientMsg::Snapshot { ref scene_json } = parsed {
                        if scene_json.len() > MAX_SNAPSHOT_BYTES {
                            let r = room.read().await;
                            r.send_to(
                                &client_id,
                                &ServerMsg::Notice {
                                    message: format!(
                                        "Diagram snapshot is too large to sync ({:.2} MiB; limit is 2 MiB). Save to Google Drive or reduce embedded images.",
                                        scene_json.len() as f64 / (1024.0 * 1024.0)
                                    ),
                                },
                            );
                            continue;
                        }
                    }
                    if !parsed.validate(MAX_SNAPSHOT_BYTES) {
                        continue;
                    }
                    if matches!(parsed, ClientMsg::Snapshot { .. }) {
                        if last_snapshot_at.is_some_and(|t| t.elapsed() < SNAPSHOT_COOLDOWN) {
                            continue;
                        }
                        last_snapshot_at = Some(Instant::now());
                    }
                    handle_client_msg(&state, &room_id, &room, &client_id, parsed).await;
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    {
        let mut r = room.write().await;
        r.clients.remove(&client_id);
        let mut locks_changed = false;
        r.locks.retain(|_, owner| {
            let keep = owner != &client_id;
            if !keep {
                locks_changed = true;
            }
            keep
        });

        let affected_duels: Vec<u64> = r
            .duels
            .iter()
            .filter(|(_, d)| {
                d.info.challenger_id == client_id || d.info.defender_id == client_id
            })
            .map(|(item_id, _)| *item_id)
            .collect();
        for item_id in affected_duels {
            if let Some(finished) = r.duels.remove(&item_id) {
                let d = finished.info;
                let (winner_id, winner_name) = if d.challenger_id == client_id {
                    (d.defender_id.clone(), d.defender_name.clone())
                } else {
                    (d.challenger_id.clone(), d.challenger_name.clone())
                };
                if r.clients.contains_key(&winner_id) {
                    r.locks.insert(item_id, winner_id.clone());
                    locks_changed = true;
                }
                r.broadcast(
                    &ServerMsg::DuelEnded {
                        item_id,
                        winner_id,
                        winner_name,
                        challenger_taps: d.challenger_taps,
                        defender_taps: d.defender_taps,
                    },
                    None,
                );
            }
        }

        r.broadcast(&ServerMsg::Peers { peers: r.peer_list() }, None);
        if locks_changed {
            r.broadcast(
                &ServerMsg::Locks {
                    locks: r.locks.clone(),
                },
                None,
            );
        }
    }
    state.cleanup_room_if_empty(&room_id).await;
    write_task.abort();
}

async fn handle_client_msg(
    state: &Arc<AppState>,
    room_id: &str,
    room: &Arc<RwLock<RoomState>>,
    client_id: &str,
    msg: ClientMsg,
) {
    match msg {
        ClientMsg::Join { name, color } => {
            let mut r = room.write().await;
            if let Some(c) = r.clients.get_mut(client_id) {
                let sanitized: String = name.chars().filter(|ch| !ch.is_control()).collect();
                let clean_name = sanitized.trim();
                if !clean_name.is_empty() {
                    c.info.name = clean_name.chars().take(24).collect();
                }
                if !color.trim().is_empty() {
                    let safe_col: String = color
                        .trim()
                        .chars()
                        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '#')
                        .take(16)
                        .collect();
                    if !safe_col.is_empty() {
                        c.info.color = safe_col;
                    }
                }
            }
            r.broadcast(&ServerMsg::Peers { peers: r.peer_list() }, None);
        }
        ClientMsg::Cursor { x, y } => {
            if !x.is_finite() || !y.is_finite() || x.abs() > 1e7 || y.abs() > 1e7 {
                return;
            }
            let mut r = room.write().await;
            if let Some(c) = r.clients.get_mut(client_id) {
                c.info.cursor = Some([x, y]);
            }
            r.broadcast(
                &ServerMsg::Cursor {
                    client_id: client_id.to_string(),
                    x,
                    y,
                },
                Some(client_id),
            );
        }
        ClientMsg::Snapshot { scene_json } => {
            if scene_json.len() > MAX_SNAPSHOT_BYTES || !scene_json.trim_start().starts_with('{') {
                return;
            }
            let mut r = room.write().await;
            r.snapshot = Some(scene_json.clone());
            r.broadcast(
                &ServerMsg::Snapshot {
                    sender_id: client_id.to_string(),
                    scene_json,
                },
                Some(client_id),
            );
        }
        ClientMsg::Lock { item_id } => {
            let mut r = room.write().await;
            if r.locks.get(&item_id).is_some_and(|owner| owner == client_id) {
                return;
            }
            if !r.locks.contains_key(&item_id) && r.locks.len() >= MAX_LOCKS_PER_ROOM {
                return;
            }
            let can_lock = match r.locks.get(&item_id) {
                None => true,
                Some(owner) => !r.clients.contains_key(owner),
            };
            if can_lock {
                r.locks.insert(item_id, client_id.to_string());
                r.broadcast(
                    &ServerMsg::Locks {
                        locks: r.locks.clone(),
                    },
                    None,
                );
            }
        }
        ClientMsg::Unlock { item_id } => {
            let mut r = room.write().await;
            if r.locks.get(&item_id).is_some_and(|o| o == client_id) {
                r.locks.remove(&item_id);
                r.broadcast(
                    &ServerMsg::Locks {
                        locks: r.locks.clone(),
                    },
                    None,
                );
            }
        }
        ClientMsg::DuelStart {
            item_id,
            item_label,
        } => {
            let start_ticker = {
                let mut r = room.write().await;
                if r.duels.contains_key(&item_id) || r.duels.len() >= MAX_DUELS_PER_ROOM {
                    false
                } else if let Some(defender_id) = r.locks.get(&item_id).cloned() {
                    if defender_id == client_id {
                        false
                    } else {
                        let challenger = r.clients.get(client_id).map(|c| c.info.clone());
                        let defender = r.clients.get(&defender_id).map(|c| c.info.clone());
                        if let (Some(ch), Some(df)) = (challenger, defender) {
                            let clean_label: String = item_label
                                .chars()
                                .filter(|ch| !ch.is_control())
                                .take(120)
                                .collect();
                            let duel_info = DuelInfo {
                                item_id,
                                item_label: clean_label,
                                challenger_id: ch.id,
                                challenger_name: ch.name,
                                challenger_color: ch.color,
                                defender_id: df.id,
                                defender_name: df.name,
                                defender_color: df.color,
                                challenger_taps: 0,
                                defender_taps: 0,
                                remaining_ms: DUEL_DURATION_MS,
                            };
                            r.broadcast(
                                &ServerMsg::DuelStarted {
                                    duel: duel_info.clone(),
                                },
                                None,
                            );
                            r.duels.insert(
                                item_id,
                                ActiveDuel {
                                    info: duel_info,
                                    started_at: Instant::now(),
                                },
                            );
                            true
                        } else {
                            false
                        }
                    }
                } else {
                    false
                }
            };
            if start_ticker {
                let room_clone = Arc::clone(room);
                let state_clone = Arc::clone(state);
                let room_id_clone = room_id.to_string();
                tokio::spawn(async move {
                    let mut interval = tokio::time::interval(Duration::from_millis(100));
                    loop {
                        interval.tick().await;
                        let finished_duel = {
                            let mut r = room_clone.write().await;
                            let Some(duel) = r.duels.get_mut(&item_id) else {
                                break;
                            };
                            let elapsed = duel.started_at.elapsed().as_millis() as u64;
                            if elapsed >= DUEL_DURATION_MS {
                                let Some(finished) = r.duels.remove(&item_id) else {
                                    break;
                                };
                                let d = finished.info;
                                let (winner_id, winner_name) =
                                    if d.challenger_taps > d.defender_taps {
                                        (d.challenger_id.clone(), d.challenger_name.clone())
                                    } else {
                                        (d.defender_id.clone(), d.defender_name.clone())
                                    };
                                if r.clients.contains_key(&winner_id) {
                                    r.locks.insert(item_id, winner_id.clone());
                                }
                                r.broadcast(
                                    &ServerMsg::Locks {
                                        locks: r.locks.clone(),
                                    },
                                    None,
                                );
                                r.broadcast(
                                    &ServerMsg::DuelEnded {
                                        item_id,
                                        winner_id,
                                        winner_name,
                                        challenger_taps: d.challenger_taps,
                                        defender_taps: d.defender_taps,
                                    },
                                    None,
                                );
                                true
                            } else {
                                duel.info.remaining_ms = DUEL_DURATION_MS - elapsed;
                                let snap = duel.info.clone();
                                r.broadcast(&ServerMsg::DuelTick { duel: snap }, None);
                                false
                            }
                        };
                        if finished_duel {
                            state_clone.cleanup_room_if_empty(&room_id_clone).await;
                            break;
                        }
                    }
                });
            }
        }
        ClientMsg::DuelMash { item_id } => {
            let mut r = room.write().await;
            if let Some(duel) = r.duels.get_mut(&item_id) {
                let updated = if duel.info.challenger_id == client_id {
                    if duel.info.challenger_taps < MAX_DUEL_TAPS {
                        duel.info.challenger_taps = duel.info.challenger_taps.saturating_add(1);
                        true
                    } else {
                        false
                    }
                } else if duel.info.defender_id == client_id {
                    if duel.info.defender_taps < MAX_DUEL_TAPS {
                        duel.info.defender_taps = duel.info.defender_taps.saturating_add(1);
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if updated {
                    let snap = duel.info.clone();
                    r.broadcast(&ServerMsg::DuelTick { duel: snap }, None);
                }
            }
        }
        ClientMsg::PresentStep { active, step_index } => {
            let r = room.read().await;
            let presenter_name = r
                .clients
                .get(client_id)
                .map(|c| c.info.name.clone())
                .unwrap_or_else(|| "Presenter".to_string());
            r.broadcast(
                &ServerMsg::PresentStep {
                    sender_id: client_id.to_string(),
                    presenter_name,
                    active,
                    step_index,
                },
                Some(client_id),
            );
        }
        ClientMsg::SketchLive { node_id, stroke } => {
            let r = room.read().await;
            r.broadcast(
                &ServerMsg::SketchLive {
                    sender_id: client_id.to_string(),
                    node_id,
                    stroke,
                },
                Some(client_id),
            );
        }
    }
}

pub async fn run_server(config: ServerConfig) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let app = build_router(&config);
    let addr: SocketAddr = format!("{}:{}", config.host, config.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!(
        "Bohat Draw.io (100% Rust Server) listening on http://{addr} (static: {})",
        config.static_dir.display()
    );
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_tungstenite::connect_async;

    #[tokio::test]
    async fn ws_two_client_lock_and_duel_flow() {
        let cfg = ServerConfig {
            host: "127.0.0.1".into(),
            port: 0,
            static_dir: PathBuf::from("."),
        };
        let app = build_router(&cfg);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let url = format!("ws://{addr}/ws?room=test-duel");
        let (mut ws1, _) = connect_async(&url).await.unwrap();
        let (mut ws2, _) = connect_async(&url).await.unwrap();

        let _ = ws1.next().await;
        let _ = ws2.next().await;

        let lock_msg = serde_json::to_string(&ClientMsg::Lock { item_id: 99 }).unwrap();
        ws1.send(tokio_tungstenite::tungstenite::Message::Text(lock_msg.into()))
            .await
            .unwrap();

        tokio::time::sleep(Duration::from_millis(50)).await;

        let duel_msg = serde_json::to_string(&ClientMsg::DuelStart {
            item_id: 99,
            item_label: "Core Node".into(),
        })
        .unwrap();
        ws2.send(tokio_tungstenite::tungstenite::Message::Text(duel_msg.into()))
            .await
            .unwrap();

        let mut saw_duel_started = false;
        for _ in 0..8 {
            if let Ok(Some(Ok(tokio_tungstenite::tungstenite::Message::Text(txt)))) =
                tokio::time::timeout(Duration::from_millis(400), ws1.next()).await
            {
                if let Ok(ServerMsg::DuelStarted { duel }) = serde_json::from_str(&txt) {
                    assert_eq!(duel.item_id, 99);
                    saw_duel_started = true;
                    break;
                }
            }
        }
        assert!(saw_duel_started, "expected DuelStarted broadcast");
        server_task.abort();
    }

    #[tokio::test]
    async fn auth_me_guest_and_drive_requires_auth() {
        let challenge = auth::pkce_code_challenge("test_verifier_12345");
        assert!(!challenge.is_empty());
        assert!(!challenge.contains('='));

        let cfg = ServerConfig {
            host: "127.0.0.1".into(),
            port: 0,
            static_dir: PathBuf::from("."),
        };
        let app = build_router(&cfg);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let client = reqwest::Client::new();
        let me_resp = client
            .get(format!("http://{addr}/api/auth/me"))
            .send()
            .await
            .unwrap();
        assert_eq!(me_resp.status(), StatusCode::OK);
        let me: rustflow_collab_protocol::AuthMeResponse = me_resp.json().await.unwrap();
        assert!(!me.authenticated);
        assert!(me.user.is_none());

        let drive_resp = client
            .get(format!("http://{addr}/api/drive/list"))
            .send()
            .await
            .unwrap();
        assert_eq!(drive_resp.status(), StatusCode::UNAUTHORIZED);
        server_task.abort();
    }

    #[tokio::test]
    async fn security_headers_csrf_xss_and_drive_id_validation() {
        // 1. Drive ID validation blocks query/path injection
        assert!(drive::is_valid_drive_id("root"));
        assert!(drive::is_valid_drive_id("1a2B3c_d4E5f-XYZ987"));
        assert!(!drive::is_valid_drive_id(""));
        assert!(!drive::is_valid_drive_id("123' or '1'='1"));
        assert!(!drive::is_valid_drive_id("../etc/passwd"));
        assert!(!drive::is_valid_drive_id("id/with/slash"));
        assert!(!drive::is_valid_drive_id(&"a".repeat(129)));

        // 2. HTML escaping neutralizes script payloads
        let escaped = auth::escape_html("<script>alert(\"xss\")</script>");
        assert_eq!(escaped, "&lt;script&gt;alert(&quot;xss&quot;)&lt;/script&gt;");
        assert!(!escaped.contains('<'));

        let cfg = ServerConfig {
            host: "127.0.0.1".into(),
            port: 0,
            static_dir: PathBuf::from("."),
        };
        let app = build_router(&cfg);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let client = reqwest::Client::new();

        // 3. Security headers present on responses (clickjacking protected by default; embed=1 allows framing)
        let health = client
            .get(format!("http://{addr}/healthz"))
            .send()
            .await
            .unwrap();
        assert_eq!(health.status(), StatusCode::OK);
        let hdrs = health.headers();
        assert!(hdrs.contains_key("content-security-policy"));
        assert!(hdrs
            .get("content-security-policy")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("frame-ancestors 'self'"));
        assert!(hdrs.contains_key("permissions-policy"));
        assert_eq!(hdrs.get("x-content-type-options").unwrap(), "nosniff");
        assert_eq!(hdrs.get("x-frame-options").unwrap(), "SAMEORIGIN");

        // Explicit embed view (/?embed=1) permits cross-origin iframe embedding
        let embed_res = client
            .get(format!("http://{addr}/?embed=1"))
            .send()
            .await
            .unwrap();
        assert!(embed_res
            .headers()
            .get("content-security-policy")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("frame-ancestors *"));
        assert!(!embed_res.headers().contains_key("x-frame-options"));

        // Admin & KM stay clickjacking-protected
        let admin_res = client.get(format!("http://{addr}/admin")).send().await.unwrap();
        assert_eq!(admin_res.headers().get("x-frame-options").unwrap(), "SAMEORIGIN");
        assert!(admin_res
            .headers()
            .get("content-security-policy")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("frame-ancestors 'self'"));
        let km_res = client.get(format!("http://{addr}/km")).send().await.unwrap();
        assert_eq!(km_res.headers().get("x-frame-options").unwrap(), "SAMEORIGIN");

        // 4. OAuth callback escapes reflected error parameter
        let cb = client
            .get(format!(
                "http://{addr}/api/auth/google/callback?error=%3Cscript%3Ealert(1)%3C/script%3E"
            ))
            .send()
            .await
            .unwrap();
        assert_eq!(cb.status(), StatusCode::BAD_REQUEST);
        let body = cb.text().await.unwrap();
        assert!(!body.contains("<script>alert(1)</script>"));
        assert!(body.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));

        // 5. CSRF Origin / Sec-Fetch-Site guard blocks cross-origin POSTs
        let cross_post = client
            .post(format!("http://{addr}/api/auth/logout"))
            .header("Host", addr.to_string())
            .header("Origin", "https://evil.example")
            .send()
            .await
            .unwrap();
        assert_eq!(cross_post.status(), StatusCode::FORBIDDEN);

        let fetch_site_post = client
            .post(format!("http://{addr}/api/auth/logout"))
            .header("Host", addr.to_string())
            .header("Sec-Fetch-Site", "cross-site")
            .send()
            .await
            .unwrap();
        assert_eq!(fetch_site_post.status(), StatusCode::FORBIDDEN);

        let same_origin_post = client
            .post(format!("http://{addr}/api/auth/logout"))
            .header("Host", addr.to_string())
            .header("Origin", format!("http://{addr}"))
            .send()
            .await
            .unwrap();
        assert_eq!(same_origin_post.status(), StatusCode::OK);

        server_task.abort();
    }

    #[tokio::test]
    async fn csrf_hardening_cache_headers_strict_room_and_oauth_nonce() {
        // 1. Strict room ID validation
        assert_eq!(validate_room_id(None).as_deref(), Some("lobby"));
        assert_eq!(validate_room_id(Some("")).as_deref(), Some("lobby"));
        assert_eq!(validate_room_id(Some("team_room-1")).as_deref(), Some("team_room-1"));
        assert!(validate_room_id(Some("../evil")).is_none());
        assert!(validate_room_id(Some("bad room")).is_none());
        assert!(validate_room_id(Some(&"a".repeat(49))).is_none());

        // 2. Build a test server with HTTPS OAuth config to test HSTS, strict Origin scheme, and OAuth nonce
        let mut state = AppState::new(6129);
        {
            let state_inner = Arc::get_mut(&mut state).unwrap();
            state_inner.auth.store_path = std::env::temp_dir().join("bohat_test_sessions.json");
            state_inner.auth.oauth = Some(auth::GoogleOAuthConfig {
                client_id: "test-client-id".into(),
                client_secret: "test-client-secret".into(),
                public_base_url: "https://draw.example.com".into(),
            });
        }
        let cfg = ServerConfig {
            host: "127.0.0.1".into(),
            port: 6129,
            static_dir: PathBuf::from("."),
        };
        let app = build_router_with_state(&cfg, Arc::clone(&state));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();

        // 3. CSP, HSTS, and API/healthz Cache-Control: no-store
        let health = client
            .get(format!("http://{addr}/healthz"))
            .send()
            .await
            .unwrap();
        assert_eq!(health.status(), StatusCode::OK);
        let csp = health
            .headers()
            .get("content-security-policy")
            .unwrap()
            .to_str()
            .unwrap();
        assert!(csp.contains("connect-src 'self' ws: wss:;"));
        assert!(csp.contains("form-action 'self'"));
        assert_eq!(
            health.headers().get("strict-transport-security").unwrap(),
            "max-age=63072000; includeSubDomains"
        );
        assert_eq!(health.headers().get("cache-control").unwrap(), "no-store");

        let me_resp = client
            .get(format!("http://{addr}/api/auth/me"))
            .send()
            .await
            .unwrap();
        assert_eq!(me_resp.headers().get("cache-control").unwrap(), "no-store");

        // 4. Missing .js file must NOT receive immutable Cache-Control
        let missing_js = client
            .get(format!("http://{addr}/nonexistent-bundle.js"))
            .send()
            .await
            .unwrap();
        let cc = missing_js
            .headers()
            .get("cache-control")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        assert!(!cc.contains("immutable"), "non-200 or HTML fallback must not be immutable");

        // 5. Hardened CSRF checks
        // 5a. Sec-Fetch-Site: same-site is blocked
        let same_site = client
            .post(format!("http://{addr}/api/auth/logout"))
            .header("Sec-Fetch-Site", "same-site")
            .send()
            .await
            .unwrap();
        assert_eq!(same_site.status(), StatusCode::FORBIDDEN);

        // 5b. X-Forwarded-Host spoofing does not bypass Origin check
        let xfh_spoof = client
            .post(format!("http://{addr}/api/auth/logout"))
            .header("X-Forwarded-Host", "evil.example")
            .header("Origin", "https://evil.example")
            .send()
            .await
            .unwrap();
        assert_eq!(xfh_spoof.status(), StatusCode::FORBIDDEN);

        // 5c. Scheme mismatch against public_base_url (http vs https) is blocked
        let scheme_mismatch = client
            .post(format!("http://{addr}/api/auth/logout"))
            .header("Origin", "http://draw.example.com")
            .send()
            .await
            .unwrap();
        assert_eq!(scheme_mismatch.status(), StatusCode::FORBIDDEN);

        // 5d. Cookie-bearing POST with neither Origin nor Sec-Fetch-Site is blocked
        let cookie_no_origin = client
            .post(format!("http://{addr}/api/auth/logout"))
            .header("Cookie", "__Host-bohat_session=fake")
            .send()
            .await
            .unwrap();
        assert_eq!(cookie_no_origin.status(), StatusCode::FORBIDDEN);

        // 5e. Cookie-bearing POST with matching Origin succeeds and clears both cookies
        let cookie_valid_origin = client
            .post(format!("http://{addr}/api/auth/logout"))
            .header("Cookie", "__Host-bohat_session=fake")
            .header("Origin", "https://draw.example.com")
            .send()
            .await
            .unwrap();
        assert_eq!(cookie_valid_origin.status(), StatusCode::OK);
        let set_cookies: Vec<String> = cookie_valid_origin
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok().map(str::to_string))
            .collect();
        assert!(set_cookies.iter().any(|c| c.starts_with("__Host-bohat_session=;")));
        assert!(set_cookies.iter().any(|c| c.starts_with("bohat_session=;")));

        // 6. Strict room ID returns 400 on invalid room name
        let bad_room = client
            .get(format!("http://{addr}/ws?room=bad%20room!"))
            .header("Origin", "https://draw.example.com")
            .send()
            .await
            .unwrap();
        assert_eq!(bad_room.status(), StatusCode::BAD_REQUEST);

        // 7. OAuth login sets __Host-bohat_oauth_nonce cookie & callback rejects missing/mismatched nonce
        let login_resp = client
            .get(format!("http://{addr}/api/auth/google/login"))
            .send()
            .await
            .unwrap();
        assert_eq!(login_resp.status(), StatusCode::TEMPORARY_REDIRECT);
        let login_cookie = login_resp
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(login_cookie.starts_with("__Host-bohat_oauth_nonce="));
        assert!(login_cookie.contains("Secure"));
        assert!(login_cookie.contains("HttpOnly"));

        // Extract state token from pending map
        let state_tok = {
            let pending = state.auth.pending.read().await;
            pending.keys().next().cloned().unwrap()
        };

        // Callback with mismatched nonce cookie is rejected with 400 HTML and clears nonce cookie
        let bad_cb = client
            .get(format!(
                "http://{addr}/api/auth/google/callback?code=fakecode&state={state_tok}"
            ))
            .header("Cookie", "__Host-bohat_oauth_nonce=wrong-nonce")
            .send()
            .await
            .unwrap();
        assert_eq!(bad_cb.status(), StatusCode::BAD_REQUEST);
        let cleared: Vec<String> = bad_cb
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok().map(str::to_string))
            .collect();
        assert!(cleared
            .iter()
            .any(|c| c.starts_with("__Host-bohat_oauth_nonce=;") && c.contains("Max-Age=0")));

        server_task.abort();
    }

    #[test]
    fn trusted_proxy_client_ip_parsing() {
        let loopback: SocketAddr = "127.0.0.1:41234".parse().unwrap();
        let private_peer: SocketAddr = "10.0.0.5:41234".parse().unwrap();
        let v6_mapped_loopback: SocketAddr = "[::ffff:127.0.0.1]:41234".parse().unwrap();
        let public_peer: SocketAddr = "198.51.100.10:41234".parse().unwrap();

        // 1. Public peer: NEVER trust proxy headers unless trust_env=true
        let mut hdrs = HeaderMap::new();
        hdrs.insert("cf-connecting-ip", HeaderValue::from_static("203.0.113.9"));
        hdrs.insert(
            "x-forwarded-for",
            HeaderValue::from_static("203.0.113.1, 203.0.113.2"),
        );
        hdrs.insert("x-real-ip", HeaderValue::from_static("203.0.113.3"));
        assert_eq!(
            client_ip_with_trust(Some(public_peer), &hdrs, false),
            "198.51.100.10".parse::<IpAddr>().unwrap()
        );
        // With TRUST_PROXY_HEADERS=true, CF-Connecting-IP is used
        assert_eq!(
            client_ip_with_trust(Some(public_peer), &hdrs, true),
            "203.0.113.9".parse::<IpAddr>().unwrap()
        );

        // 2. Loopback peer: CF-Connecting-IP wins over XFF and X-Real-IP
        assert_eq!(
            client_ip_with_trust(Some(loopback), &hdrs, false),
            "203.0.113.9".parse::<IpAddr>().unwrap()
        );

        // 3. Private peer without CF-Connecting-IP: last non-private hop of X-Forwarded-For
        let mut xff_hdrs = HeaderMap::new();
        xff_hdrs.insert(
            "x-forwarded-for",
            HeaderValue::from_static("1.1.1.1, 203.0.113.42, 10.0.0.2, 127.0.0.1"),
        );
        xff_hdrs.insert("x-real-ip", HeaderValue::from_static("203.0.113.99"));
        assert_eq!(
            client_ip_with_trust(Some(private_peer), &xff_hdrs, false),
            "203.0.113.42".parse::<IpAddr>().unwrap()
        );

        // 4. IPv6-mapped loopback falls back to X-Real-IP when XFF only has private hops
        let mut real_ip_hdrs = HeaderMap::new();
        real_ip_hdrs.insert("x-forwarded-for", HeaderValue::from_static("192.168.1.5, 10.0.0.1"));
        real_ip_hdrs.insert("x-real-ip", HeaderValue::from_static("203.0.113.77"));
        assert_eq!(
            client_ip_with_trust(Some(v6_mapped_loopback), &real_ip_hdrs, false),
            "203.0.113.77".parse::<IpAddr>().unwrap()
        );

        // 5. Malformed headers fall back to peer IP
        let mut bad_hdrs = HeaderMap::new();
        bad_hdrs.insert("cf-connecting-ip", HeaderValue::from_static("not-an-ip"));
        bad_hdrs.insert("x-forwarded-for", HeaderValue::from_static("garbage, also-bad"));
        bad_hdrs.insert("x-real-ip", HeaderValue::from_static("999.999.999.999"));
        assert_eq!(
            client_ip_with_trust(Some(loopback), &bad_hdrs, false),
            "127.0.0.1".parse::<IpAddr>().unwrap()
        );
    }

    #[tokio::test]
    async fn admin_endpoints_auth_and_actions() {
        let mut state = AppState::new(0);
        {
            let inner = Arc::get_mut(&mut state).unwrap();
            inner.auth.store_path = std::env::temp_dir().join(format!(
                "bohat_admin_test_sessions_{}.json",
                auth::random_token_b64(8)
            ));
            inner.admin_emails = admin::parse_admin_emails(Some("Admin@Example.com, ops@example.com"));
        }

        let now = auth::unix_now();
        let admin_tok = "admin_session_token_secret_123";
        let user_tok = "regular_user_token_secret_456";
        {
            let mut sessions = state.auth.sessions.write().await;
            sessions.insert(
                admin_tok.to_string(),
                auth::StoredSession {
                    token: admin_tok.to_string(),
                    user: rustflow_collab_protocol::UserProfile {
                        id: "sub-admin".into(),
                        email: "admin@example.com".into(),
                        name: "Site Admin".into(),
                        avatar_url: None,
                    },
                    email_verified: true,
                    access_token: "at-admin".into(),
                    refresh_token: None,
                    expires_at: now + 3600,
                    session_expires_at: now + 86400,
                    created_at: now.saturating_sub(120),
                    last_seen: now.saturating_sub(120),
                    root_folder_id: None,
                    root_folder_name: None,
                },
            );
            sessions.insert(
                user_tok.to_string(),
                auth::StoredSession {
                    token: user_tok.to_string(),
                    user: rustflow_collab_protocol::UserProfile {
                        id: "sub-user".into(),
                        email: "guestuser@example.com".into(),
                        name: "Regular User".into(),
                        avatar_url: None,
                    },
                    email_verified: true,
                    access_token: "at-user".into(),
                    refresh_token: None,
                    expires_at: now + 3600,
                    session_expires_at: now + 86400,
                    created_at: now.saturating_sub(60),
                    last_seen: now.saturating_sub(60),
                    root_folder_id: None,
                    root_folder_name: None,
                },
            );
        }

        let cfg = ServerConfig {
            host: "127.0.0.1".into(),
            port: 0,
            static_dir: PathBuf::from("."),
        };
        let app = build_router_with_state(&cfg, Arc::clone(&state));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();

        // 1. /api/admin/me for guest returns 200 with is_admin=false
        let me_guest = client
            .get(format!("http://{addr}/api/admin/me"))
            .send()
            .await
            .unwrap();
        assert_eq!(me_guest.status(), StatusCode::OK);
        assert_eq!(me_guest.headers().get("cache-control").unwrap(), "no-store");
        let me_guest_json: serde_json::Value = me_guest.json().await.unwrap();
        assert_eq!(me_guest_json["is_admin"], false);
        assert!(me_guest_json["email"].is_null());
        assert!(me_guest_json["name"].is_null());

        // 2. /admin for guest redirects 302 -> /api/auth/google/login
        let admin_guest = client
            .get(format!("http://{addr}/admin"))
            .send()
            .await
            .unwrap();
        assert_eq!(admin_guest.status(), StatusCode::FOUND);
        assert_eq!(
            admin_guest.headers().get(header::LOCATION).unwrap(),
            "/api/auth/google/login"
        );

        // 3. /api/admin/stats returns 401 for guest
        let stats_guest = client
            .get(format!("http://{addr}/api/admin/stats"))
            .send()
            .await
            .unwrap();
        assert_eq!(stats_guest.status(), StatusCode::UNAUTHORIZED);

        // 4. Non-admin user gets 403 on /admin and /api/admin/stats, and is_admin=false on /api/admin/me
        let me_user = client
            .get(format!("http://{addr}/api/admin/me"))
            .header(header::AUTHORIZATION, format!("Bearer {user_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(me_user.status(), StatusCode::OK);
        let me_user_json: serde_json::Value = me_user.json().await.unwrap();
        assert_eq!(me_user_json["is_admin"], false);
        assert_eq!(me_user_json["email"], "guestuser@example.com");

        let admin_user = client
            .get(format!("http://{addr}/admin"))
            .header(header::AUTHORIZATION, format!("Bearer {user_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(admin_user.status(), StatusCode::FORBIDDEN);

        let stats_user = client
            .get(format!("http://{addr}/api/admin/stats"))
            .header(header::AUTHORIZATION, format!("Bearer {user_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(stats_user.status(), StatusCode::FORBIDDEN);

        // 5. Admin gets 200 on /admin, /api/admin/me, /api/admin/stats, /api/admin/rooms, /api/admin/sessions, /api/admin/logs
        let admin_page_resp = client
            .get(format!("http://{addr}/admin"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(admin_page_resp.status(), StatusCode::OK);
        assert_eq!(
            admin_page_resp.headers().get("cache-control").unwrap(),
            "no-store"
        );
        let html_body = admin_page_resp.text().await.unwrap();
        assert!(html_body.contains("<!doctype html>") || html_body.contains("<html"));

        let me_admin = client
            .get(format!("http://{addr}/api/admin/me"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(me_admin.status(), StatusCode::OK);
        let me_admin_json: serde_json::Value = me_admin.json().await.unwrap();
        assert_eq!(me_admin_json["is_admin"], true);
        assert_eq!(me_admin_json["email"], "admin@example.com");

        let stats_admin = client
            .get(format!("http://{addr}/api/admin/stats"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(stats_admin.status(), StatusCode::OK);
        let stats_json: serde_json::Value = stats_admin.json().await.unwrap();
        assert_eq!(stats_json["max_rooms"], MAX_ROOMS);
        assert_eq!(stats_json["max_clients_per_room"], MAX_CLIENTS_PER_ROOM);
        assert_eq!(stats_json["sessions_total"], 2);
        assert!(stats_json["http_requests_total"].as_u64().unwrap() >= 1);

        // 6. Sessions endpoint never exposes raw tokens; self-revoke returns 400; revoking other returns 200
        let sessions_resp = client
            .get(format!("http://{addr}/api/admin/sessions"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(sessions_resp.status(), StatusCode::OK);
        let sessions_text = sessions_resp.text().await.unwrap();
        assert!(!sessions_text.contains(admin_tok));
        assert!(!sessions_text.contains(user_tok));

        let admin_hash = auth::session_id_hash(admin_tok);
        let user_hash = auth::session_id_hash(user_tok);

        let self_revoke = client
            .post(format!("http://{addr}/api/admin/sessions/{admin_hash}/revoke"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(self_revoke.status(), StatusCode::BAD_REQUEST);

        let other_revoke = client
            .post(format!("http://{addr}/api/admin/sessions/{user_hash}/revoke"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(other_revoke.status(), StatusCode::OK);

        // Verify user session is gone
        let me_user_after = client
            .get(format!("http://{addr}/api/admin/me"))
            .header(header::AUTHORIZATION, format!("Bearer {user_tok}"))
            .send()
            .await
            .unwrap();
        let me_user_after_json: serde_json::Value = me_user_after.json().await.unwrap();
        assert!(me_user_after_json["email"].is_null());

        // 7. Logs endpoint returns recorded events
        let logs_resp = client
            .get(format!("http://{addr}/api/admin/logs"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(logs_resp.status(), StatusCode::OK);
        let logs_json: serde_json::Value = logs_resp.json().await.unwrap();
        assert!(!logs_json["events"].as_array().unwrap().is_empty());

        // 8. Production system diagnostics, broadcast, purge-empty, revoke-others, and durable audit trail
        let sys_guest = client
            .get(format!("http://{addr}/api/admin/system"))
            .send()
            .await
            .unwrap();
        assert_eq!(sys_guest.status(), StatusCode::UNAUTHORIZED);

        let sys_admin = client
            .get(format!("http://{addr}/api/admin/system"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(sys_admin.status(), StatusCode::OK);
        let sys_json: serde_json::Value = sys_admin.json().await.unwrap();
        assert_eq!(sys_json["mcp_public"], true);
        assert!(sys_json["audit_entries"].as_u64().unwrap() >= 1);

        let bcast_bad = client
            .post(format!("http://{addr}/api/admin/broadcast"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .json(&serde_json::json!({ "message": "   " }))
            .send()
            .await
            .unwrap();
        assert_eq!(bcast_bad.status(), StatusCode::BAD_REQUEST);

        let bcast_ok = client
            .post(format!("http://{addr}/api/admin/broadcast"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .json(&serde_json::json!({ "message": "Maintenance in 5 minutes" }))
            .send()
            .await
            .unwrap();
        assert_eq!(bcast_ok.status(), StatusCode::OK);

        let purge_ok = client
            .post(format!("http://{addr}/api/admin/rooms/purge-empty"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(purge_ok.status(), StatusCode::OK);

        let revoke_others_ok = client
            .post(format!("http://{addr}/api/admin/sessions/revoke-others"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(revoke_others_ok.status(), StatusCode::OK);

        let audit_resp = client
            .get(format!("http://{addr}/api/admin/audit"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(audit_resp.status(), StatusCode::OK);
        let audit_json: serde_json::Value = audit_resp.json().await.unwrap();
        assert!(audit_json["entries"].as_array().unwrap().len() >= 4);

        // Enterprise governance endpoints require admin & return structured posture/tokens/posts
        let sec_resp = client
            .get(format!("http://{addr}/api/admin/security-posture"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(sec_resp.status(), StatusCode::OK);
        let sec_json: serde_json::Value = sec_resp.json().await.unwrap();
        assert!(sec_json["checks"].as_array().unwrap().len() >= 6);

        let tok_resp = client
            .get(format!("http://{addr}/api/admin/ai-tokens"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(tok_resp.status(), StatusCode::OK);

        let km_resp = client
            .get(format!("http://{addr}/api/admin/km-posts"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(km_resp.status(), StatusCode::OK);

        let _ = std::fs::remove_file(&state.auth.store_path);
        server_task.abort();
    }

    #[tokio::test]
    async fn ws_oversized_snapshot_sends_notice() {
        let cfg = ServerConfig {
            host: "127.0.0.1".into(),
            port: 0,
            static_dir: PathBuf::from("."),
        };
        let app = build_router(&cfg);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let url = format!("ws://{addr}/ws?room=test-large-snap");
        let (mut ws, _) = connect_async(&url).await.unwrap();
        let _ = ws.next().await; // Welcome

        let big_scene = format!("{{\"data\":\"{}\"}}", "x".repeat(MAX_SNAPSHOT_BYTES + 1024));
        let snap_msg = serde_json::to_string(&ClientMsg::Snapshot {
            scene_json: big_scene,
        })
        .unwrap();
        ws.send(tokio_tungstenite::tungstenite::Message::Text(
            snap_msg.into(),
        ))
        .await
        .unwrap();

        let mut saw_notice = false;
        for _ in 0..4 {
            if let Ok(Some(Ok(tokio_tungstenite::tungstenite::Message::Text(txt)))) =
                tokio::time::timeout(Duration::from_millis(500), ws.next()).await
            {
                if let Ok(ServerMsg::Notice { message }) = serde_json::from_str(&txt) {
                    assert!(message.contains("2 MiB"));
                    saw_notice = true;
                    break;
                }
            }
        }
        assert!(saw_notice, "expected ServerMsg::Notice for oversized snapshot");
        server_task.abort();
    }

    #[tokio::test]
    async fn admin_config_endpoints_auth_and_update() {
        use rustflow_collab_protocol::{
            AdminAppConfig, AdminCustomAnimation, AdminDefaultSettings, AdminGlobalSymbol,
            AdminSymbolGroup,
        };

        let mut state = AppState::new(0);
        {
            let inner = Arc::get_mut(&mut state).unwrap();
            inner.auth.store_path = std::env::temp_dir().join(format!(
                "bohat_admin_cfg_test_sessions_{}.json",
                auth::random_token_b64(8)
            ));
            inner.admin_emails = admin::parse_admin_emails(Some("admin@example.com"));
        }

        let now = auth::unix_now();
        let admin_tok = "admin_cfg_token_secret_123";
        let user_tok = "user_cfg_token_secret_456";
        {
            let mut sessions = state.auth.sessions.write().await;
            sessions.insert(
                admin_tok.to_string(),
                auth::StoredSession {
                    token: admin_tok.to_string(),
                    user: rustflow_collab_protocol::UserProfile {
                        id: "sub-admin".into(),
                        email: "admin@example.com".into(),
                        name: "Config Admin".into(),
                        avatar_url: None,
                    },
                    email_verified: true,
                    access_token: "at-admin".into(),
                    refresh_token: None,
                    expires_at: now + 3600,
                    session_expires_at: now + 86400,
                    created_at: now.saturating_sub(120),
                    last_seen: now.saturating_sub(120),
                    root_folder_id: None,
                    root_folder_name: None,
                },
            );
            sessions.insert(
                user_tok.to_string(),
                auth::StoredSession {
                    token: user_tok.to_string(),
                    user: rustflow_collab_protocol::UserProfile {
                        id: "sub-user".into(),
                        email: "user@example.com".into(),
                        name: "Regular User".into(),
                        avatar_url: None,
                    },
                    email_verified: true,
                    access_token: "at-user".into(),
                    refresh_token: None,
                    expires_at: now + 3600,
                    session_expires_at: now + 86400,
                    created_at: now.saturating_sub(60),
                    last_seen: now.saturating_sub(60),
                    root_folder_id: None,
                    root_folder_name: None,
                },
            );
        }

        let cfg = ServerConfig {
            host: "127.0.0.1".into(),
            port: 0,
            static_dir: PathBuf::from("."),
        };
        let app = build_router_with_state(&cfg, Arc::clone(&state));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();

        // 1. GET /api/config returns 200 OK for guests with default AdminAppConfig & no-store
        let pub_resp = client
            .get(format!("http://{addr}/api/config"))
            .send()
            .await
            .unwrap();
        assert_eq!(pub_resp.status(), StatusCode::OK);
        assert_eq!(pub_resp.headers().get("cache-control").unwrap(), "no-store");
        let initial_cfg: AdminAppConfig = pub_resp.json().await.unwrap();
        assert_eq!(initial_cfg, AdminAppConfig::default());

        // 2. GET /api/admin/config returns 401 for guest, 403 for non-admin, 200 for verified admin
        let admin_get_guest = client
            .get(format!("http://{addr}/api/admin/config"))
            .send()
            .await
            .unwrap();
        assert_eq!(admin_get_guest.status(), StatusCode::UNAUTHORIZED);

        let admin_get_user = client
            .get(format!("http://{addr}/api/admin/config"))
            .header(header::AUTHORIZATION, format!("Bearer {user_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(admin_get_user.status(), StatusCode::FORBIDDEN);

        let admin_get_ok = client
            .get(format!("http://{addr}/api/admin/config"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .send()
            .await
            .unwrap();
        assert_eq!(admin_get_ok.status(), StatusCode::OK);
        assert_eq!(
            admin_get_ok.headers().get("cache-control").unwrap(),
            "no-store"
        );
        let admin_get_json: serde_json::Value = admin_get_ok.json().await.unwrap();
        assert_eq!(
            admin_get_json["catalog"]["categories"].as_array().unwrap().len(),
            14
        );
        assert_eq!(
            admin_get_json["catalog"]["edge_animations"]
                .as_array()
                .unwrap()
                .len(),
            6
        );
        assert_eq!(
            admin_get_json["catalog"]["hit_animations"]
                .as_array()
                .unwrap()
                .len(),
            6
        );
        assert_eq!(
            admin_get_json["catalog"]["shapes"].as_array().unwrap().len(),
            18
        );
        assert_eq!(
            admin_get_json["catalog"]["sample_symbols"]
                .as_array()
                .unwrap()
                .len(),
            47
        );

        // 3. Build an updated AdminAppConfig
        let updated = AdminAppConfig {
            disabled_categories: vec!["Wireframes".into(), "Bpmn".into()],
            disabled_symbols: vec!["ms.word".into()],
            symbol_groups: vec![AdminSymbolGroup {
                id: "core-cloud".into(),
                name: "Core Cloud".into(),
                color_hex: "#2563eb".into(),
                symbol_ids: vec!["aws.ec2".into(), "aws.s3".into()],
                enabled: true,
            }],
            global_symbols: vec![AdminGlobalSymbol {
                id: "custom.gateway".into(),
                label: "Edge Gateway".into(),
                group: "Core Cloud".into(),
                shape: "Hexagon".into(),
                width: 160.0,
                height: 96.0,
                fill_hex: "#eff6ff".into(),
                stroke_hex: "#1d4ed8".into(),
                depth_25d: 12.0,
                height_3d: 24.0,
                image_b64: None,
                enabled: true,
            }],
            disabled_edge_animations: vec!["error".into()],
            disabled_hit_animations: vec!["bounce".into()],
            custom_edge_animations: vec![AdminCustomAnimation {
                id: "fast-pulse".into(),
                name: "Fast Pulse".into(),
                kind: "pulse_particles".into(),
                speed: 2.0,
                color_hex: "#10b981".into(),
                count: 5,
                enabled: true,
            }],
            defaults: AdminDefaultSettings {
                theme_mode: "dark".into(),
                canvas_bg: "grid".into(),
                snap_to_grid: false,
                show_grid: true,
                default_edge_routing: "orthogonal".into(),
                default_edge_anim: "data_packets".into(),
                default_hit_effect: "glow".into(),
                default_3d_mode: true,
            },
        };

        // 4. PUT /api/admin/config returns 401 for guest
        let put_guest = client
            .put(format!("http://{addr}/api/admin/config"))
            .json(&updated)
            .send()
            .await
            .unwrap();
        assert_eq!(put_guest.status(), StatusCode::UNAUTHORIZED);

        // 5. PUT /api/admin/config returns 403 for non-admin
        let put_user = client
            .put(format!("http://{addr}/api/admin/config"))
            .header(header::AUTHORIZATION, format!("Bearer {user_tok}"))
            .json(&updated)
            .send()
            .await
            .unwrap();
        assert_eq!(put_user.status(), StatusCode::FORBIDDEN);

        // 6. PUT /api/admin/config returns 200 for verified admin
        let put_admin = client
            .put(format!("http://{addr}/api/admin/config"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .json(&updated)
            .send()
            .await
            .unwrap();
        assert_eq!(put_admin.status(), StatusCode::OK);
        assert_eq!(put_admin.headers().get("cache-control").unwrap(), "no-store");
        let put_json: serde_json::Value = put_admin.json().await.unwrap();
        assert_eq!(put_json["ok"], true);

        // 7. Subsequent GET /api/config reflects all updated fields
        let pub_after = client
            .get(format!("http://{addr}/api/config"))
            .send()
            .await
            .unwrap();
        assert_eq!(pub_after.status(), StatusCode::OK);
        assert_eq!(pub_after.headers().get("cache-control").unwrap(), "no-store");
        let fetched: AdminAppConfig = pub_after.json().await.unwrap();
        assert_eq!(fetched.disabled_categories, vec!["Wireframes", "Bpmn"]);
        assert_eq!(fetched.disabled_symbols, vec!["ms.word"]);
        assert_eq!(fetched.symbol_groups.len(), 1);
        assert_eq!(fetched.symbol_groups[0].id, "core-cloud");
        assert_eq!(fetched.symbol_groups[0].color_hex, "#2563EB");
        assert_eq!(fetched.global_symbols.len(), 1);
        assert_eq!(fetched.global_symbols[0].id, "custom.gateway");
        assert_eq!(fetched.disabled_edge_animations, vec!["error"]);
        assert_eq!(fetched.disabled_hit_animations, vec!["bounce"]);
        assert_eq!(fetched.custom_edge_animations.len(), 1);
        assert_eq!(fetched.custom_edge_animations[0].id, "fast-pulse");
        assert_eq!(fetched.defaults.theme_mode, "dark");
        assert_eq!(fetched.defaults.canvas_bg, "grid");
        assert!(!fetched.defaults.snap_to_grid);
        assert_eq!(fetched.defaults.default_edge_routing, "orthogonal");
        assert_eq!(fetched.defaults.default_edge_anim, "data_packets");
        assert_eq!(fetched.defaults.default_hit_effect, "glow");
        assert!(fetched.defaults.default_3d_mode);

        // 8. Verify audit log entry
        let logs = state.recent_logs(50);
        assert!(logs
            .iter()
            .any(|ev| ev.level == "info" && ev.msg == "Admin admin@example.com updated app config"));

        let _ = std::fs::remove_file(&state.auth.store_path);
        server_task.abort();
    }

    #[tokio::test]
    async fn admin_config_store_disk_persistence_and_limits() {
        use rustflow_collab_protocol::AdminAppConfig;

        let dir = std::env::temp_dir().join(format!(
            "bohat_admin_cfg_store_{}",
            auth::random_token_b64(8)
        ));
        let path = dir.join("admin_config.json");

        // Save and reload
        let store = admin::AdminConfigStore::with_path(path.clone());
        let mut cfg = AdminAppConfig::default();
        cfg.disabled_categories = vec!["Uml".into()];
        cfg.defaults.theme_mode = "dark".into();
        cfg.sanitize();
        store.save(cfg.clone()).await;

        let reloaded = admin::AdminConfigStore::with_path(path.clone());
        assert_eq!(reloaded.get().await, cfg);

        // Malformed file falls back to default
        std::fs::write(&path, "{not valid json").unwrap();
        let bad = admin::AdminConfigStore::with_path(path.clone());
        assert_eq!(bad.get().await, AdminAppConfig::default());

        // Oversized (> 4 MB) file falls back to default
        let huge = vec![b' '; 4 * 1024 * 1024 + 16];
        std::fs::write(&path, &huge).unwrap();
        let oversized = admin::AdminConfigStore::with_path(path.clone());
        assert_eq!(oversized.get().await, AdminAppConfig::default());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn ai_rest_api_mcp_and_live_ws_broadcast() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let state = AppState::new(0);
        let (api_key, token_info) = state
            .ai_tokens
            .create_token("builder@example.com", "Test Agent")
            .unwrap();
        assert!(api_key.starts_with("bdr_"));

        let cfg = ServerConfig {
            host: "127.0.0.1".into(),
            port: addr.port(),
            static_dir: std::env::temp_dir(),
        };
        let app = build_router_with_state(&cfg, Arc::clone(&state));
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await;
        });

        let http = reqwest::Client::new();
        let base = format!("http://{addr}");

        // 1. Unauthorized call rejected
        let r_unauth = http
            .get(format!("{base}/api/ai/rooms/demo-ai/scene"))
            .send()
            .await
            .unwrap();
        assert_eq!(r_unauth.status(), StatusCode::UNAUTHORIZED);

        // 2. Connect a live WS viewer to room "demo-ai"
        let ws_url = format!("ws://{addr}/ws?room=demo-ai&name=Viewer");
        let (mut ws, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();
        // Drain initial Welcome + StateSync
        for _ in 0..2 {
            let _ = tokio::time::timeout(Duration::from_secs(2), ws.next()).await;
        }

        // 3. Draw diagram via REST API with Bearer token
        let draw_res = http
            .post(format!("{base}/api/ai/rooms/demo-ai/draw"))
            .bearer_auth(&api_key)
            .json(&serde_json::json!({
                "mode": "replace",
                "auto_layout": true,
                "nodes": [
                    { "key": "u", "title": "Client", "shape": "RoundedRect", "icon": "Globe" },
                    { "key": "api", "title": "API", "shape": "ReactFlowCard", "icon": "AwsApiGateway", "section": "Backend" }
                ],
                "edges": [
                    { "from": "u", "to": "api", "label": "HTTPS", "animation": "Pulse", "hit_effect": "PulseGlow" }
                ]
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(draw_res.status(), StatusCode::OK);
        let draw_body: serde_json::Value = draw_res.json().await.unwrap();
        assert_eq!(draw_body["ok"], true);
        // 2 nodes + 1 auto-created "Backend" section = 3 nodes, 1 edge
        assert_eq!(draw_body["node_count"], 3);
        assert_eq!(draw_body["edge_count"], 1);

        // 4. Verify live WS viewer received ServerMsg::Snapshot immediately
        let ws_msg = tokio::time::timeout(Duration::from_secs(2), ws.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let text = ws_msg.into_text().unwrap();
        let parsed_ws: ServerMsg = serde_json::from_str(&text).unwrap();
        match parsed_ws {
            ServerMsg::Snapshot { sender_id, scene_json } => {
                assert_eq!(sender_id, "ai-agent");
                assert!(scene_json.contains("API"));
                assert!(scene_json.contains("Backend"));
            }
            other => panic!("expected Snapshot, got {other:?}"),
        }

        // 5. MCP discovery is public, but room tools require valid authentication
        let mcp_init = http
            .post(format!("{base}/api/mcp"))
            .json(&serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize" }))
            .send()
            .await
            .unwrap();
        assert_eq!(mcp_init.status(), StatusCode::OK);
        assert_eq!(
            mcp_init.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN).unwrap(),
            "*"
        );
        let init_json: serde_json::Value = mcp_init.json().await.unwrap();
        assert_eq!(init_json["result"]["serverInfo"]["name"], "bohat-draw-mcp");

        let mcp_list = http
            .post(format!("{base}/api/mcp"))
            .json(&serde_json::json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
            .send()
            .await
            .unwrap();
        let list_json: serde_json::Value = mcp_list.json().await.unwrap();
        assert_eq!(list_json["result"]["tools"].as_array().unwrap().len(), 5);

        // Unauthenticated read_diagram / clear_diagram must be rejected with 401
        let mcp_unauth = http
            .post(format!("{base}/api/mcp"))
            .json(&serde_json::json!({
                "jsonrpc": "2.0",
                "id": 30,
                "method": "tools/call",
                "params": { "name": "read_diagram", "arguments": { "room_id": "demo-ai" } }
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(mcp_unauth.status(), StatusCode::UNAUTHORIZED);

        // Authenticated MCP read_diagram succeeds
        let mcp_read = http
            .post(format!("{base}/api/mcp"))
            .bearer_auth(&api_key)
            .json(&serde_json::json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": { "name": "read_diagram", "arguments": { "room_id": "demo-ai" } }
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(mcp_read.status(), StatusCode::OK);
        let read_json: serde_json::Value = mcp_read.json().await.unwrap();
        assert_eq!(read_json["result"]["isError"], false);
        assert!(read_json["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("\"node_count\": 3"));

        // 6. Revoke token and confirm it no longer authenticates
        assert!(state
            .ai_tokens
            .revoke_token(&token_info.id, "builder@example.com", false)
            .unwrap());
        let r_revoked = http
            .get(format!("{base}/api/ai/rooms/demo-ai/scene"))
            .bearer_auth(&api_key)
            .send()
            .await
            .unwrap();
        assert_eq!(r_revoked.status(), StatusCode::UNAUTHORIZED);

        server_task.abort();
    }
}
