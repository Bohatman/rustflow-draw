use crate::{
    auth::{extract_session_token, session_id_hash, unix_now, StoredSession},
    validate_room_id, AppState, MAX_CLIENTS_PER_ROOM, MAX_ROOMS,
};
use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Response},
    Json,
};
use serde::Serialize;
use std::sync::{atomic::Ordering, Arc};

const ADMIN_HTML: &str = include_str!("../assets/admin.html");
const DEFAULT_ADMIN_EMAIL: &str = "work.puttipong@gmail.com";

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
                 <p><a href='/'>Return to Bohat Draw.io</a></p>\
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

    json_no_store(StatusCode::OK, serde_json::json!({ "ok": true }))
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
