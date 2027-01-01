use crate::{
    auth::{extract_session_token, session_id_hash, unix_now, StoredSession},
    validate_room_id, AppState, MAX_CLIENTS_PER_ROOM, MAX_ROOMS,
};
use axum::{
    extract::{rejection::JsonRejection, Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Response},
    Json,
};
use rustflow_collab_protocol::{AdminAppConfig, ServerMsg};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{atomic::Ordering, Arc},
};
use tokio::sync::{Mutex, RwLock};

const ADMIN_HTML: &str = include_str!("../assets/admin.html");
const DEFAULT_ADMIN_EMAIL: &str = "work.puttipong@gmail.com";
const MAX_ADMIN_CONFIG_BYTES: usize = 4 * 1024 * 1024;
const DEFAULT_ADMIN_CONFIG_PATH: &str = "data/admin_config.json";
const DEFAULT_ADMIN_AUDIT_PATH: &str = "data/admin_audit.jsonl";
const MAX_AUDIT_ENTRIES: usize = 400;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminAuditEntry {
    pub ts: u64,
    pub actor: String,
    pub action: String,
    pub target: String,
    pub detail: String,
}

pub struct AdminConfigStore {
    config: RwLock<AdminAppConfig>,
    store_path: Option<PathBuf>,
    audit_path: Option<PathBuf>,
    audit_log: Mutex<VecDeque<AdminAuditEntry>>,
    persist_lock: Mutex<()>,
}

impl AdminConfigStore {
    pub fn for_port(port: u16) -> Self {
        if port == 0 {
            Self::in_memory()
        } else {
            Self::with_path(PathBuf::from(DEFAULT_ADMIN_CONFIG_PATH))
        }
    }

    pub fn in_memory() -> Self {
        Self {
            config: RwLock::new(AdminAppConfig::default()),
            store_path: None,
            audit_path: None,
            audit_log: Mutex::new(VecDeque::with_capacity(64)),
            persist_lock: Mutex::new(()),
        }
    }

    pub fn with_path(store_path: PathBuf) -> Self {
        let loaded = load_config_from_disk(&store_path).unwrap_or_default();
        let audit_path = store_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.join("admin_audit.jsonl"))
            .unwrap_or_else(|| PathBuf::from(DEFAULT_ADMIN_AUDIT_PATH));
        let loaded_audit = load_audit_from_disk(&audit_path);
        Self {
            config: RwLock::new(loaded),
            store_path: Some(store_path),
            audit_path: Some(audit_path),
            audit_log: Mutex::new(loaded_audit),
            persist_lock: Mutex::new(()),
        }
    }

    pub fn is_persistent(&self) -> bool {
        self.store_path.is_some()
    }

    pub fn store_path_display(&self) -> String {
        self.store_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "in-memory".to_string())
    }

    pub async fn record_audit(&self, actor: &str, action: &str, target: &str, detail: String) {
        let entry = AdminAuditEntry {
            ts: unix_now(),
            actor: actor.to_string(),
            action: action.to_string(),
            target: target.to_string(),
            detail,
        };
        {
            let mut guard = self.audit_log.lock().await;
            if guard.len() >= MAX_AUDIT_ENTRIES {
                guard.pop_front();
            }
            guard.push_back(entry.clone());
        }
        let Some(audit_path) = self.audit_path.clone() else {
            return;
        };
        let Ok(line) = serde_json::to_string(&entry) else {
            return;
        };
        let _ = tokio::task::spawn_blocking(move || {
            use std::io::Write;
            if let Some(parent) = audit_path.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = std::fs::create_dir_all(parent);
                }
            }
            let mut opts = std::fs::OpenOptions::new();
            opts.create(true).append(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            if let Ok(mut f) = opts.open(&audit_path) {
                let _ = writeln!(f, "{line}");
            }
        })
        .await;
    }

    pub async fn recent_audit(&self, limit: usize) -> Vec<AdminAuditEntry> {
        let guard = self.audit_log.lock().await;
        guard.iter().rev().take(limit).cloned().collect()
    }

    pub async fn audit_count(&self) -> usize {
        self.audit_log.lock().await.len()
    }

    pub async fn get(&self) -> AdminAppConfig {
        self.config.read().await.clone()
    }

    pub async fn save(&self, cfg: AdminAppConfig) {
        let _lock = self.persist_lock.lock().await;
        {
            let mut guard = self.config.write().await;
            *guard = cfg.clone();
        }
        let Some(store_path) = self.store_path.clone() else {
            return;
        };
        let Ok(raw) = serde_json::to_string_pretty(&cfg) else {
            return;
        };
        let _ = tokio::task::spawn_blocking(move || {
            if let Some(parent) = store_path.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = std::fs::create_dir_all(parent);
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let _ = std::fs::set_permissions(
                            parent,
                            std::fs::Permissions::from_mode(0o700),
                        );
                    }
                }
            }
            let tmp_path = store_path.with_extension("json.tmp");
            #[cfg(unix)]
            {
                use std::io::Write;
                use std::os::unix::fs::OpenOptionsExt;
                if let Ok(mut f) = std::fs::OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .mode(0o600)
                    .open(&tmp_path)
                {
                    if f.write_all(raw.as_bytes()).is_ok() && f.sync_all().is_ok() {
                        let _ = std::fs::rename(&tmp_path, &store_path);
                    } else {
                        let _ = std::fs::remove_file(&tmp_path);
                    }
                }
            }
            #[cfg(not(unix))]
            {
                use std::io::Write;
                if let Ok(mut f) = std::fs::File::create(&tmp_path) {
                    if f.write_all(raw.as_bytes()).is_ok() && f.sync_all().is_ok() {
                        let _ = std::fs::rename(&tmp_path, &store_path);
                    } else {
                        let _ = std::fs::remove_file(&tmp_path);
                    }
                }
            }
        })
        .await;
    }
}

fn load_config_from_disk(path: &std::path::Path) -> Option<AdminAppConfig> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MAX_ADMIN_CONFIG_BYTES as u64 {
        return None;
    }
    let raw = std::fs::read_to_string(path).ok()?;
    if raw.len() > MAX_ADMIN_CONFIG_BYTES {
        return None;
    }
    let mut cfg = serde_json::from_str::<AdminAppConfig>(&raw).ok()?;
    cfg.sanitize();
    Some(cfg)
}

fn load_audit_from_disk(path: &std::path::Path) -> VecDeque<AdminAuditEntry> {
    let mut out = VecDeque::with_capacity(64);
    let Ok(raw) = std::fs::read_to_string(path) else {
        return out;
    };
    for line in raw.lines() {
        if let Ok(entry) = serde_json::from_str::<AdminAuditEntry>(line) {
            if out.len() >= MAX_AUDIT_ENTRIES {
                out.pop_front();
            }
            out.push_back(entry);
        }
    }
    out
}

pub fn parse_admin_emails(raw: Option<&str>) -> Vec<String> {
    let parsed: Vec<String> = raw
        .unwrap_or("")
        .split(',')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if parsed.is_empty() {
        vec![DEFAULT_ADMIN_EMAIL.to_string()]
    } else {
        parsed
    }
}

pub fn admin_emails_from_env() -> Vec<String> {
    let env_val = std::env::var("ADMIN_EMAILS").ok();
    parse_admin_emails(env_val.as_deref())
}

fn json_no_store<T: Serialize>(status: StatusCode, body: T) -> Response {
    (
        status,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(body),
    )
        .into_response()
}

async fn resolve_session(state: &AppState, headers: &HeaderMap) -> Option<(String, StoredSession)> {
    let tok = extract_session_token(headers)?;
    let sess = state.auth.get_valid_session(&tok).await?;
    Some((tok, sess))
}

async fn require_admin(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(String, StoredSession), Response> {
    let Some((tok, sess)) = resolve_session(state, headers).await else {
        return Err(json_no_store(
            StatusCode::UNAUTHORIZED,
            serde_json::json!({ "error": "Not signed in" }),
        ));
    };
    if !sess.email_verified || !state.is_admin_email(&sess.user.email) {
        return Err(json_no_store(
            StatusCode::FORBIDDEN,
            serde_json::json!({ "error": "Admin access required" }),
        ));
    }
    Ok((tok, sess))
}

#[cfg(target_os = "linux")]
fn memory_rss_bytes() -> u64 {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            if let Some(kb_str) = rest.split_whitespace().next() {
                if let Ok(kb) = kb_str.parse::<u64>() {
                    return kb.saturating_mul(1024);
                }
            }
        }
    }
    0
}

#[cfg(not(target_os = "linux"))]
fn memory_rss_bytes() -> u64 {
    0
}

pub async fn admin_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some((_, sess)) = resolve_session(&state, &headers).await else {
        return (
            StatusCode::FOUND,
            [
                (
                    header::LOCATION,
                    HeaderValue::from_static("/api/auth/google/login"),
                ),
                (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
            ],
        )
            .into_response();
    };
    if !sess.email_verified || !state.is_admin_email(&sess.user.email) {
        return (
            StatusCode::FORBIDDEN,
            [
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("text/html; charset=utf-8"),
                ),
                (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
            ],
            Html(
                "<!doctype html><html><head><meta charset='utf-8'><title>403 Forbidden</title></head>\
                 <body style='font-family:system-ui,sans-serif;padding:32px;max-width:520px;margin:auto'>\
                 <h2>403 — Admin Access Required</h2>\
                 <p>Your account does not have administrator privileges for this server.</p>\
                 <p><a href='/'>Return to Bohat Draw</a></p>\
                 </body></html>",
            ),
        )
            .into_response();
    }
    (
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            ),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        ADMIN_HTML,
    )
        .into_response()
}

#[derive(Serialize)]
struct AdminMeResponse {
    is_admin: bool,
    email: Option<String>,
    name: Option<String>,
}

pub async fn admin_me(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let body = match resolve_session(&state, &headers).await {
        Some((_, sess)) => AdminMeResponse {
            is_admin: sess.email_verified && state.is_admin_email(&sess.user.email),
            email: Some(sess.user.email),
            name: Some(sess.user.name),
        },
        None => AdminMeResponse {
            is_admin: false,
            email: None,
            name: None,
        },
    };
    json_no_store(StatusCode::OK, body)
}

#[derive(Serialize)]
struct AdminStatsResponse {
    version: &'static str,
    uptime_secs: u64,
    started_at: u64,
    rooms: usize,
    ws_clients: usize,
    ws_unique_ips: usize,
    max_rooms: usize,
    max_clients_per_room: usize,
    sessions_total: usize,
    sessions_active: usize,
    memory_rss_bytes: u64,
    http_requests_total: u64,
    http_errors_5xx: u64,
    ws_connections_total: u64,
    ws_rejected_total: u64,
    drive_saves_total: u64,
    drive_errors_total: u64,
}

pub async fn admin_stats(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(resp) = require_admin(&state, &headers).await {
        return resp;
    }

    let room_arcs: Vec<_> = {
        let guard = state.rooms.read().await;
        guard.values().cloned().collect()
    };
    let rooms_count = room_arcs.len();
    let mut ws_clients = 0usize;
    for room in room_arcs {
        ws_clients = ws_clients.saturating_add(room.read().await.clients.len());
    }
    let ws_unique_ips = state.ws_per_ip.lock().map(|m| m.len()).unwrap_or(0);

    let now = unix_now();
    let (sessions_total, sessions_active) = {
        let guard = state.auth.sessions.read().await;
        let total = guard.len();
        let active = guard
            .values()
            .filter(|s| s.effective_session_expires_at() > now)
            .count();
        (total, active)
    };

    let body = AdminStatsResponse {
        version: env!("CARGO_PKG_VERSION"),
        uptime_secs: state.started_at.elapsed().as_secs(),
        started_at: state.started_at_unix,
        rooms: rooms_count,
        ws_clients,
        ws_unique_ips,
        max_rooms: MAX_ROOMS,
        max_clients_per_room: MAX_CLIENTS_PER_ROOM,
        sessions_total,
        sessions_active,
        memory_rss_bytes: memory_rss_bytes(),
        http_requests_total: state.http_requests_total.load(Ordering::Relaxed),
        http_errors_5xx: state.http_errors_5xx.load(Ordering::Relaxed),
        ws_connections_total: state.ws_connections_total.load(Ordering::Relaxed),
        ws_rejected_total: state.ws_rejected_total.load(Ordering::Relaxed),
        drive_saves_total: state.drive_saves_total.load(Ordering::Relaxed),
        drive_errors_total: state.drive_errors_total.load(Ordering::Relaxed),
    };
    json_no_store(StatusCode::OK, body)
}

#[derive(Serialize)]
struct AdminRoomClient {
    id: u64,
    name: String,
}

#[derive(Serialize)]
struct AdminRoomSummary {
    room_id: String,
    clients: Vec<AdminRoomClient>,
    snapshot_bytes: usize,
    locks: usize,
    duels: usize,
}

#[derive(Serialize)]
struct AdminRoomsResponse {
    rooms: Vec<AdminRoomSummary>,
}

pub async fn admin_rooms(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(resp) = require_admin(&state, &headers).await {
        return resp;
    }

    let entries: Vec<_> = {
        let guard = state.rooms.read().await;
        guard
            .iter()
            .map(|(k, v)| (k.clone(), Arc::clone(v)))
            .collect()
    };

    let mut rooms = Vec::with_capacity(entries.len());
    for (room_id, room_arc) in entries {
        let r = room_arc.read().await;
        let mut clients: Vec<AdminRoomClient> = r
            .clients
            .values()
            .map(|c| AdminRoomClient {
                id: c.seq,
                name: c.info.name.clone(),
            })
            .collect();
        clients.sort_by_key(|c| c.id);
        rooms.push(AdminRoomSummary {
            room_id,
            clients,
            snapshot_bytes: r.snapshot.as_ref().map(|s| s.len()).unwrap_or(0),
            locks: r.locks.len(),
            duels: r.duels.len(),
        });
    }
    rooms.sort_by(|a, b| {
        b.clients
            .len()
            .cmp(&a.clients.len())
            .then_with(|| a.room_id.cmp(&b.room_id))
    });

    json_no_store(StatusCode::OK, AdminRoomsResponse { rooms })
}

pub async fn admin_close_room(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(room_id): Path<String>,
) -> Response {
    let (_, admin_sess) = match require_admin(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };

    if room_id.is_empty() || validate_room_id(Some(&room_id)).is_none() {
        return json_no_store(
            StatusCode::BAD_REQUEST,
            serde_json::json!({ "error": "Invalid room ID" }),
        );
    }

    let removed = state.rooms.write().await.remove(&room_id);
    if let Some(room_arc) = removed {
        let mut r = room_arc.write().await;
        let dropped = r.clients.len();
        r.clients.clear();
        r.locks.clear();
        r.duels.clear();
        state.log_event(
            "info",
            format!(
                "Admin {} closed room '{}' ({dropped} client(s) disconnected)",
                admin_sess.user.email, room_id
            ),
        );
        state
            .admin_config
            .record_audit(
                &admin_sess.user.email,
                "close_room",
                &room_id,
                format!("Disconnected {dropped} client(s)"),
            )
            .await;
    } else {
        state.log_event(
            "info",
            format!(
                "Admin {} requested close on room '{}' (already closed)",
                admin_sess.user.email, room_id
            ),
        );
    }

    json_no_store(StatusCode::OK, serde_json::json!({ "ok": true }))
}

#[derive(Serialize)]
struct AdminSessionSummary {
    id: String,
    email: String,
    name: String,
    created_at: u64,
    expires_at: u64,
    last_seen: u64,
}

#[derive(Serialize)]
struct AdminSessionsResponse {
    sessions: Vec<AdminSessionSummary>,
}

pub async fn admin_sessions(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(resp) = require_admin(&state, &headers).await {
        return resp;
    }

    let mut sessions: Vec<AdminSessionSummary> = {
        let guard = state.auth.sessions.read().await;
        guard
            .iter()
            .map(|(tok, sess)| AdminSessionSummary {
                id: session_id_hash(tok),
                email: sess.user.email.clone(),
                name: sess.user.name.clone(),
                created_at: sess.created_at,
                expires_at: sess.effective_session_expires_at(),
                last_seen: sess.last_seen,
            })
            .collect()
    };
    sessions.sort_by(|a, b| {
        b.last_seen
            .cmp(&a.last_seen)
            .then_with(|| b.created_at.cmp(&a.created_at))
            .then_with(|| a.id.cmp(&b.id))
    });

    json_no_store(StatusCode::OK, AdminSessionsResponse { sessions })
}

pub async fn admin_revoke_session(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let (current_tok, admin_sess) = match require_admin(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };

    if id.len() != 10
        || !id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return json_no_store(
            StatusCode::BAD_REQUEST,
            serde_json::json!({ "error": "Invalid session ID" }),
        );
    }

    if session_id_hash(&current_tok) == id {
        return json_no_store(
            StatusCode::BAD_REQUEST,
            serde_json::json!({ "error": "Cannot revoke your own current session" }),
        );
    }

    let removed_count = {
        let mut guard = state.auth.sessions.write().await;
        let before = guard.len();
        guard.retain(|tok, _| session_id_hash(tok) != id);
        before.saturating_sub(guard.len())
    };
    if removed_count > 0 {
        state.auth.persist().await;
    }
    state.log_event(
        "info",
        format!(
            "Admin {} revoked session {} ({removed_count} removed)",
            admin_sess.user.email, id
        ),
    );
    state
        .admin_config
        .record_audit(
            &admin_sess.user.email,
            "revoke_session",
            &id,
            format!("Removed {removed_count} session(s)"),
        )
        .await;

    json_no_store(StatusCode::OK, serde_json::json!({ "ok": true }))
}

pub async fn admin_revoke_other_sessions(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    let (current_tok, admin_sess) = match require_admin(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let keep_hash = session_id_hash(&current_tok);
    let removed_count = {
        let mut guard = state.auth.sessions.write().await;
        let before = guard.len();
        guard.retain(|tok, _| session_id_hash(tok) == keep_hash);
        before.saturating_sub(guard.len())
    };
    if removed_count > 0 {
        state.auth.persist().await;
    }
    state.log_event(
        "warn",
        format!(
            "Admin {} revoked all other sessions ({removed_count} removed)",
            admin_sess.user.email
        ),
    );
    state
        .admin_config
        .record_audit(
            &admin_sess.user.email,
            "revoke_other_sessions",
            "all_others",
            format!("Revoked {removed_count} session(s)"),
        )
        .await;
    json_no_store(
        StatusCode::OK,
        serde_json::json!({ "ok": true, "revoked": removed_count }),
    )
}

pub async fn admin_purge_empty_rooms(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    let (_, admin_sess) = match require_admin(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let candidates: Vec<(String, Arc<RwLock<crate::RoomState>>)> = {
        let guard = state.rooms.read().await;
        guard.iter().map(|(k, v)| (k.clone(), Arc::clone(v))).collect()
    };
    let mut empty_ids = Vec::new();
    for (rid, room_arc) in candidates {
        if room_arc.read().await.clients.is_empty() {
            empty_ids.push(rid);
        }
    }
    let mut removed = 0usize;
    if !empty_ids.is_empty() {
        let mut guard = state.rooms.write().await;
        for rid in &empty_ids {
            if let Some(arc) = guard.get(rid) {
                if arc.read().await.clients.is_empty() {
                    guard.remove(rid);
                    removed += 1;
                }
            }
        }
    }
    state.log_event(
        "info",
        format!(
            "Admin {} purged {removed} empty room(s)",
            admin_sess.user.email
        ),
    );
    state
        .admin_config
        .record_audit(
            &admin_sess.user.email,
            "purge_empty_rooms",
            "rooms",
            format!("Purged {removed} idle room(s)"),
        )
        .await;
    json_no_store(
        StatusCode::OK,
        serde_json::json!({ "ok": true, "purged": removed }),
    )
}

#[derive(Deserialize)]
pub struct BroadcastPayload {
    message: String,
}

pub async fn admin_broadcast(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    payload: Result<Json<BroadcastPayload>, JsonRejection>,
) -> Response {
    let (_, admin_sess) = match require_admin(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let Json(body) = match payload {
        Ok(v) => v,
        Err(_) => {
            return json_no_store(
                StatusCode::BAD_REQUEST,
                serde_json::json!({ "error": "Invalid broadcast JSON" }),
            );
        }
    };
    let msg = body.message.trim();
    if msg.is_empty() || msg.len() > 280 {
        return json_no_store(
            StatusCode::BAD_REQUEST,
            serde_json::json!({ "error": "Message must be 1..=280 characters" }),
        );
    }
    let room_arcs: Vec<Arc<RwLock<crate::RoomState>>> = {
        let guard = state.rooms.read().await;
        guard.values().cloned().collect()
    };
    let notice = ServerMsg::Notice {
        message: format!("[Admin] {msg}"),
    };
    let mut recipients = 0usize;
    let rooms_notified = room_arcs.len();
    for room_arc in room_arcs {
        let r = room_arc.read().await;
        for cid in r.clients.keys() {
            r.send_to(cid, &notice);
            recipients += 1;
        }
    }
    state.log_event(
        "info",
        format!(
            "Admin {} broadcast to {recipients} peer(s) across {rooms_notified} room(s): {msg}",
            admin_sess.user.email
        ),
    );
    state
        .admin_config
        .record_audit(
            &admin_sess.user.email,
            "broadcast",
            &format!("{rooms_notified} rooms"),
            format!("{recipients} peer(s): {msg}"),
        )
        .await;
    json_no_store(
        StatusCode::OK,
        serde_json::json!({
            "ok": true,
            "rooms_notified": rooms_notified,
            "recipients": recipients
        }),
    )
}

#[derive(Serialize)]
struct AdminSystemResponse {
    oauth_configured: bool,
    admin_emails_count: usize,
    config_persistent: bool,
    config_path: String,
    audit_entries: usize,
    mcp_public: bool,
    error_rate_pct: f64,
    room_utilization_pct: f64,
    empty_rooms: usize,
}

pub async fn admin_system(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(resp) = require_admin(&state, &headers).await {
        return resp;
    }
    let room_arcs: Vec<Arc<RwLock<crate::RoomState>>> = {
        let guard = state.rooms.read().await;
        guard.values().cloned().collect()
    };
    let rooms_total = room_arcs.len();
    let mut empty_rooms = 0usize;
    for arc in room_arcs {
        if arc.read().await.clients.is_empty() {
            empty_rooms += 1;
        }
    }
    let http_total = state.http_requests_total.load(Ordering::Relaxed);
    let http_5xx = state.http_errors_5xx.load(Ordering::Relaxed);
    let error_rate_pct = if http_total > 0 {
        (http_5xx as f64 / http_total as f64) * 100.0
    } else {
        0.0
    };
    let room_utilization_pct = (rooms_total as f64 / MAX_ROOMS.max(1) as f64) * 100.0;
    let body = AdminSystemResponse {
        oauth_configured: state.auth.oauth.is_some(),
        admin_emails_count: state.admin_emails.len(),
        config_persistent: state.admin_config.is_persistent(),
        config_path: state.admin_config.store_path_display(),
        audit_entries: state.admin_config.audit_count().await,
        mcp_public: true,
        error_rate_pct,
        room_utilization_pct,
        empty_rooms,
    };
    json_no_store(StatusCode::OK, body)
}

#[derive(Serialize)]
struct AdminAuditResponse {
    entries: Vec<AdminAuditEntry>,
}

pub async fn admin_audit(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(resp) = require_admin(&state, &headers).await {
        return resp;
    }
    let entries = state.admin_config.recent_audit(120).await;
    json_no_store(StatusCode::OK, AdminAuditResponse { entries })
}

#[derive(Serialize)]
struct AdminLogsResponse {
    events: Vec<crate::LogEvent>,
}

pub async fn admin_logs(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(resp) = require_admin(&state, &headers).await {
        return resp;
    }
    let events = state.recent_logs(200);
    json_no_store(StatusCode::OK, AdminLogsResponse { events })
}

#[derive(Serialize)]
struct CatalogItem {
    id: &'static str,
    label: &'static str,
}

#[derive(Serialize)]
struct SampleSymbolItem {
    id: &'static str,
    label: &'static str,
    category: &'static str,
}

#[derive(Serialize)]
struct AdminCatalog {
    categories: &'static [CatalogItem],
    edge_animations: &'static [CatalogItem],
    hit_animations: &'static [CatalogItem],
    shapes: &'static [&'static str],
    sample_symbols: &'static [SampleSymbolItem],
}

const CATALOG_CATEGORIES: &[CatalogItem] = &[
    CatalogItem { id: "Isometric25D", label: "2.5D Isometric Models" },
    CatalogItem { id: "TeamAgileAi", label: "Team, Agile & AI Agents" },
    CatalogItem { id: "ChartsTimelines", label: "Charts & Timelines" },
    CatalogItem { id: "Aws", label: "AWS Cloud" },
    CatalogItem { id: "Azure", label: "Microsoft Azure" },
    CatalogItem { id: "Microsoft", label: "Microsoft 365 & Products" },
    CatalogItem { id: "Gcp", label: "Google Cloud (GCP)" },
    CatalogItem { id: "InfraDevOps", label: "Infra & DevOps" },
    CatalogItem { id: "Standard", label: "Standard Icons" },
    CatalogItem { id: "Flowchart", label: "Flowchart & ISO" },
    CatalogItem { id: "Network", label: "Network & Security" },
    CatalogItem { id: "Uml", label: "UML Diagrams" },
    CatalogItem { id: "Bpmn", label: "BPMN Workflows" },
    CatalogItem { id: "Wireframes", label: "Wireframes & Containers" },
];

const CATALOG_EDGE_ANIMATIONS: &[CatalogItem] = &[
    CatalogItem { id: "marching_ants", label: "Marching Ants" },
    CatalogItem { id: "pulse_particles", label: "Pulse Particles" },
    CatalogItem { id: "data_packets", label: "Data Packets" },
    CatalogItem { id: "neon_beam", label: "Neon Beam" },
    CatalogItem { id: "error", label: "Error Flow" },
    CatalogItem { id: "issue", label: "Issue / Warning Flow" },
];

const CATALOG_HIT_ANIMATIONS: &[CatalogItem] = &[
    CatalogItem { id: "glow", label: "Glow" },
    CatalogItem { id: "ripple", label: "Ripple" },
    CatalogItem { id: "bounce", label: "Bounce" },
    CatalogItem { id: "spark", label: "Spark" },
    CatalogItem { id: "error_shake", label: "Error Badge (X)" },
    CatalogItem { id: "warning_alert", label: "Warning Badge (!)" },
];

const CATALOG_SHAPES: &[&str] = &[
    "RoundedRect",
    "Rectangle",
    "ReactFlowCard",
    "SketchPad",
    "Diamond",
    "Ellipse",
    "Cylinder",
    "Hexagon",
    "Shield",
    "Cloud",
    "Triangle",
    "Parallelogram",
    "Document",
    "IsoCube",
    "IsoServer",
    "IsoDatabase",
    "IsoRouter",
    "IsoCloud",
];

const CATALOG_SAMPLE_SYMBOLS: &[SampleSymbolItem] = &[
    SampleSymbolItem { id: "ms.teams", label: "Microsoft Teams", category: "Microsoft" },
    SampleSymbolItem { id: "ms.outlook", label: "Outlook", category: "Microsoft" },
    SampleSymbolItem { id: "ms.sharepoint", label: "SharePoint", category: "Microsoft" },
    SampleSymbolItem { id: "ms.onedrive", label: "OneDrive", category: "Microsoft" },
    SampleSymbolItem { id: "ms.excel", label: "Excel", category: "Microsoft" },
    SampleSymbolItem { id: "ms.word", label: "Word", category: "Microsoft" },
    SampleSymbolItem { id: "ms.powerpoint", label: "PowerPoint", category: "Microsoft" },
    SampleSymbolItem { id: "ms.powerbi", label: "Power BI", category: "Microsoft" },
    SampleSymbolItem { id: "ms.powerautomate", label: "Power Automate", category: "Microsoft" },
    SampleSymbolItem { id: "ms.copilot", label: "Microsoft Copilot", category: "Microsoft" },
    SampleSymbolItem { id: "ms.defender", label: "Microsoft Defender", category: "Microsoft" },
    SampleSymbolItem { id: "ms.sqlserver", label: "SQL Server", category: "Microsoft" },
    SampleSymbolItem { id: "aws.ec2", label: "AWS EC2", category: "Aws" },
    SampleSymbolItem { id: "aws.lambda", label: "AWS Lambda", category: "Aws" },
    SampleSymbolItem { id: "aws.s3", label: "AWS S3", category: "Aws" },
    SampleSymbolItem { id: "aws.rds", label: "AWS RDS", category: "Aws" },
    SampleSymbolItem { id: "aws.eks", label: "AWS EKS", category: "Aws" },
    SampleSymbolItem { id: "aws.apigw", label: "AWS API Gateway", category: "Aws" },
    SampleSymbolItem { id: "azure.vm", label: "Azure VM", category: "Azure" },
    SampleSymbolItem { id: "azure.aks", label: "Azure AKS", category: "Azure" },
    SampleSymbolItem { id: "azure.functions", label: "Azure Functions", category: "Azure" },
    SampleSymbolItem { id: "azure.sql", label: "Azure SQL", category: "Azure" },
    SampleSymbolItem { id: "gcp.cloudrun", label: "GCP Cloud Run", category: "Gcp" },
    SampleSymbolItem { id: "gcp.gke", label: "GCP GKE", category: "Gcp" },
    SampleSymbolItem { id: "infra.k8s", label: "Kubernetes", category: "InfraDevOps" },
    SampleSymbolItem { id: "infra.docker", label: "Docker", category: "InfraDevOps" },
    SampleSymbolItem { id: "infra.postgres", label: "PostgreSQL", category: "InfraDevOps" },
    SampleSymbolItem { id: "infra.redis", label: "Redis Cache", category: "InfraDevOps" },
    SampleSymbolItem { id: "infra.kafka", label: "Apache Kafka", category: "InfraDevOps" },
    SampleSymbolItem { id: "infra.zookeeper", label: "ZooKeeper", category: "InfraDevOps" },
    SampleSymbolItem { id: "infra.confluent", label: "Confluent", category: "InfraDevOps" },
    SampleSymbolItem { id: "infra.openshift", label: "OpenShift", category: "InfraDevOps" },
    SampleSymbolItem { id: "infra.otel", label: "OpenTelemetry", category: "InfraDevOps" },
    SampleSymbolItem { id: "infra.istio", label: "Istio Mesh", category: "InfraDevOps" },
    SampleSymbolItem { id: "infra.keycloak", label: "Keycloak IdP", category: "InfraDevOps" },
    SampleSymbolItem { id: "infra.spark", label: "Apache Spark", category: "InfraDevOps" },
    SampleSymbolItem { id: "infra.snowflake", label: "Snowflake", category: "InfraDevOps" },
    SampleSymbolItem { id: "wireframe.sketch_pad", label: "Sketch Pad", category: "Wireframes" },
    SampleSymbolItem { id: "tool.github", label: "GitHub", category: "InfraDevOps" },
    SampleSymbolItem { id: "tool.slack", label: "Slack", category: "Standard" },
    SampleSymbolItem { id: "tool.jira", label: "Jira", category: "Standard" },
    SampleSymbolItem { id: "std.user", label: "User", category: "Standard" },
    SampleSymbolItem { id: "std.browser", label: "Web Browser", category: "Standard" },
    SampleSymbolItem { id: "std.ai", label: "AI / LLM", category: "Standard" },
    SampleSymbolItem { id: "iso.cube", label: "2.5D Service Cube", category: "Isometric25D" },
    SampleSymbolItem { id: "iso.server", label: "2.5D Server Tower", category: "Isometric25D" },
    SampleSymbolItem { id: "iso.database", label: "2.5D Database", category: "Isometric25D" },
];

#[derive(Serialize)]
struct AdminConfigResponse {
    config: AdminAppConfig,
    catalog: AdminCatalog,
}

pub async fn public_config(State(state): State<Arc<AppState>>) -> Response {
    let config = state.admin_config.get().await;
    json_no_store(StatusCode::OK, config)
}

pub async fn admin_get_config(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_admin(&state, &headers).await {
        return resp;
    }
    let config = state.admin_config.get().await;
    let body = AdminConfigResponse {
        config,
        catalog: AdminCatalog {
            categories: CATALOG_CATEGORIES,
            edge_animations: CATALOG_EDGE_ANIMATIONS,
            hit_animations: CATALOG_HIT_ANIMATIONS,
            shapes: CATALOG_SHAPES,
            sample_symbols: CATALOG_SAMPLE_SYMBOLS,
        },
    };
    json_no_store(StatusCode::OK, body)
}

pub async fn admin_update_config(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    payload: Result<Json<AdminAppConfig>, JsonRejection>,
) -> Response {
    let (_, admin_sess) = match require_admin(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let Json(mut cfg) = match payload {
        Ok(v) => v,
        Err(_) => {
            return json_no_store(
                StatusCode::BAD_REQUEST,
                serde_json::json!({ "error": "Invalid config JSON" }),
            );
        }
    };
    cfg.sanitize();
    state.admin_config.save(cfg.clone()).await;
    state.log_event(
        "info",
        format!("Admin {} updated app config", admin_sess.user.email),
    );
    state
        .admin_config
        .record_audit(
            &admin_sess.user.email,
            "update_config",
            "app_config",
            format!(
                "disabled_cats={}, disabled_syms={}, global_syms={}, groups={}",
                cfg.disabled_categories.len(),
                cfg.disabled_symbols.len(),
                cfg.global_symbols.len(),
                cfg.symbol_groups.len()
            ),
        )
        .await;
    json_no_store(
        StatusCode::OK,
        serde_json::json!({ "ok": true, "config": cfg }),
    )
}

pub async fn admin_security_posture(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    let (_, admin_sess) = match require_admin(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let is_https = state.auth.oauth.as_ref().is_some_and(|c| c.is_https());
    let oauth_configured = state.auth.oauth.is_some();
    let ai_tokens_total = state.ai_tokens.list_tokens(&admin_sess.user.email, true).len();
    let km_posts = state.km.admin_list_all().await;
    let km_published = km_posts.iter().filter(|p| p.status == "published").count();
    let km_drafts = km_posts.len().saturating_sub(km_published);
    let allowed_domains = std::env::var("ALLOWED_EMAIL_DOMAINS")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let checks = serde_json::json!([
        {
            "id": "https_hsts",
            "label": "TLS / HSTS & __Host- Cookies",
            "status": if is_https { "pass" } else { "warn" },
            "detail": if is_https { "HTTPS public origin active with HSTS (2y) & __Host- Secure cookies" } else { "Running in local HTTP mode (enable HTTPS PUBLIC_BASE_URL for production)" }
        },
        {
            "id": "oauth_pkce",
            "label": "OAuth2 PKCE + Browser Nonce",
            "status": if oauth_configured { "pass" } else { "warn" },
            "detail": if oauth_configured { "Google OAuth2 S256 PKCE + constant-time browser nonce enabled" } else { "Google OAuth not configured (guest mode only)" }
        },
        {
            "id": "csrf_origin",
            "label": "CSRF Origin & Sec-Fetch-Site Guard",
            "status": "pass",
            "detail": "Strict Origin & Sec-Fetch-Site validation on all mutating /api/* and /ws routes"
        },
        {
            "id": "mcp_auth",
            "label": "MCP & AI API Authentication",
            "status": "pass",
            "detail": "Room read/draw/patch/clear tools require Bearer API key or active session"
        },
        {
            "id": "clickjacking",
            "label": "Clickjacking & Embed Isolation",
            "status": "pass",
            "detail": "SAMEORIGIN + frame-ancestors 'self' everywhere; sandboxed framing only on /?embed=1"
        },
        {
            "id": "audit_persistence",
            "label": "Persistent Admin Audit Trail",
            "status": if state.admin_config.is_persistent() { "pass" } else { "warn" },
            "detail": format!("{} recorded entries ({})", state.admin_config.audit_count().await, state.admin_config.store_path_display())
        },
        {
            "id": "domain_policy",
            "label": "Email Domain Restriction",
            "status": if allowed_domains.is_some() { "pass" } else { "info" },
            "detail": allowed_domains.as_deref().map(|d| format!("Restricted to: {d}")).unwrap_or_else(|| "Open to all Google accounts (set ALLOWED_EMAIL_DOMAINS in .env to restrict)".to_string())
        }
    ]);

    json_no_store(
        StatusCode::OK,
        serde_json::json!({
            "checks": checks,
            "summary": {
                "ai_tokens_total": ai_tokens_total,
                "km_posts_total": km_posts.len(),
                "km_published": km_published,
                "km_drafts": km_drafts,
                "audit_entries": state.admin_config.audit_count().await,
            }
        }),
    )
}

pub async fn admin_ai_tokens(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    let (_, admin_sess) = match require_admin(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let tokens = state.ai_tokens.list_tokens(&admin_sess.user.email, true);
    json_no_store(StatusCode::OK, serde_json::json!({ "tokens": tokens }))
}

pub async fn admin_revoke_ai_token(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let (_, admin_sess) = match require_admin(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let clean_id: String = id
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(64)
        .collect();
    if clean_id.is_empty() {
        return json_no_store(
            StatusCode::BAD_REQUEST,
            serde_json::json!({ "error": "Invalid token ID" }),
        );
    }
    match state
        .ai_tokens
        .revoke_token(&clean_id, &admin_sess.user.email, true)
    {
        Ok(true) => {
            state.log_event(
                "warn",
                format!("Admin {} revoked AI token {}", admin_sess.user.email, clean_id),
            );
            state
                .admin_config
                .record_audit(
                    &admin_sess.user.email,
                    "revoke_ai_token",
                    &clean_id,
                    "Revoked AI/MCP API key".to_string(),
                )
                .await;
            json_no_store(StatusCode::OK, serde_json::json!({ "ok": true, "id": clean_id }))
        }
        Ok(false) => json_no_store(
            StatusCode::NOT_FOUND,
            serde_json::json!({ "error": "API key not found" }),
        ),
        Err(e) => json_no_store(StatusCode::FORBIDDEN, serde_json::json!({ "error": e })),
    }
}

pub async fn admin_km_posts(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = require_admin(&state, &headers).await {
        return resp;
    }
    let posts: Vec<serde_json::Value> = state
        .km
        .admin_list_all()
        .await
        .into_iter()
        .map(|p| {
            serde_json::json!({
                "id": p.id,
                "slug": p.slug,
                "title": p.title,
                "status": p.status,
                "author_name": p.author_name,
                "author_email": p.author_email,
                "claps": p.claps,
                "updated_at": p.updated_at,
                "created_at": p.created_at,
            })
        })
        .collect();
    json_no_store(StatusCode::OK, serde_json::json!({ "posts": posts }))
}

#[derive(Deserialize)]
pub struct ModerateKmReq {
    pub action: String,
}

pub async fn admin_moderate_km_post(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    payload: Result<Json<ModerateKmReq>, JsonRejection>,
) -> Response {
    let (_, admin_sess) = match require_admin(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let Json(req) = match payload {
        Ok(v) => v,
        Err(_) => {
            return json_no_store(
                StatusCode::BAD_REQUEST,
                serde_json::json!({ "error": "Invalid moderation payload" }),
            );
        }
    };
    let action = req.action.trim().to_ascii_lowercase();
    match state.km.admin_moderate(&id, &action).await {
        Ok((slug, outcome)) => {
            state.log_event(
                "warn",
                format!(
                    "Admin {} moderated KM story {} ({})",
                    admin_sess.user.email, slug, outcome
                ),
            );
            state
                .admin_config
                .record_audit(
                    &admin_sess.user.email,
                    "moderate_km_post",
                    &slug,
                    format!("Action: {outcome}"),
                )
                .await;
            json_no_store(
                StatusCode::OK,
                serde_json::json!({ "ok": true, "slug": slug, "outcome": outcome }),
            )
        }
        Err(msg) => json_no_store(StatusCode::BAD_REQUEST, serde_json::json!({ "error": msg })),
    }
}
