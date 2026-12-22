use crate::AppState;
use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
    Json,
};
use base64::Engine;
use rand::RngCore;
use rustflow_collab_protocol::{AuthMeResponse, UserProfile};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::{Mutex, RwLock};

pub const SESSION_COOKIE: &str = "bohat_session";
pub const HOST_SESSION_COOKIE: &str = "__Host-bohat_session";
pub const OAUTH_NONCE_COOKIE: &str = "bohat_oauth_nonce";
pub const HOST_OAUTH_NONCE_COOKIE: &str = "__Host-bohat_oauth_nonce";
const SESSION_TTL_SECS: u64 = 30 * 86_400;
const MAX_SESSIONS: usize = 5_000;
const MAX_UPSTREAM_ERR_BYTES: usize = 4096;
const MAX_OAUTH_JSON_BYTES: usize = 256 * 1024;

pub(crate) enum ReadBoundedError {
    TooLarge,
    Network(String),
}

pub(crate) async fn read_response_bounded(
    mut resp: reqwest::Response,
    max_bytes: usize,
) -> Result<Vec<u8>, ReadBoundedError> {
    if let Some(len) = resp.content_length() {
        if len > max_bytes as u64 {
            return Err(ReadBoundedError::TooLarge);
        }
    }
    let mut buf = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| ReadBoundedError::Network(e.to_string()))?
    {
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return Err(ReadBoundedError::TooLarge);
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(buf)
}

pub(crate) async fn read_error_body_bounded(resp: reqwest::Response) -> String {
    match read_response_bounded(resp, MAX_UPSTREAM_ERR_BYTES).await {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(ReadBoundedError::TooLarge) => {
            format!("<upstream error body exceeded {MAX_UPSTREAM_ERR_BYTES} bytes>")
        }
        Err(ReadBoundedError::Network(e)) => format!("<failed to read upstream error: {e}>"),
    }
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[derive(Debug, Clone)]
pub struct GoogleOAuthConfig {
    pub client_id: String,
    pub client_secret: String,
    pub public_base_url: String,
}

impl GoogleOAuthConfig {
    pub fn from_env() -> Option<Self> {
        let client_id = std::env::var("GOOGLE_CLIENT_ID").ok()?.trim().to_string();
        let client_secret = std::env::var("GOOGLE_CLIENT_SECRET").ok()?.trim().to_string();
        if client_id.is_empty() || client_secret.is_empty() {
            return None;
        }
        let port = std::env::var("PORT").unwrap_or_else(|_| "6129".to_string());
        let public_base_url = std::env::var("PUBLIC_BASE_URL")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("http://localhost:{port}"));
        Some(Self {
            client_id,
            client_secret,
            public_base_url,
        })
    }

    pub fn redirect_uri(&self) -> String {
        format!("{}/api/auth/google/callback", self.public_base_url)
    }

    pub fn is_https(&self) -> bool {
        self.public_base_url.starts_with("https://")
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredSession {
    pub token: String,
    pub user: UserProfile,
    #[serde(default = "default_true")]
    pub email_verified: bool,
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: u64,
    #[serde(default)]
    pub session_expires_at: u64,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub last_seen: u64,
    pub root_folder_id: Option<String>,
    #[serde(default)]
    pub root_folder_name: Option<String>,
}

impl StoredSession {
    pub fn effective_session_expires_at(&self) -> u64 {
        if self.session_expires_at == 0 {
            self.expires_at.saturating_add(SESSION_TTL_SECS)
        } else {
            self.session_expires_at
        }
    }
}

#[derive(Debug, Clone)]
pub struct PendingOAuthState {
    pub code_verifier: String,
    pub browser_nonce: String,
    pub native_port: Option<u16>,
    pub next_path: Option<String>,
    pub created_at: u64,
}

pub struct AuthStore {
    pub oauth: Option<GoogleOAuthConfig>,
    pub http: reqwest::Client,
    pub sessions: RwLock<HashMap<String, StoredSession>>,
    pub pending: RwLock<HashMap<String, PendingOAuthState>>,
    pub store_path: PathBuf,
    persist_lock: Mutex<()>,
    refresh_lock: Mutex<()>,
}

impl AuthStore {
    pub fn new() -> Self {
        let store_path = std::env::var("BOHAT_SESSION_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/sessions.json"));
        let loaded = std::fs::read_to_string(&store_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<HashMap<String, StoredSession>>(&raw).ok())
            .unwrap_or_default();
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            oauth: GoogleOAuthConfig::from_env(),
            http,
            sessions: RwLock::new(loaded),
            pending: RwLock::new(HashMap::new()),
            store_path,
            persist_lock: Mutex::new(()),
            refresh_lock: Mutex::new(()),
        }
    }

    pub async fn persist(&self) {
        let _lock = self.persist_lock.lock().await;
        let snapshot_raw = {
            let guard = self.sessions.read().await;
            serde_json::to_string_pretty(&*guard).ok()
        };
        let Some(raw) = snapshot_raw else {
            return;
        };
        let store_path = self.store_path.clone();
        let _ = tokio::task::spawn_blocking(move || {
            if let Some(parent) = store_path.parent() {
                let _ = std::fs::create_dir_all(parent);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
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

    pub async fn get_valid_session(&self, token: &str) -> Option<StoredSession> {
        let current = {
            let guard = self.sessions.read().await;
            guard.get(token).cloned()?
        };
        let now = unix_now();
        if current.effective_session_expires_at() <= now {
            self.sessions.write().await.remove(token);
            self.persist().await;
            return None;
        }
        if current.expires_at > now + 60 {
            if now.saturating_sub(current.last_seen) >= 60 {
                let mut guard = self.sessions.write().await;
                if let Some(entry) = guard.get_mut(token) {
                    if now.saturating_sub(entry.last_seen) >= 60 {
                        entry.last_seen = now;
                    }
                    return Some(entry.clone());
                }
            }
            return Some(current);
        }

        let _refresh_guard = self.refresh_lock.lock().await;
        let current = {
            let guard = self.sessions.read().await;
            guard.get(token).cloned()?
        };
        let now = unix_now();
        if current.effective_session_expires_at() <= now {
            self.sessions.write().await.remove(token);
            drop(_refresh_guard);
            self.persist().await;
            return None;
        }
        if current.expires_at > now + 60 {
            if now.saturating_sub(current.last_seen) >= 60 {
                let mut guard = self.sessions.write().await;
                if let Some(entry) = guard.get_mut(token) {
                    if now.saturating_sub(entry.last_seen) >= 60 {
                        entry.last_seen = now;
                    }
                    return Some(entry.clone());
                }
            }
            return Some(current);
        }

        let refresh = current.refresh_token.clone()?;
        let cfg = self.oauth.as_ref()?;
        let refreshed = self.refresh_access_token(cfg, &refresh).await.ok()?;
        let updated = {
            let mut guard = self.sessions.write().await;
            let entry = guard.get_mut(token)?;
            let now = unix_now();
            entry.access_token = refreshed.access_token;
            entry.expires_at = now + refreshed.expires_in.unwrap_or(3500);
            if now.saturating_sub(entry.last_seen) >= 60 {
                entry.last_seen = now;
            }
            if let Some(rt) = refreshed.refresh_token {
                entry.refresh_token = Some(rt);
            }
            entry.clone()
        };
        drop(_refresh_guard);
        self.persist().await;
        Some(updated)
    }

    pub async fn set_root_folder(
        &self,
        token: &str,
        folder_id: Option<String>,
        folder_name: Option<String>,
    ) {
        {
            let mut guard = self.sessions.write().await;
            if let Some(sess) = guard.get_mut(token) {
                sess.root_folder_id = folder_id;
                sess.root_folder_name = folder_name;
            }
        }
        self.persist().await;
    }

    async fn refresh_access_token(
        &self,
        cfg: &GoogleOAuthConfig,
        refresh_token: &str,
    ) -> Result<GoogleTokenResponse, String> {
        let resp = self
            .http
            .post("https://oauth2.googleapis.com/token")
            .form(&[
                ("client_id", cfg.client_id.as_str()),
                ("client_secret", cfg.client_secret.as_str()),
                ("refresh_token", refresh_token),
                ("grant_type", "refresh_token"),
            ])
            .send()
            .await
            .map_err(|e| {
                eprintln!("[auth] token refresh request failed: {e}");
                "token refresh failed".to_string()
            })?;
        if !resp.status().is_success() {
            let st = resp.status();
            let txt = read_error_body_bounded(resp).await;
            eprintln!("[auth] token refresh failed ({st}): {txt}");
            return Err("token refresh failed".to_string());
        }
        let body = read_response_bounded(resp, MAX_OAUTH_JSON_BYTES)
            .await
            .map_err(|_| "token refresh response error".to_string())?;
        serde_json::from_slice::<GoogleTokenResponse>(&body).map_err(|e| {
            eprintln!("[auth] token refresh decode failed: {e}");
            "token refresh decode failed".to_string()
        })
    }
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn random_token_b64(num_bytes: usize) -> String {
    let mut bytes = vec![0u8; num_bytes];
    rand::thread_rng().fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&bytes)
}

pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn pkce_code_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}

pub fn session_id_hash(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    let mut hex = String::with_capacity(10);
    for b in &digest[..5] {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    for hdr in headers.get_all(header::COOKIE) {
        let Ok(cookie_hdr) = hdr.to_str() else {
            continue;
        };
        for part in cookie_hdr.split(';') {
            let kv = part.trim();
            if let Some((k, v)) = kv.split_once('=') {
                if k.trim() == name {
                    let trimmed = v.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_string());
                    }
                }
            }
        }
    }
    None
}

pub fn extract_session_token(headers: &HeaderMap) -> Option<String> {
    if let Some(auth) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        if let Some(tok) = auth.strip_prefix("Bearer ").or_else(|| auth.strip_prefix("bearer ")) {
            let trimmed = tok.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    extract_cookie(headers, HOST_SESSION_COOKIE)
        .or_else(|| extract_cookie(headers, SESSION_COOKIE))
}

fn clear_oauth_nonce_cookies(resp: &mut Response, is_https: bool) {
    if is_https {
        if let Ok(val) = HeaderValue::from_str(&format!(
            "{HOST_OAUTH_NONCE_COOKIE}=; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=0"
        )) {
            resp.headers_mut().append(header::SET_COOKIE, val);
        }
    }
    if let Ok(val) = HeaderValue::from_str(&format!(
        "{OAUTH_NONCE_COOKIE}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0"
    )) {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
}

#[derive(Deserialize)]
pub struct LoginQuery {
    pub native_port: Option<u16>,
    pub next: Option<String>,
}

fn sanitize_next_path(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    if s.starts_with('/') && !s.starts_with("//") && s.len() <= 200 && !s.contains('\r') && !s.contains('\n') {
        Some(s.to_string())
    } else {
        None
    }
}

pub async fn google_login(
    State(state): State<Arc<AppState>>,
    Query(query): Query<LoginQuery>,
) -> Response {
    let Some(cfg) = state.auth.oauth.as_ref() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Html(
                "<html><body style='font-family:sans-serif;padding:24px'>\
                 <h2>Google Sign-In Not Configured Yet</h2>\
                 <p>Set <code>GOOGLE_CLIENT_ID</code>, <code>GOOGLE_CLIENT_SECRET</code>, and <code>PUBLIC_BASE_URL</code> in <code>.env</code> and restart <code>bohat-drawio</code>.</p>\
                 <p><a href='/'>Return to Bohat Draw (Guest Mode)</a></p>\
                 </body></html>",
            ),
        )
            .into_response();
    };

    let state_tok = random_token_b64(24);
    let verifier = random_token_b64(32);
    let browser_nonce = random_token_b64(24);
    let challenge = pkce_code_challenge(&verifier);

    let allow_native_loopback = !cfg.is_https()
        || std::env::var("ALLOW_NATIVE_LOOPBACK_OAUTH")
            .ok()
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
    let safe_native_port = query
        .native_port
        .filter(|&p| allow_native_loopback && p >= 1024);
    let safe_next = sanitize_next_path(query.next.as_deref());

    {
        let mut pending = state.auth.pending.write().await;
        let cutoff = unix_now().saturating_sub(600);
        pending.retain(|_, v| v.created_at >= cutoff);
        if pending.len() >= 1024 {
            return (StatusCode::TOO_MANY_REQUESTS, "Too many pending login attempts").into_response();
        }
        pending.insert(
            state_tok.clone(),
            PendingOAuthState {
                code_verifier: verifier,
                browser_nonce: browser_nonce.clone(),
                native_port: safe_native_port,
                next_path: safe_next,
                created_at: unix_now(),
            },
        );
    }

    let scope = "openid email profile https://www.googleapis.com/auth/drive.file https://www.googleapis.com/auth/drive.metadata.readonly";
    let auth_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&state={}&code_challenge={}&code_challenge_method=S256",
        urlencoding::encode(&cfg.client_id),
        urlencoding::encode(&cfg.redirect_uri()),
        urlencoding::encode(scope),
        urlencoding::encode(&state_tok),
        urlencoding::encode(&challenge),
    );
    let nonce_cookie = if cfg.is_https() {
        format!(
            "{HOST_OAUTH_NONCE_COOKIE}={browser_nonce}; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=600"
        )
    } else {
        format!(
            "{OAUTH_NONCE_COOKIE}={browser_nonce}; HttpOnly; SameSite=Lax; Path=/; Max-Age=600"
        )
    };
    let mut resp = Redirect::temporary(&auth_url).into_response();
    if let Ok(val) = HeaderValue::from_str(&nonce_cookie) {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    resp
}

#[derive(Deserialize)]
pub struct CallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

#[derive(Deserialize)]
struct GoogleTokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<u64>,
}

#[derive(Deserialize)]
struct GoogleUserInfo {
    sub: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    email_verified: Option<bool>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    picture: Option<String>,
}

pub async fn google_callback(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<CallbackQuery>,
) -> Response {
    let is_https = state.auth.oauth.as_ref().is_some_and(|c| c.is_https());
    if let Some(err) = query.error {
        let clean_err: String = err.chars().take(160).collect();
        let safe_err = escape_html(&clean_err);
        let mut resp = (
            StatusCode::BAD_REQUEST,
            Html(format!(
                "<html><body style='font-family:sans-serif;padding:24px'><h2>Google Sign-In Cancelled</h2><p>{safe_err}</p><p><a href='/'>Return to Bohat Draw</a></p></body></html>"
            )),
        )
            .into_response();
        clear_oauth_nonce_cookies(&mut resp, is_https);
        return resp;
    }
    let Some(cfg) = state.auth.oauth.as_ref() else {
        return (StatusCode::SERVICE_UNAVAILABLE, "Google OAuth not configured").into_response();
    };
    let (Some(code), Some(state_tok)) = (query.code, query.state) else {
        let mut resp = (StatusCode::BAD_REQUEST, "Missing code or state").into_response();
        clear_oauth_nonce_cookies(&mut resp, is_https);
        return resp;
    };
    let Some(pending) = state.auth.pending.write().await.remove(&state_tok) else {
        let mut resp = (StatusCode::BAD_REQUEST, "Invalid or expired OAuth state").into_response();
        clear_oauth_nonce_cookies(&mut resp, is_https);
        return resp;
    };

    let nonce_cookie_name = if cfg.is_https() {
        HOST_OAUTH_NONCE_COOKIE
    } else {
        OAUTH_NONCE_COOKIE
    };
    let cookie_nonce = extract_cookie(&headers, nonce_cookie_name);
    let nonce_valid = cookie_nonce
        .as_deref()
        .is_some_and(|v| constant_time_eq(v.as_bytes(), pending.browser_nonce.as_bytes()));
    if !nonce_valid {
        let mut resp = (
            StatusCode::BAD_REQUEST,
            Html(
                "<html><body style='font-family:sans-serif;padding:24px'>\
                 <h2>Sign-In Session Verification Failed</h2>\
                 <p>Your browser sign-in verification cookie was missing or mismatched. Please start Google Sign-In again.</p>\
                 <p><a href='/'>Return to Bohat Draw</a></p>\
                 </body></html>",
            ),
        )
            .into_response();
        clear_oauth_nonce_cookies(&mut resp, is_https);
        return resp;
    }

    let redirect_uri = cfg.redirect_uri();
    let tok_resp = match state
        .auth
        .http
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("client_id", cfg.client_id.as_str()),
            ("client_secret", cfg.client_secret.as_str()),
            ("code", code.as_str()),
            ("code_verifier", pending.code_verifier.as_str()),
            ("grant_type", "authorization_code"),
            ("redirect_uri", redirect_uri.as_str()),
        ])
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => match read_response_bounded(r, MAX_OAUTH_JSON_BYTES).await {
            Ok(bytes) => match serde_json::from_slice::<GoogleTokenResponse>(&bytes) {
                Ok(parsed) => parsed,
                Err(e) => {
                    eprintln!("[auth] Google token decode error: {e}");
                    let mut resp =
                        (StatusCode::BAD_GATEWAY, "Authentication provider response error")
                            .into_response();
                    clear_oauth_nonce_cookies(&mut resp, is_https);
                    return resp;
                }
            },
            Err(_) => {
                eprintln!("[auth] Google token response read error or oversized");
                let mut resp = (StatusCode::BAD_GATEWAY, "Authentication provider response error")
                    .into_response();
                clear_oauth_nonce_cookies(&mut resp, is_https);
                return resp;
            }
        },
        Ok(r) => {
            let status = r.status();
            let txt = read_error_body_bounded(r).await;
            eprintln!("[auth] Google token exchange failed ({status}): {txt}");
            let mut resp =
                (StatusCode::BAD_GATEWAY, "Google sign-in token exchange failed").into_response();
            clear_oauth_nonce_cookies(&mut resp, is_https);
            return resp;
        }
        Err(e) => {
            eprintln!("[auth] Google token request error: {e}");
            let mut resp =
                (StatusCode::BAD_GATEWAY, "Failed to contact authentication provider")
                    .into_response();
            clear_oauth_nonce_cookies(&mut resp, is_https);
            return resp;
        }
    };

    let user_info = match state
        .auth
        .http
        .get("https://openidconnect.googleapis.com/v1/userinfo")
        .bearer_auth(&tok_resp.access_token)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => match read_response_bounded(r, MAX_OAUTH_JSON_BYTES).await {
            Ok(bytes) => match serde_json::from_slice::<GoogleUserInfo>(&bytes) {
                Ok(u) => u,
                Err(e) => {
                    eprintln!("[auth] Google userinfo decode error: {e}");
                    let mut resp =
                        (StatusCode::BAD_GATEWAY, "Failed to read Google profile").into_response();
                    clear_oauth_nonce_cookies(&mut resp, is_https);
                    return resp;
                }
            },
            Err(_) => {
                eprintln!("[auth] Google userinfo read error or oversized");
                let mut resp =
                    (StatusCode::BAD_GATEWAY, "Failed to read Google profile").into_response();
                clear_oauth_nonce_cookies(&mut resp, is_https);
                return resp;
            }
        },
        Ok(r) => {
            let status = r.status();
            let txt = read_error_body_bounded(r).await;
            eprintln!("[auth] Google userinfo failed ({status}): {txt}");
            let mut resp =
                (StatusCode::BAD_GATEWAY, "Failed to load Google profile").into_response();
            clear_oauth_nonce_cookies(&mut resp, is_https);
            return resp;
        }
        Err(e) => {
            eprintln!("[auth] Google userinfo request error: {e}");
            let mut resp =
                (StatusCode::BAD_GATEWAY, "Failed to contact Google profile service")
                    .into_response();
            clear_oauth_nonce_cookies(&mut resp, is_https);
            return resp;
        }
    };

    let display_name = if !user_info.name.trim().is_empty() {
        user_info.name.trim().to_string()
    } else if !user_info.email.is_empty() {
        user_info.email.clone()
    } else {
        "Google User".to_string()
    };

    let now = unix_now();
    let session_token = random_token_b64(32);
    let user_email_log = user_info.email.clone();
    let sess = StoredSession {
        token: session_token.clone(),
        user: UserProfile {
            id: user_info.sub,
            email: user_info.email,
            name: display_name,
            avatar_url: user_info.picture,
        },
        email_verified: user_info.email_verified.unwrap_or(false),
        access_token: tok_resp.access_token,
        refresh_token: tok_resp.refresh_token,
        expires_at: now + tok_resp.expires_in.unwrap_or(3500),
        session_expires_at: now + SESSION_TTL_SECS,
        created_at: now,
        last_seen: now,
        root_folder_id: None,
        root_folder_name: None,
    };

    let old_token = extract_session_token(&headers);
    {
        let mut sessions = state.auth.sessions.write().await;
        if let Some(old_tok) = old_token {
            sessions.remove(&old_tok);
        }
        if sessions.len() >= MAX_SESSIONS {
            sessions.retain(|_, v| v.effective_session_expires_at() > now);
        }
        while sessions.len() >= MAX_SESSIONS {
            let oldest_key = sessions
                .iter()
                .min_by_key(|(_, v)| v.effective_session_expires_at())
                .map(|(k, _)| k.clone());
            match oldest_key {
                Some(k) => {
                    sessions.remove(&k);
                }
                None => break,
            }
        }
        sessions.insert(session_token.clone(), sess);
    }
    state.auth.persist().await;
    state.log_event("info", format!("User signed in: {user_email_log}"));

    if let Some(native_port) = pending.native_port {
        let url = format!(
            "http://127.0.0.1:{native_port}/callback?token={}",
            urlencoding::encode(&session_token)
        );
        let mut resp = Redirect::temporary(&url).into_response();
        clear_oauth_nonce_cookies(&mut resp, is_https);
        return resp;
    }

    let cookie = if cfg.is_https() {
        format!(
            "{HOST_SESSION_COOKIE}={session_token}; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=2592000"
        )
    } else {
        format!(
            "{SESSION_COOKIE}={session_token}; HttpOnly; SameSite=Lax; Path=/; Max-Age=2592000"
        )
    };
    let redirect_target = pending.next_path.as_deref().unwrap_or("/");
    let mut resp = Redirect::temporary(redirect_target).into_response();
    clear_oauth_nonce_cookies(&mut resp, is_https);
    if let Ok(val) = HeaderValue::from_str(&cookie) {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    resp
}

pub async fn auth_me(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let google_enabled = state.auth.oauth.is_some();
    let user = match extract_session_token(&headers) {
        Some(tok) => state
            .auth
            .get_valid_session(&tok)
            .await
            .map(|s| s.user),
        None => None,
    };
    let body = AuthMeResponse {
        authenticated: user.is_some(),
        google_enabled,
        user,
    };
    (
        StatusCode::OK,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(body),
    )
}

pub async fn auth_logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    if let Some(tok) = extract_session_token(&headers) {
        state.auth.sessions.write().await.remove(&tok);
        state.auth.persist().await;
    }
    let mut resp = (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
    if let Ok(val) = HeaderValue::from_str(&format!(
        "{HOST_SESSION_COOKIE}=; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=0"
    )) {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    if let Ok(val) = HeaderValue::from_str(&format!(
        "{SESSION_COOKIE}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0"
    )) {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    resp
}
