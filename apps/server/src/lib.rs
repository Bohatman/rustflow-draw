pub mod auth;
pub mod drive;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        ConnectInfo, DefaultBodyLimit, Query, State,
    },
    http::{header, HeaderValue, Method, StatusCode},
    response::IntoResponse,
    routing::{delete, get, patch, post},
    Json, Router,
};
use futures_util::{SinkExt, StreamExt};
use rustflow_collab_protocol::{ClientMsg, DuelInfo, PeerInfo, ServerMsg};
use serde_json::json;
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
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
const MAX_ROOMS: usize = 1_024;
const MAX_CLIENTS_PER_ROOM: usize = 64;
const MAX_WS_MSG_BYTES: usize = 2 * 1024 * 1024;
const MAX_SNAPSHOT_BYTES: usize = 2 * 1024 * 1024;
const MAX_LOCKS_PER_ROOM: usize = 4_096;
const MAX_DUELS_PER_ROOM: usize = 4;
const MAX_DUEL_TAPS: u32 = 300;
const MAX_WS_PER_IP: usize = 32;
const MAX_WS_MSGS_PER_SEC: u32 = 120;
const SNAPSHOT_COOLDOWN: Duration = Duration::from_millis(500);
const WS_PING_INTERVAL: Duration = Duration::from_secs(30);
const WS_READ_TIMEOUT: Duration = Duration::from_secs(90);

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

struct ClientConn {
    info: PeerInfo,
    tx: mpsc::Sender<Arc<str>>,
}

struct ActiveDuel {
    info: DuelInfo,
    started_at: Instant,
}

#[derive(Default)]
struct RoomState {
    clients: HashMap<String, ClientConn>,
    snapshot: Option<String>,
    locks: HashMap<u64, String>,
    duels: HashMap<u64, ActiveDuel>,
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

pub struct AppState {
    started_at: Instant,
    port: u16,
    next_client: AtomicU64,
    rooms: RwLock<HashMap<String, Arc<RwLock<RoomState>>>>,
    ws_per_ip: StdMutex<HashMap<IpAddr, usize>>,
    pub auth: auth::AuthStore,
}

impl AppState {
    pub fn new(port: u16) -> Arc<Self> {
        Arc::new(Self {
            started_at: Instant::now(),
            port,
            next_client: AtomicU64::new(1),
            rooms: RwLock::new(HashMap::new()),
            ws_per_ip: StdMutex::new(HashMap::new()),
            auth: auth::AuthStore::new(),
        })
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
        }
    }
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
        .route("/ws", get(ws_handler))
        .fallback_service(static_service)
        .with_state(Arc::clone(&state))
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024))
        .layer(axum::middleware::from_fn_with_state(
            Arc::clone(&state),
            csrf_and_origin_guard,
        ))
        .layer(axum::middleware::from_fn(static_cache_headers))
        .layer(CompressionLayer::new())
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self' data:; connect-src 'self' ws: wss:; object-src 'none'; base-uri 'self'; frame-ancestors 'self'; form-action 'self'",
            ),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::HeaderName::from_static("permissions-policy"),
            HeaderValue::from_static("camera=(), microphone=(), geolocation=(), payment=()"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("SAMEORIGIN"),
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

async fn static_cache_headers(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let path = req.uri().path().to_string();
    let mut res = next.run(req).await;
    if path.starts_with("/api/") || path == "/healthz" || path == "/ws" {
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
        if is_html {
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

fn validate_room_id(raw: Option<&str>) -> Option<String> {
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
    extensions: axum::http::Extensions,
) -> impl IntoResponse {
    let Some(room_id) = validate_room_id(query.room.as_deref()) else {
        return (StatusCode::BAD_REQUEST, "Invalid room ID").into_response();
    };
    let ip_guard = if let Some(ConnectInfo(addr)) = extensions.get::<ConnectInfo<SocketAddr>>().copied() {
        let Some(guard) = state.try_acquire_ip_ws(addr.ip()) else {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                "Too many WebSocket connections from this IP",
            )
                .into_response();
        };
        Some(guard)
    } else {
        None
    };
    ws.max_message_size(MAX_WS_MSG_BYTES)
        .max_frame_size(512 * 1024)
        .on_upgrade(move |socket| handle_socket(socket, room_id, state, ip_guard))
        .into_response()
}

async fn handle_socket(
    socket: WebSocket,
    room_id: String,
    state: Arc<AppState>,
    _ip_guard: Option<IpWsGuard>,
) {
    let Some(room) = state.get_or_create_room(&room_id).await else {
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
            state.cleanup_room_if_empty(&room_id).await;
            return;
        }
        r.clients.insert(
            client_id.clone(),
            ClientConn {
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
                    continue;
                }
                if text.len() > 4096 && !text.contains("\"snapshot\"") {
                    continue;
                }
                if let Ok(parsed) = serde_json::from_str::<ClientMsg>(&text) {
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

        // 3. Security headers present on responses
        let health = client
            .get(format!("http://{addr}/healthz"))
            .send()
            .await
            .unwrap();
        assert_eq!(health.status(), StatusCode::OK);
        let hdrs = health.headers();
        assert!(hdrs.contains_key("content-security-policy"));
        assert!(hdrs.contains_key("permissions-policy"));
        assert_eq!(hdrs.get("x-content-type-options").unwrap(), "nosniff");
        assert_eq!(hdrs.get("x-frame-options").unwrap(), "SAMEORIGIN");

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
        let mut state_inner = AppState {
            started_at: Instant::now(),
            port: 6129,
            next_client: AtomicU64::new(1),
            rooms: RwLock::new(HashMap::new()),
            ws_per_ip: StdMutex::new(HashMap::new()),
            auth: auth::AuthStore::new(),
        };
        state_inner.auth.store_path = std::env::temp_dir().join("bohat_test_sessions.json");
        state_inner.auth.oauth = Some(auth::GoogleOAuthConfig {
            client_id: "test-client-id".into(),
            client_secret: "test-client-secret".into(),
            public_base_url: "https://draw.example.com".into(),
        });
        let state = Arc::new(state_inner);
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
}
