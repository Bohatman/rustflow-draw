//! 100% pure Rust `std` server implementation for Bohat Draw.io realtime collaboration & drive API.

pub mod auth;
pub mod drive;

use auth::{AuthStore, SESSION_COOKIE};
use drive::{ensure_root_folder, drive_err_response, drive_net_err_response, require_session, DriveFileObj};
use rustflow_collab_protocol::{
    ClientMsg, DuelInfo, PeerInfo, ServerMsg, DriveItem, DriveListResponse,
    AuthMeResponse, UserProfile,
};
use rustflow_stdx::{
    encoding::url_encode,
    http_ws::{
        read_http_request, read_ws_frame, serve_static_file, upgrade_websocket, write_ws_frame,
        HttpRequest, HttpResponse, WsOpcode,
    },
    https_client::https_request,
    json::{parse_json, to_json_string, JsonValue},
};
use std::{
    collections::HashMap,
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        Arc, RwLock as StdRwLock,
    },
    thread,
    time::{Duration, Instant},
};

const DUEL_DURATION_MS: u64 = 5_000;
const ROOT_FOLDER_NAME: &str = "Bohat Draw.io";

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
            port: 6130,
            static_dir: PathBuf::from("dist-wasm"),
        }
    }
}

pub struct RoomSession {
    pub peers: HashMap<String, PeerInfo>,
    pub client_writers: HashMap<String, TcpStream>,
    pub locks: HashMap<u64, String>, // item_id -> peer_id
    pub duel: Option<ActiveDuel>,
    pub last_snapshot: Option<String>,
}

pub struct ActiveDuel {
    pub info: DuelInfo,
    pub deadline: Instant,
}

pub struct AppState {
    pub config: ServerConfig,
    pub started_at: Instant,
    pub auth: AuthStore,
    pub rooms: StdRwLock<HashMap<String, RoomSession>>,
}

impl AppState {
    pub fn new(config: ServerConfig) -> Self {
        Self {
            config,
            started_at: Instant::now(),
            auth: AuthStore::new(),
            rooms: StdRwLock::new(HashMap::new()),
        }
    }
}

/// Bind the HTTP/WS listener and start background duel ticker + accept loop.
/// Returns the bound `SocketAddr` (useful when `config.port == 0` in tests).
pub fn spawn_server(config: ServerConfig) -> std::io::Result<(std::net::SocketAddr, Arc<AppState>)> {
    let bind_addr = format!("{}:{}", config.host, config.port);
    let listener = TcpListener::bind(&bind_addr)?;
    let local_addr = listener.local_addr()?;

    let state = Arc::new(AppState::new(config));

    // Spawn background 100ms Ownership Duel ticker thread
    {
        let state_clone = Arc::clone(&state);
        thread::spawn(move || {
            loop {
                thread::sleep(Duration::from_millis(100));
                tick_duels(&state_clone);
            }
        });
    }

    {
        let state_clone = Arc::clone(&state);
        thread::spawn(move || {
            for stream_result in listener.incoming() {
                match stream_result {
                    Ok(mut stream) => {
                        let st = Arc::clone(&state_clone);
                        thread::spawn(move || {
                            if let Err(e) = handle_connection(&mut stream, &st) {
                                let _ = e;
                            }
                        });
                    }
                    Err(_) => continue,
                }
            }
        });
    }

    Ok((local_addr, state))
}

pub fn run_server_with_listener(
    listener: std::net::TcpListener,
    config: ServerConfig,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let bind_addr = listener.local_addr()?;
    println!("rustflow-server listening on http://{} (pure std zero-deps)", bind_addr);

    let state = Arc::new(AppState::new(config));

    // Spawn background 100ms Ownership Duel ticker thread
    {
        let state_clone = Arc::clone(&state);
        thread::spawn(move || {
            loop {
                thread::sleep(Duration::from_millis(100));
                tick_duels(&state_clone);
            }
        });
    }

    for stream_result in listener.incoming() {
        match stream_result {
            Ok(mut stream) => {
                let state_clone = Arc::clone(&state);
                thread::spawn(move || {
                    if let Err(e) = handle_connection(&mut stream, &state_clone) {
                        let _ = e;
                    }
                });
            }
            Err(_) => continue,
        }
    }

    Ok(())
}

pub fn run_server_sync(config: ServerConfig) -> std::io::Result<()> {
    let bind_addr = format!("{}:{}", config.host, config.port);
    let listener = TcpListener::bind(&bind_addr)?;
    run_server_with_listener(listener, config).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))
}

pub async fn run_server(config: ServerConfig) -> std::io::Result<()> {
    run_server_sync(config)
}

fn tick_duels(state: &AppState) {
    let mut rooms = match state.rooms.write() {
        Ok(r) => r,
        Err(_) => return,
    };

    let now = Instant::now();
    for (_room_id, room) in rooms.iter_mut() {
        if let Some(duel) = &mut room.duel {
            if now >= duel.deadline {
                let winner_id = if duel.info.challenger_taps > duel.info.defender_taps {
                    Some(duel.info.challenger_id.clone())
                } else if duel.info.defender_taps > duel.info.challenger_taps {
                    Some(duel.info.defender_id.clone())
                } else {
                    None
                };

                let item_id = duel.info.item_id;
                let final_owner = if let Some(wid) = winner_id {
                    Some(wid)
                } else {
                    Some(duel.info.defender_id.clone())
                };

                if let Some(fo) = &final_owner {
                    room.locks.insert(item_id, fo.clone());
                }

                let winner_name = if final_owner.as_ref() == Some(&duel.info.challenger_id) {
                    duel.info.challenger_name.clone()
                } else {
                    duel.info.defender_name.clone()
                };

                let locks_msg = ServerMsg::Locks {
                    locks: room.locks.clone(),
                };
                let locks_json = locks_msg.to_json_string();

                let end_msg = ServerMsg::DuelEnded {
                    item_id,
                    winner_id: final_owner.unwrap_or(duel.info.defender_id.clone()),
                    winner_name,
                    challenger_taps: duel.info.challenger_taps,
                    defender_taps: duel.info.defender_taps,
                };
                let json_txt = end_msg.to_json_string();

                room.duel = None;
                broadcast_room(room, &locks_json, None);
                broadcast_room(room, &json_txt, None);
            } else {
                duel.info.remaining_ms = duel.deadline.duration_since(now).as_millis() as u64;
                let tick_msg = ServerMsg::DuelTick { duel: duel.info.clone() };
                let json_txt = tick_msg.to_json_string();
                broadcast_room(room, &json_txt, None);
            }
        }
    }
}

fn broadcast_room(room: &mut RoomSession, json_txt: &str, skip_peer_id: Option<&str>) {
    let mut dead_peers = Vec::new();
    for (pid, writer) in &mut room.client_writers {
        if let Some(skip) = skip_peer_id {
            if skip == pid {
                continue;
            }
        }
        if let Err(_) = write_ws_frame(writer, WsOpcode::Text, json_txt.as_bytes(), None) {
            dead_peers.push(pid.clone());
        }
    }
    for dp in dead_peers {
        room.client_writers.remove(&dp);
        room.peers.remove(&dp);
    }
}

fn handle_connection(stream: &mut TcpStream, state: &Arc<AppState>) -> Result<(), String> {
    let req = match read_http_request(stream, 16 * 1024 * 1024) {
        Ok(Some(r)) => r,
        Ok(None) => return Ok(()),
        Err(e) => return Err(e),
    };

    if req.path == "/healthz" || req.path == "/api/version" {
        let mut obj = JsonValue::obj();
        obj.insert("status", JsonValue::Str("ok".into()));
        obj.insert("service", JsonValue::Str("bohat-drawio".into()));
        obj.insert("engine", JsonValue::Str("pure-rust-std-zero-deps".into()));
        obj.insert("version", JsonValue::Str(env!("CARGO_PKG_VERSION").into()));
        obj.insert("port", JsonValue::Number(state.config.port as f64));
        obj.insert(
            "uptimeSec",
            JsonValue::Number(state.started_at.elapsed().as_secs() as f64),
        );
        let resp = HttpResponse::json(200, to_json_string(&obj))
            .header("cache-control", "no-store");
        return resp.write_to(stream).map_err(|e| e.to_string());
    }

    if req.path == "/api/auth/me" {
        let resp = handle_auth_me(&req, state);
        return resp.write_to(stream).map_err(|e| e.to_string());
    }

    if req.path == "/api/auth/google/login" {
        let resp = handle_google_login(&req, state);
        return resp.write_to(stream).map_err(|e| e.to_string());
    }

    if req.path == "/api/auth/google/callback" {
        let resp = handle_google_callback(&req, state);
        return resp.write_to(stream).map_err(|e| e.to_string());
    }

    if req.path == "/api/auth/logout" {
        let resp = handle_logout(&req, state);
        return resp.write_to(stream).map_err(|e| e.to_string());
    }

    if req.path.starts_with("/api/drive/") {
        let resp = handle_drive_api(&req, state);
        return resp.write_to(stream).map_err(|e| e.to_string());
    }

    if req.is_websocket_upgrade() && req.path == "/ws" {
        return handle_websocket(req, stream, state);
    }

    let resp = serve_static_file(&state.config.static_dir, &req.path);
    resp.write_to(stream).map_err(|e| e.to_string())
}

fn handle_auth_me(req: &HttpRequest, state: &AppState) -> HttpResponse {
    let tok = auth::extract_session_token(&req.headers);
    let mut authenticated = false;
    let mut user = None;

    if let Some(t) = tok {
        if let Some(sess) = state.auth.get_valid_session(&t) {
            authenticated = true;
            user = Some(sess.user);
        }
    }

    let auth_me = AuthMeResponse {
        authenticated,
        user,
        google_enabled: state.auth.oauth.is_some(),
    };
    HttpResponse::json(200, to_json_string(&auth_me.to_json_value()))
}

fn handle_google_login(req: &HttpRequest, state: &AppState) -> HttpResponse {
    let Some(cfg) = &state.auth.oauth else {
        return HttpResponse::text(400, "Google OAuth is not configured on this server");
    };
    let verifier = auth::random_token_b64(32);
    let challenge = auth::pkce_code_challenge(&verifier);
    let state_token = auth::random_token_b64(16);

    {
        if let Ok(mut guard) = state.auth.pending.write() {
            guard.insert(
                state_token.clone(),
                auth::PendingOAuthState {
                    code_verifier: verifier,
                    native_port: req.query_param("native_port").and_then(|v| v.parse().ok()),
                    created_at: auth::unix_now(),
                },
            );
        }
    }

    let auth_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope={}&state={}&code_challenge={}&code_challenge_method=S256&access_type=offline&prompt=consent",
        url_encode(&cfg.client_id),
        url_encode(&cfg.redirect_uri()),
        url_encode("https://www.googleapis.com/auth/drive.file https://www.googleapis.com/auth/userinfo.profile https://www.googleapis.com/auth/userinfo.email"),
        url_encode(&state_token),
        url_encode(&challenge)
    );

    HttpResponse::redirect(&auth_url)
}

fn handle_google_callback(req: &HttpRequest, state: &AppState) -> HttpResponse {
    let code = req.query_param("code").unwrap_or_default();
    let state_param = req.query_param("state").unwrap_or_default();
    if code.is_empty() || state_param.is_empty() {
        return HttpResponse::text(400, "Missing code or state in Google OAuth callback");
    }

    let pending_state = {
        let mut guard = match state.auth.pending.write() {
            Ok(g) => g,
            Err(_) => return HttpResponse::text(500, "Lock error"),
        };
        guard.remove(&state_param)
    };

    let Some(_pending) = pending_state else {
        return HttpResponse::text(400, "Invalid or expired OAuth state");
    };

    let Some(cfg) = &state.auth.oauth else {
        return HttpResponse::text(400, "Google OAuth not configured");
    };

    let token_body = format!(
        "code={}&client_id={}&client_secret={}&redirect_uri={}&grant_type=authorization_code",
        url_encode(&code),
        url_encode(&cfg.client_id),
        url_encode(&cfg.client_secret),
        url_encode(&cfg.redirect_uri())
    );

    let token_resp = match https_request(
        "POST",
        "https://oauth2.googleapis.com/token",
        &[("content-type", "application/x-www-form-urlencoded")],
        Some(token_body.as_bytes()),
    ) {
        Ok(r) => r,
        Err(e) => return HttpResponse::text(400, &format!("OAuth token exchange error: {e}")),
    };

    if token_resp.status != 200 {
        return HttpResponse::text(400, &format!("OAuth token exchange failed ({}): {}", token_resp.status, token_resp.text()));
    }

    let token_json = match parse_json(&token_resp.text()) {
        Ok(j) => j,
        Err(e) => return HttpResponse::text(400, &format!("OAuth token parse error: {e}")),
    };

    let access_token = token_json.get_str("access_token").unwrap_or("").to_string();
    let refresh_token = token_json.get_str("refresh_token").map(|s| s.to_string());
    let expires_in = token_json.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3500);

    let profile_resp = match https_request(
        "GET",
        "https://www.googleapis.com/oauth2/v2/userinfo",
        &[("authorization", &format!("Bearer {}", access_token))],
        None,
    ) {
        Ok(r) => r,
        Err(e) => return HttpResponse::text(400, &format!("Userinfo error: {e}")),
    };

    let profile_json = match parse_json(&profile_resp.text()) {
        Ok(j) => j,
        Err(e) => return HttpResponse::text(400, &format!("Userinfo parse error: {e}")),
    };

    let google_id = profile_json.get_str("id").unwrap_or("12345").to_string();
    let name = profile_json.get_str("name").unwrap_or("Bohat User").to_string();
    let email = profile_json.get_str("email").unwrap_or("user@example.com").to_string();
    let picture = profile_json.get_str("picture").map(|s| s.to_string());

    let user_profile = UserProfile {
        id: google_id,
        name,
        email,
        avatar_url: picture,
    };

    let session_token = auth::random_token_b64(32);
    let stored = auth::StoredSession {
        token: session_token.clone(),
        user: user_profile,
        access_token,
        refresh_token,
        expires_at: auth::unix_now() + expires_in,
        root_folder_id: None,
        root_folder_name: None,
    };

    {
        if let Ok(mut guard) = state.auth.sessions.write() {
            guard.insert(session_token.clone(), stored);
        }
    }
    state.auth.persist();

    let cookie_val = format!(
        "{}={}; Path=/; HttpOnly; SameSite=Lax; Max-Age=2592000{}",
        SESSION_COOKIE,
        session_token,
        if cfg.is_https() { "; Secure" } else { "" }
    );

    HttpResponse::new(302)
        .header("location", "/")
        .header("set-cookie", &cookie_val)
}

fn handle_logout(req: &HttpRequest, state: &AppState) -> HttpResponse {
    let tok = auth::extract_session_token(&req.headers);
    if let Some(t) = tok {
        if let Ok(mut guard) = state.auth.sessions.write() {
            guard.remove(&t);
        }
        state.auth.persist();
    }
    let cookie_val = format!("{}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0", SESSION_COOKIE);
    HttpResponse::json(200, r#"{"ok":true}"#)
        .header("set-cookie", &cookie_val)
}

fn handle_drive_api(req: &HttpRequest, state: &AppState) -> HttpResponse {
    let (tok, sess) = match require_session(state, &req.headers) {
        Ok(v) => v,
        Err(resp) => return resp,
    };

    let root_id = match ensure_root_folder(state, &tok, &sess) {
        Ok(id) => id,
        Err(err) => return drive_net_err_response(err),
    };

    if req.path == "/api/drive/list" {
        let folder_id = req.query_param("folder_id").filter(|s| !s.trim().is_empty()).unwrap_or(root_id.clone());
        let safe_id = folder_id.replace('\'', "");
        let q = format!("'{}' in parents and trashed = false", safe_id);
        let url = format!(
            "https://www.googleapis.com/drive/v3/files?q={}&orderBy=folder,name&fields=files(id,name,mimeType,parents,modifiedTime,size)&pageSize=200",
            url_encode(&q)
        );

        let resp = match https_request(
            "GET",
            &url,
            &[("authorization", &format!("Bearer {}", sess.access_token))],
            None,
        ) {
            Ok(r) => r,
            Err(e) => return drive_net_err_response(e),
        };

        if resp.status != 200 {
            return drive_err_response(resp.status, "Drive list failed", &resp.text());
        }

        let json_val = match parse_json(&resp.text()) {
            Ok(j) => j,
            Err(e) => return drive_net_err_response(e),
        };

        let mut items = Vec::new();
        if let Some(JsonValue::Array(files)) = json_val.get("files") {
            for f in files {
                if let Ok(fo) = DriveFileObj::from_json_value(f) {
                    let is_folder = fo.mime_type == "application/vnd.google-apps.folder";
                    items.push(DriveItem {
                        id: fo.id,
                        name: fo.name,
                        is_folder,
                        parent_id: Some(folder_id.clone()),
                        modified_time: fo.modified_time,
                        size_bytes: fo.size.and_then(|s| s.parse().ok()),
                    });
                }
            }
        }

        let list_resp = DriveListResponse {
            root_folder_id: root_id,
            root_folder_name: sess.root_folder_name.clone().unwrap_or(ROOT_FOLDER_NAME.to_string()),
            current_folder_id: folder_id,
            items,
        };
        return HttpResponse::json(200, to_json_string(&list_resp.to_json_value()));
    }

    if req.path == "/api/drive/root" {
        let mut obj = JsonValue::obj();
        obj.insert("root_folder_id", JsonValue::Str(root_id));
        obj.insert("root_folder_name", JsonValue::Str(sess.root_folder_name.unwrap_or(ROOT_FOLDER_NAME.to_string())));
        return HttpResponse::json(200, to_json_string(&obj));
    }

    HttpResponse::text(404, "Not Found")
}

fn handle_websocket(req: HttpRequest, stream: &mut TcpStream, state: &Arc<AppState>) -> Result<(), String> {
    upgrade_websocket(&req, stream)?;

    let room_id = req.query_param("room").filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "default-room".into());
    let peer_name = req.query_param("name").filter(|s| !s.trim().is_empty()).unwrap_or_else(|| format!("User-{}", auth::random_token_b64(3)));
    let peer_color = req.query_param("color").filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "#3B82F6".into());
    let peer_id = auth::random_token_b64(6);

    let peer_info = PeerInfo {
        id: peer_id.clone(),
        name: peer_name,
        color: peer_color,
        cursor: None,
    };

    let snapshot_to_send = {
        let mut rooms = state.rooms.write().map_err(|e| e.to_string())?;
        let room = rooms.entry(room_id.clone()).or_insert_with(|| RoomSession {
            peers: HashMap::new(),
            client_writers: HashMap::new(),
            locks: HashMap::new(),
            duel: None,
            last_snapshot: None,
        });

        let snap = room.last_snapshot.clone();
        room.peers.insert(peer_id.clone(), peer_info.clone());
        room.client_writers.insert(peer_id.clone(), stream.try_clone().map_err(|e| e.to_string())?);
        snap
    };

    let welcome = ServerMsg::Welcome {
        client_id: peer_id.clone(),
        room_id: room_id.clone(),
        peers: {
            let rooms = state.rooms.read().unwrap();
            if let Some(r) = rooms.get(&room_id) {
                r.peers.values().cloned().collect()
            } else {
                vec![peer_info.clone()]
            }
        },
        locks: {
            let rooms = state.rooms.read().unwrap();
            if let Some(r) = rooms.get(&room_id) {
                r.locks.clone()
            } else {
                HashMap::new()
            }
        },
        snapshot: snapshot_to_send,
    };
    write_ws_frame(stream, WsOpcode::Text, welcome.to_json_string().as_bytes(), None).map_err(|e| e.to_string())?;

    let peers_msg = ServerMsg::Peers {
        peers: {
            let rooms = state.rooms.read().unwrap();
            if let Some(r) = rooms.get(&room_id) {
                r.peers.values().cloned().collect()
            } else {
                vec![peer_info.clone()]
            }
        },
    };
    let peers_json = peers_msg.to_json_string();
    {
        if let Ok(mut rooms) = state.rooms.write() {
            if let Some(room) = rooms.get_mut(&room_id) {
                broadcast_room(room, &peers_json, None);
            }
        }
    }

    loop {
        let frame = match read_ws_frame(stream) {
            Ok(f) => f,
            Err(_) => break,
        };

        if frame.opcode == WsOpcode::Close {
            break;
        }
        if frame.opcode == WsOpcode::Ping {
            let _ = write_ws_frame(stream, WsOpcode::Pong, &frame.payload, None);
            continue;
        }

        if frame.opcode == WsOpcode::Text {
            let text_str = String::from_utf8_lossy(&frame.payload);
            let client_msg = match ClientMsg::from_json_str(&text_str) {
                Ok(m) => m,
                Err(_) => continue,
            };

            let mut rooms_guard = match state.rooms.write() {
                Ok(g) => g,
                Err(_) => break,
            };
            let room = match rooms_guard.get_mut(&room_id) {
                Some(r) => r,
                None => break,
            };

            match client_msg {
                ClientMsg::Join { name, color } => {
                    if let Some(p) = room.peers.get_mut(&peer_id) {
                        let clean_name = name.trim();
                        if !clean_name.is_empty() {
                            p.name = clean_name.chars().take(24).collect();
                        }
                        if !color.trim().is_empty() {
                            p.color = color.trim().chars().take(16).collect();
                        }
                    }
                    let peers_msg = ServerMsg::Peers {
                        peers: room.peers.values().cloned().collect(),
                    };
                    let json = peers_msg.to_json_string();
                    broadcast_room(room, &json, None);
                }
                ClientMsg::Cursor { x, y } => {
                    if let Some(p) = room.peers.get_mut(&peer_id) {
                        p.cursor = Some([x, y]);
                    }
                    let cursor_msg = ServerMsg::Cursor {
                        client_id: peer_id.clone(),
                        x,
                        y,
                    };
                    let json = cursor_msg.to_json_string();
                    broadcast_room(room, &json, Some(&peer_id));
                }
                ClientMsg::Snapshot { scene_json } => {
                    let snapshot_msg = ServerMsg::Snapshot {
                        sender_id: peer_id.clone(),
                        scene_json: scene_json.clone(),
                    };
                    room.last_snapshot = Some(scene_json);
                    let json = snapshot_msg.to_json_string();
                    broadcast_room(room, &json, Some(&peer_id));
                }
                ClientMsg::Lock { item_id } => {
                    let can_lock = match room.locks.get(&item_id) {
                        None => true,
                        Some(owner) => owner == &peer_id || !room.peers.contains_key(owner),
                    };
                    if can_lock {
                        room.locks.insert(item_id, peer_id.clone());
                        let locks_msg = ServerMsg::Locks {
                            locks: room.locks.clone(),
                        };
                        let json = locks_msg.to_json_string();
                        broadcast_room(room, &json, None);
                    }
                }
                ClientMsg::Unlock { item_id } => {
                    if room.locks.get(&item_id) == Some(&peer_id) {
                        room.locks.remove(&item_id);
                        let locks_msg = ServerMsg::Locks {
                            locks: room.locks.clone(),
                        };
                        let json = locks_msg.to_json_string();
                        broadcast_room(room, &json, None);
                    }
                }
                ClientMsg::DuelStart { item_id, item_label } => {
                    let current_holder = room.locks.get(&item_id).cloned();
                    let defender_id = current_holder.unwrap_or_else(|| peer_id.clone());
                    if defender_id != peer_id {
                        let challenger_info = room.peers.get(&peer_id).cloned().unwrap_or(peer_info.clone());
                        let defender_info = room.peers.get(&defender_id).cloned().unwrap_or(challenger_info.clone());

                        let duel_info = DuelInfo {
                            item_id,
                            item_label,
                            challenger_id: peer_id.clone(),
                            challenger_name: challenger_info.name,
                            challenger_color: challenger_info.color,
                            defender_id: defender_id.clone(),
                            defender_name: defender_info.name,
                            defender_color: defender_info.color,
                            challenger_taps: 0,
                            defender_taps: 0,
                            remaining_ms: DUEL_DURATION_MS,
                        };

                        room.duel = Some(ActiveDuel {
                            info: duel_info.clone(),
                            deadline: Instant::now() + Duration::from_millis(DUEL_DURATION_MS),
                        });

                        let duel_started = ServerMsg::DuelStarted { duel: duel_info };
                        let json = duel_started.to_json_string();
                        broadcast_room(room, &json, None);
                    }
                }
                ClientMsg::DuelMash { item_id: _ } => {
                    if let Some(duel) = &mut room.duel {
                        if duel.info.challenger_id == peer_id {
                            duel.info.challenger_taps += 1;
                        } else if duel.info.defender_id == peer_id {
                            duel.info.defender_taps += 1;
                        }
                        let tick_msg = ServerMsg::DuelTick { duel: duel.info.clone() };
                        let json = tick_msg.to_json_string();
                        broadcast_room(room, &json, None);
                    }
                }
            }
        }
    }

    {
        if let Ok(mut rooms) = state.rooms.write() {
            if let Some(room) = rooms.get_mut(&room_id) {
                room.peers.remove(&peer_id);
                room.client_writers.remove(&peer_id);
                let mut locks_to_remove = Vec::new();
                for (item_id, holder) in &room.locks {
                    if holder == &peer_id {
                        locks_to_remove.push(*item_id);
                    }
                }
                for item_id in locks_to_remove {
                    room.locks.remove(&item_id);
                }

                let locks_msg = ServerMsg::Locks { locks: room.locks.clone() };
                let locks_json = locks_msg.to_json_string();
                broadcast_room(room, &locks_json, None);

                let peers_msg = ServerMsg::Peers {
                    peers: room.peers.values().cloned().collect(),
                };
                let peers_json = peers_msg.to_json_string();
                broadcast_room(room, &peers_json, None);
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustflow_stdx::http_ws::ws_connect_local;
    use std::io::Write;

    #[test]
    fn ws_two_client_lock_and_duel_flow() {
        let cfg = ServerConfig {
            host: "127.0.0.1".into(),
            port: 0,
            static_dir: PathBuf::from("."),
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let state = Arc::new(AppState::new(cfg));
        let state_clone = Arc::clone(&state);

        let _server_thread = thread::spawn(move || {
            for stream_res in listener.incoming() {
                if let Ok(mut stream) = stream_res {
                    let st = Arc::clone(&state_clone);
                    thread::spawn(move || {
                        let _ = handle_connection(&mut stream, &st);
                    });
                }
            }
        });

        let url_path = format!("/ws?room=test-duel");
        let mut ws1 = ws_connect_local(&format!("127.0.0.1:{}", addr.port()), &url_path).unwrap();
        let mut ws2 = ws_connect_local(&format!("127.0.0.1:{}", addr.port()), &url_path).unwrap();

        let _ = read_ws_frame(&mut ws1).unwrap();
        let _ = read_ws_frame(&mut ws2).unwrap();
        let _ = read_ws_frame(&mut ws1).unwrap();

        let lock_client_msg = ClientMsg::Lock { item_id: 99 };
        let mask1 = Some([0x11, 0x22, 0x33, 0x44]);
        write_ws_frame(&mut ws1, WsOpcode::Text, lock_client_msg.to_json_string().as_bytes(), mask1).unwrap();

        thread::sleep(Duration::from_millis(50));

        let duel_client_msg = ClientMsg::DuelStart {
            item_id: 99,
            item_label: "Core Node".into(),
        };
        let mask2 = Some([0x55, 0x66, 0x77, 0x88]);
        write_ws_frame(&mut ws2, WsOpcode::Text, duel_client_msg.to_json_string().as_bytes(), mask2).unwrap();

        let mut saw_duel_started = false;
        for _ in 0..20 {
            if let Ok(frame) = read_ws_frame(&mut ws1) {
                if frame.opcode == WsOpcode::Text {
                    if let Ok(ServerMsg::DuelStarted { duel }) = ServerMsg::from_json_str(&String::from_utf8_lossy(&frame.payload)) {
                        assert_eq!(duel.item_id, 99);
                        saw_duel_started = true;
                        break;
                    }
                }
            }
        }
        assert!(saw_duel_started, "expected DuelStarted broadcast");
    }

    #[test]
    fn auth_me_guest_and_drive_requires_auth() {
        let challenge = auth::pkce_code_challenge("test_verifier_12345");
        assert!(!challenge.is_empty());

        let cfg = ServerConfig {
            host: "127.0.0.1".into(),
            port: 0,
            static_dir: PathBuf::from("."),
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let state = Arc::new(AppState::new(cfg));
        let state_clone = Arc::clone(&state);

        let _server_thread = thread::spawn(move || {
            for stream_res in listener.incoming() {
                if let Ok(mut stream) = stream_res {
                    let st = Arc::clone(&state_clone);
                    thread::spawn(move || {
                        let _ = handle_connection(&mut stream, &st);
                    });
                }
            }
        });

        let mut client = TcpStream::connect(addr).unwrap();
        let req_me = "GET /api/auth/me HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
        client.write_all(req_me.as_bytes()).unwrap();

        let req_res = read_http_request(&mut client, 1024).unwrap().unwrap();
        let me_resp = handle_auth_me(&req_res, &state);
        assert_eq!(me_resp.status, 200);

        let mut client2 = TcpStream::connect(addr).unwrap();
        let req_drive = "GET /api/drive/list HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
        client2.write_all(req_drive.as_bytes()).unwrap();
        let req_drive_res = read_http_request(&mut client2, 1024).unwrap().unwrap();
        let drive_resp = handle_drive_api(&req_drive_res, &state);
        assert_eq!(drive_resp.status, 401);
    }
}
