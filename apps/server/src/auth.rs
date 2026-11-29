//! Authentication and Google OAuth store over pure `std` and `rustflow-stdx`.

use rustflow_collab_protocol::UserProfile;
use rustflow_stdx::{
    encoding::{base64url_encode_nopad, url_encode},
    https_client::https_request,
    json::{parse_json, to_json_string, JsonValue},
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::RwLock as StdRwLock,
    time::{SystemTime, UNIX_EPOCH},
};

pub const SESSION_COOKIE: &str = "bohat_session";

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
        let port = std::env::var("PORT").unwrap_or_else(|_| "6130".to_string());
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

#[derive(Debug, Clone)]
pub struct StoredSession {
    pub token: String,
    pub user: UserProfile,
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: u64,
    pub root_folder_id: Option<String>,
    pub root_folder_name: Option<String>,
}

impl StoredSession {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("token", JsonValue::Str(self.token.clone()));
        obj.insert("user", self.user.to_json_value());
        obj.insert("access_token", JsonValue::Str(self.access_token.clone()));
        if let Some(rt) = &self.refresh_token {
            obj.insert("refresh_token", JsonValue::Str(rt.clone()));
        } else {
            obj.insert("refresh_token", JsonValue::Null);
        }
        obj.insert("expires_at", JsonValue::Number(self.expires_at as f64));
        if let Some(rf) = &self.root_folder_id {
            obj.insert("root_folder_id", JsonValue::Str(rf.clone()));
        } else {
            obj.insert("root_folder_id", JsonValue::Null);
        }
        if let Some(rn) = &self.root_folder_name {
            obj.insert("root_folder_name", JsonValue::Str(rn.clone()));
        } else {
            obj.insert("root_folder_name", JsonValue::Null);
        }
        obj
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let token = v.get_str("token").ok_or("StoredSession missing token")?.to_string();
        let user = match v.get("user") {
            Some(u) => UserProfile::from_json_value(u)?,
            None => return Err("StoredSession missing user".into()),
        };
        let access_token = v.get_str("access_token").unwrap_or("").to_string();
        let refresh_token = v.get_str("refresh_token").map(|s| s.to_string());
        let expires_at = v.get("expires_at").and_then(|x| x.as_u64()).unwrap_or(0);
        let root_folder_id = v.get_str("root_folder_id").map(|s| s.to_string());
        let root_folder_name = v.get_str("root_folder_name").map(|s| s.to_string());
        Ok(Self {
            token,
            user,
            access_token,
            refresh_token,
            expires_at,
            root_folder_id,
            root_folder_name,
        })
    }
}

#[derive(Debug, Clone)]
pub struct PendingOAuthState {
    pub code_verifier: String,
    pub native_port: Option<u16>,
    pub created_at: u64,
}

pub struct AuthStore {
    pub oauth: Option<GoogleOAuthConfig>,
    pub sessions: StdRwLock<HashMap<String, StoredSession>>,
    pub pending: StdRwLock<HashMap<String, PendingOAuthState>>,
    pub store_path: PathBuf,
}

impl AuthStore {
    pub fn new() -> Self {
        let store_path = std::env::var("BOHAT_SESSION_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/sessions.json"));
        
        let loaded = if let Ok(raw) = std::fs::read_to_string(&store_path) {
            if let Ok(JsonValue::Object(map)) = parse_json(&raw) {
                let mut sessions = HashMap::new();
                for (k, val) in map {
                    if let Ok(sess) = StoredSession::from_json_value(&val) {
                        sessions.insert(k, sess);
                    }
                }
                sessions
            } else {
                HashMap::new()
            }
        } else {
            HashMap::new()
        };

        Self {
            oauth: GoogleOAuthConfig::from_env(),
            sessions: StdRwLock::new(loaded),
            pending: StdRwLock::new(HashMap::new()),
            store_path,
        }
    }

    pub fn persist(&self) {
        let guard = match self.sessions.read() {
            Ok(g) => g,
            Err(_) => return,
        };
        if let Some(parent) = self.store_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut obj = JsonValue::obj();
        for (k, sess) in &*guard {
            obj.insert(k, sess.to_json_value());
        }
        let raw = to_json_string(&obj);
        let _ = std::fs::write(&self.store_path, raw);
    }

    pub fn get_valid_session(&self, token: &str) -> Option<StoredSession> {
        let current = {
            let guard = self.sessions.read().ok()?;
            guard.get(token).cloned()?
        };
        let now = unix_now();
        if current.expires_at > now + 60 {
            return Some(current);
        }
        let refresh = current.refresh_token.clone()?;
        let cfg = self.oauth.as_ref()?;
        let refreshed = self.refresh_access_token(cfg, &refresh).ok()?;
        let updated = {
            let mut guard = self.sessions.write().ok()?;
            let entry = guard.get_mut(token)?;
            entry.access_token = refreshed.access_token;
            entry.expires_at = unix_now() + refreshed.expires_in;
            if let Some(rt) = refreshed.refresh_token {
                entry.refresh_token = Some(rt);
            }
            entry.clone()
        };
        self.persist();
        Some(updated)
    }

    pub fn set_root_folder(
        &self,
        token: &str,
        folder_id: Option<String>,
        folder_name: Option<String>,
    ) {
        {
            if let Ok(mut guard) = self.sessions.write() {
                if let Some(sess) = guard.get_mut(token) {
                    sess.root_folder_id = folder_id;
                    sess.root_folder_name = folder_name;
                }
            }
        }
        self.persist();
    }

    fn refresh_access_token(
        &self,
        cfg: &GoogleOAuthConfig,
        refresh_token: &str,
    ) -> Result<GoogleTokenResponse, String> {
        let body_str = format!(
            "client_id={}&client_secret={}&refresh_token={}&grant_type=refresh_token",
            url_encode(&cfg.client_id),
            url_encode(&cfg.client_secret),
            url_encode(refresh_token)
        );
        let resp = https_request(
            "POST",
            "https://oauth2.googleapis.com/token",
            &[("content-type", "application/x-www-form-urlencoded")],
            Some(body_str.as_bytes()),
        )?;
        if resp.status != 200 {
            return Err(format!("token refresh status {}: {}", resp.status, resp.text()));
        }
        let json_val = parse_json(&resp.text())?;
        let access_token = json_val.get_str("access_token").ok_or("Missing access_token")?.to_string();
        let expires_in = json_val.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3500);
        let refresh_token = json_val.get_str("refresh_token").map(|s| s.to_string());
        Ok(GoogleTokenResponse {
            access_token,
            expires_in,
            refresh_token,
        })
    }
}

pub struct GoogleTokenResponse {
    pub access_token: String,
    pub expires_in: u64,
    pub refresh_token: Option<String>,
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn random_token_b64(num_bytes: usize) -> String {
    rustflow_stdx::crypto::random_token_b64(num_bytes)
}

pub fn pkce_code_challenge(verifier: &str) -> String {
    let digest = rustflow_stdx::crypto::sha256(verifier.as_bytes());
    base64url_encode_nopad(&digest)
}

pub fn extract_session_token(headers: &[(String, String)]) -> Option<String> {
    for (k, v) in headers {
        if k.to_ascii_lowercase() == "cookie" {
            for cookie in v.split(';') {
                let cookie = cookie.trim();
                if cookie.starts_with(&format!("{}=", SESSION_COOKIE)) {
                    let token = cookie[SESSION_COOKIE.len() + 1..].trim().to_string();
                    if !token.is_empty() {
                        return Some(token);
                    }
                }
            }
        }
        if k.to_ascii_lowercase() == "authorization" {
            if v.starts_with("Bearer ") || v.starts_with("bearer ") {
                let token = v[7..].trim().to_string();
                if !token.is_empty() {
                    return Some(token);
                }
            }
        }
    }
    None
}
