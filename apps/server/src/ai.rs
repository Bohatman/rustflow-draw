use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::RngCore;
use rustflow_collab_protocol::ServerMsg;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    sync::{Arc, RwLock},
};

use crate::{auth, validate_room_id, AppState, MAX_ROOMS, MAX_SNAPSHOT_BYTES};

const MAX_TOKENS_TOTAL: usize = 256;
const MAX_TOKENS_PER_USER: usize = 16;
const MAX_AI_NODES: usize = 200;
const MAX_AI_EDGES: usize = 400;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredAiToken {
    pub id: String,
    pub label: String,
    pub owner_email: String,
    pub prefix: String,
    pub hash_hex: String,
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicAiToken {
    pub id: String,
    pub label: String,
    pub owner_email: String,
    pub prefix: String,
    pub created_at: u64,
}

impl From<&StoredAiToken> for PublicAiToken {
    fn from(t: &StoredAiToken) -> Self {
        Self {
            id: t.id.clone(),
            label: t.label.clone(),
            owner_email: t.owner_email.clone(),
            prefix: t.prefix.clone(),
            created_at: t.created_at,
        }
    }
}

pub struct AiTokenStore {
    path: Option<PathBuf>,
    env_key_hash: Option<[u8; 32]>,
    tokens: RwLock<Vec<StoredAiToken>>,
}

impl AiTokenStore {
    pub fn for_port(port: u16) -> Self {
        let env_key_hash = std::env::var("AI_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| s.len() >= 16)
            .map(|s| sha256_bytes(s.as_bytes()));

        if port == 0 {
            return Self {
                path: None,
                env_key_hash,
                tokens: RwLock::new(Vec::new()),
            };
        }

        let path = std::env::var("AI_TOKENS_PATH")
            .ok()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("data/ai_tokens.json"));

        let loaded: Vec<StoredAiToken> = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();

        Self {
            path: Some(path),
            env_key_hash,
            tokens: RwLock::new(loaded),
        }
    }

    fn persist(&self, list: &[StoredAiToken]) -> Result<(), String> {
        let Some(ref path) = self.path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| format!("create_dir_all: {e}"))?;
            }
        }
        let json = serde_json::to_string_pretty(list).map_err(|e| format!("serialize: {e}"))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, &json).map_err(|e| format!("write tmp: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&tmp, path).map_err(|e| format!("rename: {e}"))?;
        Ok(())
    }

    pub fn verify_token(&self, raw: &str) -> Option<String> {
        let trimmed = raw.trim();
        if trimmed.len() < 16 || trimmed.len() > 256 {
            return None;
        }
        let candidate = sha256_bytes(trimmed.as_bytes());
        if let Some(env_h) = self.env_key_hash {
            if ct_eq(&candidate, &env_h) {
                return Some("env:AI_API_KEY".to_string());
            }
        }
        let candidate_hex = hex_encode(&candidate);
        let guard = self.tokens.read().ok()?;
        for t in guard.iter() {
            if ct_eq(candidate_hex.as_bytes(), t.hash_hex.as_bytes()) {
                return Some(t.owner_email.clone());
            }
        }
        None
    }

    pub fn create_token(
        &self,
        owner_email: &str,
        label: &str,
    ) -> Result<(String, PublicAiToken), String> {
        let mut raw_bytes = [0u8; 27];
        rand::thread_rng().fill_bytes(&mut raw_bytes);
        let secret = format!("bdr_{}", URL_SAFE_NO_PAD.encode(raw_bytes));
        let mut id_bytes = [0u8; 8];
        rand::thread_rng().fill_bytes(&mut id_bytes);
        let id = hex_encode(&id_bytes);
        let prefix: String = secret.chars().take(12).collect();
        let hash_hex = hex_encode(&sha256_bytes(secret.as_bytes()));
        let clean_label: String = label
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(64)
            .collect();
        let clean_label = if clean_label.is_empty() {
            "AI Agent Key".to_string()
        } else {
            clean_label
        };

        let stored = StoredAiToken {
            id,
            label: clean_label,
            owner_email: owner_email.to_ascii_lowercase(),
            prefix,
            hash_hex,
            created_at: auth::unix_now(),
        };
        let pub_view = PublicAiToken::from(&stored);

        let mut guard = self
            .tokens
            .write()
            .map_err(|_| "token store lock poisoned".to_string())?;
        if guard.len() >= MAX_TOKENS_TOTAL {
            return Err("Global AI token limit reached".to_string());
        }
        let user_cnt = guard
            .iter()
            .filter(|t| t.owner_email == stored.owner_email)
            .count();
        if user_cnt >= MAX_TOKENS_PER_USER {
            return Err(format!("Maximum {MAX_TOKENS_PER_USER} AI keys per user"));
        }
        guard.push(stored);
        self.persist(&guard)?;
        Ok((secret, pub_view))
    }

    pub fn list_tokens(&self, owner_email: &str, is_admin: bool) -> Vec<PublicAiToken> {
        let lower = owner_email.to_ascii_lowercase();
        self.tokens
            .read()
            .map(|guard| {
                guard
                    .iter()
                    .filter(|t| is_admin || t.owner_email == lower)
                    .map(PublicAiToken::from)
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn revoke_token(&self, id: &str, requester_email: &str, is_admin: bool) -> Result<bool, String> {
        let lower = requester_email.to_ascii_lowercase();
        let mut guard = self
            .tokens
            .write()
            .map_err(|_| "token store lock poisoned".to_string())?;
        let before = guard.len();
        guard.retain(|t| !(t.id == id && (is_admin || t.owner_email == lower)));
        let removed = guard.len() < before;
        if removed {
            self.persist(&guard)?;
        }
        Ok(removed)
    }
}

fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    let out = h.finalize();
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&out);
    arr
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn extract_bearer_or_api_key(headers: &HeaderMap) -> Option<String> {
    if let Some(auth_val) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        let trimmed = auth_val.trim();
        if trimmed.len() > 7 && trimmed[..7].eq_ignore_ascii_case("bearer ") {
            let tok = trimmed[7..].trim();
            if !tok.is_empty() {
                return Some(tok.to_string());
            }
        }
    }
    if let Some(key_val) = headers.get("x-api-key").and_then(|v| v.to_str().ok()) {
        let tok = key_val.trim();
        if !tok.is_empty() {
            return Some(tok.to_string());
        }
    }
    None
}

async fn session_from_headers(state: &AppState, headers: &HeaderMap) -> Option<auth::StoredSession> {
    let tok = auth::extract_session_token(headers)?;
    state.auth.get_valid_session(&tok).await
}

/// Authenticate an AI API / MCP request via Bearer token, X-API-Key, or active Google OAuth session cookie.
async fn authenticate_ai_caller(state: &AppState, headers: &HeaderMap) -> Result<String, (StatusCode, String)> {
    if let Some(tok) = extract_bearer_or_api_key(headers) {
        if let Some(owner) = state.ai_tokens.verify_token(&tok) {
            return Ok(owner);
        }
        return Err((StatusCode::UNAUTHORIZED, "Invalid AI API key".to_string()));
    }
    if let Some(session) = session_from_headers(state, headers).await {
        return Ok(session.user.email);
    }
    Err((
        StatusCode::UNAUTHORIZED,
        "Missing Authorization: Bearer <api_key> or active session".to_string(),
    ))
}

// ---------- Token Management Endpoints (Google-authenticated users) ----------

#[derive(Debug, Deserialize)]
pub struct CreateTokenRequest {
    #[serde(default)]
    pub label: String,
}

pub async fn ai_list_tokens(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let Some(session) = session_from_headers(&state, &headers).await else {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "Sign in with Google first" }))).into_response();
    };
    let is_admin = state.is_admin_email(&session.user.email);
    let tokens = state.ai_tokens.list_tokens(&session.user.email, is_admin);
    (StatusCode::OK, Json(json!({ "tokens": tokens }))).into_response()
}

pub async fn ai_create_token(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<CreateTokenRequest>,
) -> impl IntoResponse {
    let Some(session) = session_from_headers(&state, &headers).await else {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "Sign in with Google first" }))).into_response();
    };
    match state.ai_tokens.create_token(&session.user.email, &req.label) {
        Ok((secret, info)) => {
            state.log_event("info", format!("AI API key created by {} ({})", session.user.email, info.prefix));
            (StatusCode::OK, Json(json!({ "token": secret, "info": info }))).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    }
}

pub async fn ai_revoke_token(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let Some(session) = session_from_headers(&state, &headers).await else {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "error": "Sign in with Google first" }))).into_response();
    };
    let is_admin = state.is_admin_email(&session.user.email);
    match state.ai_tokens.revoke_token(&id, &session.user.email, is_admin) {
        Ok(true) => {
            state.log_event("info", format!("AI API key {id} revoked by {}", session.user.email));
            (StatusCode::OK, Json(json!({ "ok": true }))).into_response()
        }
        Ok(false) => (StatusCode::NOT_FOUND, Json(json!({ "error": "Token not found" }))).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))).into_response(),
    }
}

// ---------- AI Diagram Catalog ----------

pub fn catalog_json() -> Value {
    json!({
        "product": "Bohat Draw",
        "version": env!("CARGO_PKG_VERSION"),
        "shapes": [
            "ReactFlowCard", "Rectangle", "RoundedRect", "Diamond", "Ellipse",
            "Cylinder", "Cloud", "Hexagon", "Parallelogram", "Document",
            "Note", "TextBox", "Callout", "Section", "IsoPlatform", "BrowserWindow",
            "MobileScreen", "Actor", "Package", "Component", "Collapsible", "FolderTree"
        ],
        "icons": [
            "AwsEc2", "AwsLambda", "AwsS3", "AwsRds", "AwsDynamoDb", "AwsApiGateway",
            "AwsCloudFront", "AwsSqs", "AwsSns", "AwsEcs", "AwsEks", "AwsVpc", "AwsIam",
            "AzureVm", "AzureFunctions", "AzureAks", "AzureBlob", "AzureSql", "AzureCosmosDb",
            "AzureVnet", "AzureFrontDoor", "AzureAppGateway", "AzureLoadBalancer",
            "AzureServiceBus", "AzureEntraId", "AzureKeyVault", "AzureOpenAi",
            "GcpCloudRun", "GcpGke", "GcpBigQuery", "GcpPubSub", "GcpCloudStorage", "GcpCloudSql",
            "Kubernetes", "Docker", "Postgres", "Redis", "Kafka", "Nginx", "LoadBalancer",
            "Cdn", "Git", "CiCd", "VirtualMachine", "Disk", "Router", "Switch", "Firewall",
            "Dns", "Vpn", "MessageQueue", "Cache", "Storage", "Microservice", "ServerNode",
            "MsTeams", "MsOutlook", "MsSharePoint", "MsOneDrive", "MsExcel", "MsWord",
            "MsPowerPoint", "MsPowerBi", "MsPowerAutomate", "MsCopilot", "MsDefender", "MsSqlServer",
            "User", "Users", "Globe", "Lock", "Shield", "Key", "Gear", "Code", "Terminal",
            "Api", "Webhook", "Database", "Server", "CloudIcon", "Monitor", "Smartphone", "Mail"
        ],
        "edge_kinds": ["Bezier", "SmoothStep", "Orthogonal", "Straight"],
        "edge_arrows": ["OneWay", "TwoWay", "None", "Open", "Diamond"],
        "edge_animations": ["Static", "Ants", "Pulse", "Packets", "Neon", "Error", "Warning"],
        "hit_effects": ["None", "PulseGlow", "RippleRing", "Bounce", "SparkBurst", "ErrorShake", "WarningAlert"],
        "border_styles": ["Solid", "Dashed", "Dotted", "DashDot", "Double", "None"],
        "text_positions": ["Auto", "Center", "Top", "Bottom", "Above", "Below", "Left", "Right"],
        "example_draw_request": {
            "mode": "replace",
            "auto_layout": true,
            "direction": "LR",
            "nodes": [
                { "key": "user", "title": "Users", "shape": "RoundedRect", "icon": "Users", "fill": "#eff6ff", "stroke": "#3b82f6" },
                { "key": "gw", "title": "API Gateway", "body": "Rate Limit + Auth", "shape": "ReactFlowCard", "icon": "AwsApiGateway", "section": "Cloud VPC", "flow_rule": { "enabled": true, "in_count": 1, "out_count": 1, "dispatch": "RoundRobin", "sync_speed": true } },
                { "key": "svc1", "title": "Order Service", "shape": "ReactFlowCard", "icon": "Microservice", "section": "Cloud VPC" },
                { "key": "db", "title": "PostgreSQL", "shape": "Cylinder", "icon": "Postgres", "section": "Cloud VPC" }
            ],
            "edges": [
                { "from": "user", "to": "gw", "label": "HTTPS", "kind": "SmoothStep", "animation": "Pulse", "hit_effect": "PulseGlow", "color": "#3b82f6" },
                { "from": "gw", "to": "svc1", "label": "gRPC", "kind": "SmoothStep", "animation": "Packets", "hit_effect": "RippleRing", "color": "#10b981" },
                { "from": "svc1", "to": "db", "label": "SQL", "kind": "SmoothStep", "animation": "Ants", "color": "#6366f1" }
            ]
        }
    })
}

pub async fn ai_catalog() -> impl IntoResponse {
    (StatusCode::OK, Json(catalog_json()))
}

// ---------- High-Level AI Diagram Builder ----------

#[derive(Debug, Deserialize, Default)]
pub struct AiFlowRuleSpec {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_one_u32")]
    pub in_count: u32,
    #[serde(default = "default_one_u32")]
    pub out_count: u32,
    #[serde(default)]
    pub dispatch: Option<String>,
    #[serde(default)]
    pub sync_speed: bool,
    #[serde(default = "default_one_f32")]
    pub out_speed_multiplier: f32,
}

fn default_one_u32() -> u32 {
    1
}
fn default_one_f32() -> f32 {
    1.0
}

#[derive(Debug, Deserialize)]
pub struct AiNodeSpec {
    pub key: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub shape: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub x: Option<f32>,
    #[serde(default)]
    pub y: Option<f32>,
    #[serde(default)]
    pub w: Option<f32>,
    #[serde(default)]
    pub h: Option<f32>,
    #[serde(default)]
    pub fill: Option<String>,
    #[serde(default)]
    pub stroke: Option<String>,
    #[serde(default)]
    pub border_style: Option<String>,
    #[serde(default)]
    pub text_position: Option<String>,
    #[serde(default)]
    pub section: Option<String>,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub flow_rule: Option<AiFlowRuleSpec>,
}

#[derive(Debug, Deserialize)]
pub struct AiEdgeSpec {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub arrow: Option<String>,
    #[serde(default)]
    pub animation: Option<String>,
    #[serde(default)]
    pub speed: Option<f32>,
    #[serde(default)]
    pub hit_effect: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub stroke_width: Option<f32>,
}

#[derive(Debug, Deserialize)]
pub struct AiDrawRequest {
    /// "replace" (default) or "append"
    #[serde(default)]
    pub mode: Option<String>,
    /// Auto-layout nodes into clean columns/rows when true or when x/y are omitted
    #[serde(default = "default_true_bool")]
    pub auto_layout: bool,
    /// "LR" (left-to-right, default) or "TB" (top-to-bottom)
    #[serde(default)]
    pub direction: Option<String>,
    #[serde(default)]
    pub nodes: Vec<AiNodeSpec>,
    #[serde(default)]
    pub edges: Vec<AiEdgeSpec>,
}

fn default_true_bool() -> bool {
    true
}

#[derive(Debug, Deserialize)]
pub struct AiNodeUpdateSpec {
    pub id: u64,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub x: Option<f32>,
    #[serde(default)]
    pub y: Option<f32>,
    #[serde(default)]
    pub w: Option<f32>,
    #[serde(default)]
    pub h: Option<f32>,
    #[serde(default)]
    pub fill: Option<String>,
    #[serde(default)]
    pub stroke: Option<String>,
    #[serde(default)]
    pub locked: Option<bool>,
    #[serde(default)]
    pub flow_rule: Option<AiFlowRuleSpec>,
}

#[derive(Debug, Deserialize, Default)]
pub struct AiPatchRequest {
    #[serde(default)]
    pub add_nodes: Vec<AiNodeSpec>,
    #[serde(default)]
    pub update_nodes: Vec<AiNodeUpdateSpec>,
    #[serde(default)]
    pub delete_node_ids: Vec<u64>,
    #[serde(default)]
    pub add_edges: Vec<AiEdgeSpec>,
    #[serde(default)]
    pub delete_edge_ids: Vec<u64>,
}

fn parse_hex_rgba(hex: &str, fallback: (f32, f32, f32, f32)) -> Value {
    let s = hex.trim().trim_start_matches('#');
    let (r, g, b, a) = if s.len() == 6 {
        let r = u8::from_str_radix(&s[0..2], 16).ok();
        let g = u8::from_str_radix(&s[2..4], 16).ok();
        let b = u8::from_str_radix(&s[4..6], 16).ok();
        match (r, g, b) {
            (Some(r), Some(g), Some(b)) => (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0),
            _ => fallback,
        }
    } else {
        fallback
    };
    json!({ "r": r, "g": g, "b": b, "a": a })
}

fn build_four_ports(base_port_id: u64) -> Value {
    json!([
        { "id": base_port_id,     "name": "Top",    "direction": "Bidirectional", "side": "Top",    "offset": 0.5 },
        { "id": base_port_id + 1, "name": "Right",  "direction": "Bidirectional", "side": "Right",  "offset": 0.5 },
        { "id": base_port_id + 2, "name": "Bottom", "direction": "Bidirectional", "side": "Bottom", "offset": 0.5 },
        { "id": base_port_id + 3, "name": "Left",   "direction": "Bidirectional", "side": "Left",   "offset": 0.5 }
    ])
}

fn build_edge_animation_json(anim: Option<&str>, speed: Option<f32>, color_rgba: &Value) -> Value {
    let spd = speed.unwrap_or(1.0).clamp(0.15, 6.0);
    match anim.unwrap_or("Static").trim().to_ascii_lowercase().as_str() {
        "ants" | "marchingants" | "marching_ants" | "dashed" => json!({
            "MarchingAnts": { "speed": spd * 36.0, "dash_length": 10.0, "gap_length": 6.0, "reverse": false }
        }),
        "pulse" | "pulseparticles" | "pulse_particles" => json!({
            "PulseParticles": { "speed": spd, "particle_count": 3, "radius": 4.2, "color": color_rgba }
        }),
        "packets" | "datapackets" | "data_packets" => json!({
            "DataPackets": { "speed": spd, "packet_count": 3, "color": color_rgba }
        }),
        "neon" | "neonbeam" | "neon_beam" | "beam" => json!({
            "NeonBeam": { "speed": spd, "beam_length": 0.22, "color": color_rgba }
        }),
        "error" | "errorpacket" | "error_packet" => json!({
            "ErrorPacket": { "speed": spd }
        }),
        "warning" | "warningissue" | "warning_issue" => json!({
            "WarningIssue": { "speed": spd, "packet_count": 2 }
        }),
        _ => json!("None"),
    }
}

fn normalize_hit_effect(raw: Option<&str>) -> &'static str {
    match raw.unwrap_or("None").trim().to_ascii_lowercase().as_str() {
        "pulseglow" | "pulse_glow" | "pulse" => "PulseGlow",
        "ripplering" | "ripple_ring" | "ripple" => "RippleRing",
        "bounce" => "Bounce",
        "sparkburst" | "spark_burst" | "spark" => "SparkBurst",
        "errorshake" | "error_shake" | "error" => "ErrorShake",
        "warningalert" | "warning_alert" | "warning" => "WarningAlert",
        _ => "None",
    }
}

fn normalize_edge_kind(raw: Option<&str>) -> &'static str {
    match raw.unwrap_or("SmoothStep").trim().to_ascii_lowercase().as_str() {
        "bezier" => "Bezier",
        "orthogonal" => "Orthogonal",
        "straight" => "Straight",
        _ => "SmoothStep",
    }
}

fn normalize_arrow(raw: Option<&str>) -> &'static str {
    match raw.unwrap_or("OneWay").trim().to_ascii_lowercase().as_str() {
        "twoway" | "two_way" | "2-way" | "both" => "TwoWay",
        "none" | "nohead" | "no_head" => "None",
        "open" => "Open",
        "diamond" => "Diamond",
        _ => "OneWay",
    }
}

fn normalize_border_style(raw: Option<&str>) -> &'static str {
    match raw.unwrap_or("Solid").trim().to_ascii_lowercase().as_str() {
        "dashed" => "Dashed",
        "dotted" => "Dotted",
        "dashdot" | "dash-dot" | "dash_dot" => "DashDot",
        "double" => "Double",
        "none" => "None",
        _ => "Solid",
    }
}

fn normalize_text_pos(raw: Option<&str>) -> &'static str {
    match raw.unwrap_or("Auto").trim().to_ascii_lowercase().as_str() {
        "center" => "Center",
        "top" => "Top",
        "bottom" => "Bottom",
        "above" => "Above",
        "below" => "Below",
        "left" => "Left",
        "right" => "Right",
        _ => "Auto",
    }
}

fn build_node_json(
    id: u64,
    spec: &AiNodeSpec,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    z_index: i32,
    parent_id: Option<u64>,
) -> Value {
    let shape = spec.shape.as_deref().unwrap_or("ReactFlowCard");
    let is_section = shape == "Section";
    let fill = spec
        .fill
        .as_deref()
        .map(|c| parse_hex_rgba(c, (0.98, 0.99, 1.0, 1.0)))
        .unwrap_or_else(|| {
            if is_section {
                json!({ "r": 0.945, "g": 0.961, "b": 0.976, "a": 0.55 })
            } else {
                json!({ "r": 1.0, "g": 1.0, "b": 1.0, "a": 1.0 })
            }
        });
    let stroke = spec
        .stroke
        .as_deref()
        .map(|c| parse_hex_rgba(c, (0.39, 0.40, 0.95, 1.0)))
        .unwrap_or_else(|| json!({ "r": 0.392, "g": 0.455, "b": 0.545, "a": 1.0 }));
    let border_style = normalize_border_style(spec.border_style.as_deref());
    let text_pos = normalize_text_pos(spec.text_position.as_deref());
    let flow_rule = match &spec.flow_rule {
        Some(fr) => {
            let dispatch = match fr.dispatch.as_deref().unwrap_or("Broadcast").to_ascii_lowercase().as_str() {
                "roundrobin" | "round_robin" | "rr" => "RoundRobin",
                _ => "Broadcast",
            };
            json!({
                "enabled": fr.enabled,
                "in_count": fr.in_count.clamp(1, 100),
                "out_count": fr.out_count.clamp(1, 20),
                "dispatch": dispatch,
                "sync_speed": fr.sync_speed,
                "out_speed_multiplier": fr.out_speed_multiplier.clamp(0.1, 10.0),
            })
        }
        None => json!({
            "enabled": false,
            "in_count": 1,
            "out_count": 1,
            "dispatch": "Broadcast",
            "sync_speed": false,
            "out_speed_multiplier": 1.0
        }),
    };

    json!({
        "id": id,
        "title": spec.title.chars().take(200).collect::<String>(),
        "body": spec.body.chars().take(1000).collect::<String>(),
        "bounds": { "x": x, "y": y, "width": w.clamp(48.0, 1200.0), "height": h.clamp(36.0, 900.0) },
        "rotation_deg": 0.0,
        "shape": shape,
        "style": {
            "fill": fill,
            "gradient_to": null,
            "stroke": stroke,
            "stroke_width": if is_section { 1.5 } else { 1.8 },
            "opacity": 1.0,
            "corner_radius": if is_section { 12.0 } else { 10.0 },
            "shadow_blur": 10.0,
            "shadow_elevation": 3.0,
            "header_fill": null,
            "border_style": if is_section && spec.border_style.is_none() { "Dashed" } else { border_style },
            "border_anim": false,
            "depth_25d": 0.0,
            "status_effect": "None",
            "elevation_z": 0.0,
            "height_3d": 0.0
        },
        "text_style": {
            "font_family": "Inter",
            "font_weight": 600,
            "font_size": 14.0,
            "align": "Center",
            "color": { "r": 0.059, "g": 0.090, "b": 0.165, "a": 1.0 },
            "padding": 10.0,
            "position": text_pos,
            "offset_x": 0.0,
            "offset_y": 0.0
        },
        "ports": build_four_ports(id.saturating_mul(10).saturating_add(1)),
        "z_index": z_index,
        "locked": spec.locked,
        "group_id": null,
        "parent_id": parent_id,
        "visible": true,
        "is_section": is_section,
        "port_density": "Auto",
        "collapsed": false,
        "tree_items": [],
        "image_data": null,
        "custom_layers": [],
        "icon": spec.icon,
        "flow_rule": flow_rule
    })
}

fn build_edge_json(id: u64, src_id: u64, dst_id: u64, spec: &AiEdgeSpec) -> Value {
    let color = spec
        .color
        .as_deref()
        .map(|c| parse_hex_rgba(c, (0.388, 0.400, 0.945, 1.0)))
        .unwrap_or_else(|| json!({ "r": 0.388, "g": 0.400, "b": 0.945, "a": 1.0 }));
    let anim = build_edge_animation_json(spec.animation.as_deref(), spec.speed, &color);
    let hit = normalize_hit_effect(spec.hit_effect.as_deref());
    let kind = normalize_edge_kind(spec.kind.as_deref());
    let arrow = normalize_arrow(spec.arrow.as_deref());
    let sw = spec.stroke_width.unwrap_or(2.0).clamp(1.0, 8.0);
    json!({
        "id": id,
        "source_node": src_id,
        "source_port": null,
        "source_anchor": null,
        "target_node": dst_id,
        "target_port": null,
        "target_anchor": null,
        "waypoints": [],
        "kind": kind,
        "arrow": arrow,
        "label": spec.label.chars().take(160).collect::<String>(),
        "label_style": {
            "font_size": 12.0,
            "text_color": { "r": 0.118, "g": 0.161, "b": 0.231, "a": 1.0 },
            "bg_color": { "r": 1.0, "g": 1.0, "b": 1.0, "a": 0.92 },
            "show_bg": true,
            "placement": "Horizontal",
            "position": 0.5,
            "offset_y": 0.0
        },
        "stroke": color,
        "stroke_width": sw,
        "animation": anim,
        "hit_effect": hit,
        "z_index": 0
    })
}

/// Simple deterministic layered DAG layout so AI agents don't need to hand-compute x/y.
fn compute_layered_positions(
    nodes: &[AiNodeSpec],
    edges: &[AiEdgeSpec],
    top_to_bottom: bool,
    origin_x: f32,
    origin_y: f32,
) -> HashMap<String, (f32, f32)> {
    let mut in_deg: HashMap<&str, usize> = HashMap::new();
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    for n in nodes {
        in_deg.entry(n.key.as_str()).or_insert(0);
        adj.entry(n.key.as_str()).or_default();
    }
    for e in edges {
        if e.from != e.to && in_deg.contains_key(e.from.as_str()) && in_deg.contains_key(e.to.as_str()) {
            adj.entry(e.from.as_str()).or_default().push(e.to.as_str());
            *in_deg.entry(e.to.as_str()).or_insert(0) += 1;
        }
    }

    let mut layer: HashMap<&str, usize> = HashMap::new();
    let mut q: VecDeque<&str> = VecDeque::new();
    for n in nodes {
        if in_deg.get(n.key.as_str()).copied().unwrap_or(0) == 0 {
            layer.insert(n.key.as_str(), 0);
            q.push_back(n.key.as_str());
        }
    }
    let mut visited = 0usize;
    while let Some(u) = q.pop_front() {
        visited += 1;
        if visited > nodes.len() * 4 + 16 {
            break;
        }
        let lu = layer.get(u).copied().unwrap_or(0);
        if let Some(nbrs) = adj.get(u) {
            for &v in nbrs {
                let entry = layer.entry(v).or_insert(0);
                if lu + 1 > *entry {
                    *entry = lu + 1;
                }
                if let Some(d) = in_deg.get_mut(v) {
                    *d = d.saturating_sub(1);
                    if *d == 0 {
                        q.push_back(v);
                    }
                }
            }
        }
    }
    for n in nodes {
        layer.entry(n.key.as_str()).or_insert(0);
    }

    let mut buckets: HashMap<usize, Vec<&AiNodeSpec>> = HashMap::new();
    for n in nodes {
        let l = layer.get(n.key.as_str()).copied().unwrap_or(0);
        buckets.entry(l).or_default().push(n);
    }

    let col_gap = 250.0_f32;
    let row_gap = 150.0_f32;
    let mut out = HashMap::new();
    let mut sorted_layers: Vec<usize> = buckets.keys().copied().collect();
    sorted_layers.sort_unstable();
    for l in sorted_layers {
        if let Some(items) = buckets.get(&l) {
            let count = items.len() as f32;
            for (idx, n) in items.iter().enumerate() {
                let centered = idx as f32 - (count - 1.0) * 0.5;
                let (x, y) = if top_to_bottom {
                    (origin_x + 360.0 + centered * col_gap, origin_y + 80.0 + l as f32 * row_gap)
                } else {
                    (origin_x + 80.0 + l as f32 * col_gap, origin_y + 260.0 + centered * row_gap)
                };
                out.insert(n.key.clone(), (x, y));
            }
        }
    }
    out
}

fn max_id_in_scene(nodes: &[Value], edges: &[Value]) -> u64 {
    let mn = nodes
        .iter()
        .filter_map(|v| v.get("id").and_then(Value::as_u64))
        .max()
        .unwrap_or(0);
    let me = edges
        .iter()
        .filter_map(|v| v.get("id").and_then(Value::as_u64))
        .max()
        .unwrap_or(0);
    mn.max(me)
}

async fn get_or_create_room(
    state: &AppState,
    room_id: &str,
) -> Result<Arc<tokio::sync::RwLock<crate::RoomState>>, (StatusCode, String)> {
    let Some(clean_room) = validate_room_id(Some(room_id)) else {
        return Err((StatusCode::BAD_REQUEST, "Invalid room_id (alphanumeric, -, _, 1..64 chars)".to_string()));
    };
    let mut rooms = state.rooms.write().await;
    if let Some(r) = rooms.get(&clean_room) {
        return Ok(Arc::clone(r));
    }
    if rooms.len() >= MAX_ROOMS {
        return Err((StatusCode::SERVICE_UNAVAILABLE, "Server room capacity reached".to_string()));
    }
    let room = Arc::new(tokio::sync::RwLock::new(crate::RoomState::default()));
    rooms.insert(clean_room, Arc::clone(&room));
    Ok(room)
}

async fn read_room_scene_parts(
    state: &AppState,
    room_id: &str,
) -> Result<(Vec<Value>, Vec<Value>, Option<String>), (StatusCode, String)> {
    let Some(clean_room) = validate_room_id(Some(room_id)) else {
        return Err((StatusCode::BAD_REQUEST, "Invalid room_id".to_string()));
    };
    let room_opt = { state.rooms.read().await.get(&clean_room).cloned() };
    let Some(room) = room_opt else {
        return Ok((Vec::new(), Vec::new(), None));
    };
    let snap = room.read().await.snapshot.clone();
    let Some(raw) = snap else {
        return Ok((Vec::new(), Vec::new(), None));
    };
    let parsed: Value = serde_json::from_str(&raw).unwrap_or_else(|_| json!({}));
    let nodes = parsed
        .get("nodes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let edges = parsed
        .get("edges")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok((nodes, edges, Some(raw)))
}

async fn commit_and_broadcast_scene(
    state: &AppState,
    room_id: &str,
    nodes: Vec<Value>,
    edges: Vec<Value>,
) -> Result<(usize, usize), (StatusCode, String)> {
    let payload = json!({
        "version": "1.0",
        "nodes": nodes,
        "edges": edges
    });
    let scene_json = serde_json::to_string(&payload)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("serialize scene: {e}")))?;
    if scene_json.len() > MAX_SNAPSHOT_BYTES {
        return Err((StatusCode::PAYLOAD_TOO_LARGE, "Diagram exceeds 2 MB live snapshot limit".to_string()));
    }
    let node_count = payload["nodes"].as_array().map_or(0, Vec::len);
    let edge_count = payload["edges"].as_array().map_or(0, Vec::len);
    let room = get_or_create_room(state, room_id).await?;
    let mut guard = room.write().await;
    guard.snapshot = Some(scene_json.clone());
    guard.broadcast(
        &ServerMsg::Snapshot {
            sender_id: "ai-agent".to_string(),
            scene_json,
        },
        None,
    );
    Ok((node_count, edge_count))
}

fn public_room_url(state: &AppState, room_id: &str) -> String {
    let base = state
        .auth
        .oauth
        .as_ref()
        .map(|c| c.public_base_url.trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("http://localhost:{}", state.port));
    format!("{base}/?room={room_id}")
}

fn summarize_scene(room_id: &str, nodes: &[Value], edges: &[Value], url: String) -> Value {
    let node_summaries: Vec<Value> = nodes
        .iter()
        .map(|n| {
            json!({
                "id": n.get("id").and_then(Value::as_u64).unwrap_or(0),
                "title": n.get("title").and_then(Value::as_str).unwrap_or(""),
                "body": n.get("body").and_then(Value::as_str).unwrap_or(""),
                "shape": n.get("shape").cloned().unwrap_or(json!("ReactFlowCard")),
                "icon": n.get("icon").cloned().unwrap_or(Value::Null),
                "bounds": n.get("bounds").cloned().unwrap_or(Value::Null),
                "locked": n.get("locked").and_then(Value::as_bool).unwrap_or(false),
                "is_section": n.get("is_section").and_then(Value::as_bool).unwrap_or(false),
                "parent_id": n.get("parent_id").cloned().unwrap_or(Value::Null),
            })
        })
        .collect();
    let edge_summaries: Vec<Value> = edges
        .iter()
        .map(|e| {
            json!({
                "id": e.get("id").and_then(Value::as_u64).unwrap_or(0),
                "source_node": e.get("source_node").and_then(Value::as_u64).unwrap_or(0),
                "target_node": e.get("target_node").and_then(Value::as_u64).unwrap_or(0),
                "label": e.get("label").and_then(Value::as_str).unwrap_or(""),
                "kind": e.get("kind").cloned().unwrap_or(json!("SmoothStep")),
                "arrow": e.get("arrow").cloned().unwrap_or(json!("OneWay")),
                "hit_effect": e.get("hit_effect").cloned().unwrap_or(json!("None")),
            })
        })
        .collect();
    json!({
        "room_id": room_id,
        "url": url,
        "node_count": node_summaries.len(),
        "edge_count": edge_summaries.len(),
        "nodes": node_summaries,
        "edges": edge_summaries
    })
}

async fn execute_draw(
    state: &AppState,
    room_id: &str,
    req: AiDrawRequest,
) -> Result<Value, (StatusCode, String)> {
    if req.nodes.len() > MAX_AI_NODES {
        return Err((StatusCode::BAD_REQUEST, format!("Max {MAX_AI_NODES} nodes per draw call")));
    }
    if req.edges.len() > MAX_AI_EDGES {
        return Err((StatusCode::BAD_REQUEST, format!("Max {MAX_AI_EDGES} edges per draw call")));
    }

    let append = req
        .mode
        .as_deref()
        .is_some_and(|m| m.eq_ignore_ascii_case("append"));
    let (mut existing_nodes, mut existing_edges, _) = if append {
        read_room_scene_parts(state, room_id).await?
    } else {
        (Vec::new(), Vec::new(), None)
    };

    let mut next_id = max_id_in_scene(&existing_nodes, &existing_edges).saturating_add(1).max(1);
    let origin_y = if append && !existing_nodes.is_empty() {
        existing_nodes
            .iter()
            .filter_map(|n| {
                let b = n.get("bounds")?;
                Some(b.get("y")?.as_f64()? as f32 + b.get("height")?.as_f64()? as f32)
            })
            .fold(0.0_f32, f32::max)
            + 80.0
    } else {
        0.0
    };

    let top_to_bottom = req
        .direction
        .as_deref()
        .is_some_and(|d| d.eq_ignore_ascii_case("tb") || d.eq_ignore_ascii_case("vertical"));
    let auto_pos = compute_layered_positions(&req.nodes, &req.edges, top_to_bottom, 0.0, origin_y);

    // Pre-create section nodes for any `section` group names referenced by nodes.
    let mut section_names: Vec<String> = Vec::new();
    for n in &req.nodes {
        if let Some(sec) = n.section.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if !section_names.iter().any(|s| s == sec) {
                section_names.push(sec.to_string());
            }
        }
    }
    let mut section_ids: HashMap<String, u64> = HashMap::new();
    for sec in &section_names {
        let sid = next_id;
        next_id += 1;
        section_ids.insert(sec.clone(), sid);
    }

    let mut key_to_id: HashMap<String, u64> = HashMap::new();
    let mut section_bounds: HashMap<String, (f32, f32, f32, f32)> = HashMap::new();
    let mut built_nodes: Vec<Value> = Vec::with_capacity(req.nodes.len());

    for (idx, spec) in req.nodes.iter().enumerate() {
        let nid = next_id;
        next_id += 1;
        key_to_id.insert(spec.key.clone(), nid);
        let w = spec.w.unwrap_or(170.0).clamp(60.0, 900.0);
        let h = spec.h.unwrap_or(if spec.body.is_empty() { 76.0 } else { 96.0 }).clamp(44.0, 600.0);
        let (ax, ay) = auto_pos.get(&spec.key).copied().unwrap_or((100.0, 100.0));
        let x = if req.auto_layout && spec.x.is_none() {
            ax
        } else {
            spec.x.unwrap_or(ax)
        };
        let y = if req.auto_layout && spec.y.is_none() {
            ay
        } else {
            spec.y.unwrap_or(ay)
        };
        let parent_id = spec
            .section
            .as_deref()
            .map(str::trim)
            .and_then(|s| section_ids.get(s).copied());
        if let Some(sec) = spec.section.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let entry = section_bounds
                .entry(sec.to_string())
                .or_insert((x, y, x + w, y + h));
            entry.0 = entry.0.min(x);
            entry.1 = entry.1.min(y);
            entry.2 = entry.2.max(x + w);
            entry.3 = entry.3.max(y + h);
        }
        built_nodes.push(build_node_json(nid, spec, x, y, w, h, (idx as i32) + 10, parent_id));
    }

    // Emit auto-sized Section containers behind their children.
    for (s_idx, sec) in section_names.iter().enumerate() {
        if let (Some(&sid), Some(&(min_x, min_y, max_x, max_y))) =
            (section_ids.get(sec), section_bounds.get(sec))
        {
            let sec_spec = AiNodeSpec {
                key: format!("__section_{s_idx}"),
                title: sec.clone(),
                body: String::new(),
                shape: Some("Section".to_string()),
                icon: None,
                x: None,
                y: None,
                w: None,
                h: None,
                fill: None,
                stroke: Some("#94a3b8".to_string()),
                border_style: Some("Dashed".to_string()),
                text_position: None,
                section: None,
                locked: false,
                flow_rule: None,
            };
            existing_nodes.push(build_node_json(
                sid,
                &sec_spec,
                min_x - 28.0,
                min_y - 46.0,
                (max_x - min_x) + 56.0,
                (max_y - min_y) + 74.0,
                s_idx as i32,
                None,
            ));
        }
    }
    existing_nodes.extend(built_nodes);

    // Resolve edge endpoints by `key` or numeric node ID string.
    let mut created_edges = 0usize;
    for espec in &req.edges {
        let src_id = key_to_id
            .get(&espec.from)
            .copied()
            .or_else(|| espec.from.parse::<u64>().ok());
        let dst_id = key_to_id
            .get(&espec.to)
            .copied()
            .or_else(|| espec.to.parse::<u64>().ok());
        if let (Some(sid), Some(did)) = (src_id, dst_id) {
            let eid = next_id;
            next_id += 1;
            existing_edges.push(build_edge_json(eid, sid, did, espec));
            created_edges += 1;
        }
    }

    let (node_count, edge_count) =
        commit_and_broadcast_scene(state, room_id, existing_nodes, existing_edges).await?;
    Ok(json!({
        "ok": true,
        "room_id": room_id,
        "url": public_room_url(state, room_id),
        "node_count": node_count,
        "edge_count": edge_count,
        "created_edges": created_edges,
        "node_ids": key_to_id
    }))
}

async fn execute_patch(
    state: &AppState,
    room_id: &str,
    req: AiPatchRequest,
) -> Result<Value, (StatusCode, String)> {
    let (mut nodes, mut edges, _) = read_room_scene_parts(state, room_id).await?;
    let del_nodes: HashSet<u64> = req.delete_node_ids.iter().copied().collect();
    let del_edges: HashSet<u64> = req.delete_edge_ids.iter().copied().collect();

    if !del_nodes.is_empty() {
        nodes.retain(|n| {
            n.get("id")
                .and_then(Value::as_u64)
                .is_none_or(|id| !del_nodes.contains(&id))
        });
        edges.retain(|e| {
            let s = e.get("source_node").and_then(Value::as_u64).unwrap_or(0);
            let t = e.get("target_node").and_then(Value::as_u64).unwrap_or(0);
            !del_nodes.contains(&s) && !del_nodes.contains(&t)
        });
    }
    if !del_edges.is_empty() {
        edges.retain(|e| {
            e.get("id")
                .and_then(Value::as_u64)
                .is_none_or(|id| !del_edges.contains(&id))
        });
    }

    for upd in &req.update_nodes {
        if let Some(node) = nodes
            .iter_mut()
            .find(|n| n.get("id").and_then(Value::as_u64) == Some(upd.id))
        {
            if let Some(ref title) = upd.title {
                node["title"] = json!(title.chars().take(200).collect::<String>());
            }
            if let Some(ref body) = upd.body {
                node["body"] = json!(body.chars().take(1000).collect::<String>());
            }
            if let Some(x) = upd.x {
                node["bounds"]["x"] = json!(x);
            }
            if let Some(y) = upd.y {
                node["bounds"]["y"] = json!(y);
            }
            if let Some(w) = upd.w {
                node["bounds"]["width"] = json!(w.clamp(48.0, 1200.0));
            }
            if let Some(h) = upd.h {
                node["bounds"]["height"] = json!(h.clamp(36.0, 900.0));
            }
            if let Some(ref fill) = upd.fill {
                node["style"]["fill"] = parse_hex_rgba(fill, (1.0, 1.0, 1.0, 1.0));
            }
            if let Some(ref stroke) = upd.stroke {
                node["style"]["stroke"] = parse_hex_rgba(stroke, (0.39, 0.45, 0.54, 1.0));
            }
            if let Some(locked) = upd.locked {
                node["locked"] = json!(locked);
            }
            if let Some(ref fr) = upd.flow_rule {
                let dispatch = match fr.dispatch.as_deref().unwrap_or("Broadcast").to_ascii_lowercase().as_str() {
                    "roundrobin" | "round_robin" | "rr" => "RoundRobin",
                    _ => "Broadcast",
                };
                node["flow_rule"] = json!({
                    "enabled": fr.enabled,
                    "in_count": fr.in_count.clamp(1, 100),
                    "out_count": fr.out_count.clamp(1, 20),
                    "dispatch": dispatch,
                    "sync_speed": fr.sync_speed,
                    "out_speed_multiplier": fr.out_speed_multiplier.clamp(0.1, 10.0),
                });
            }
        }
    }

    let mut next_id = max_id_in_scene(&nodes, &edges).saturating_add(1).max(1);
    let mut key_to_id: HashMap<String, u64> = HashMap::new();
    for (idx, spec) in req.add_nodes.iter().enumerate() {
        let nid = next_id;
        next_id += 1;
        key_to_id.insert(spec.key.clone(), nid);
        let x = spec.x.unwrap_or(120.0 + idx as f32 * 220.0);
        let y = spec.y.unwrap_or(120.0);
        let w = spec.w.unwrap_or(170.0);
        let h = spec.h.unwrap_or(80.0);
        nodes.push(build_node_json(nid, spec, x, y, w, h, (nodes.len() as i32) + 10, None));
    }
    for espec in &req.add_edges {
        let src_id = key_to_id
            .get(&espec.from)
            .copied()
            .or_else(|| espec.from.parse::<u64>().ok());
        let dst_id = key_to_id
            .get(&espec.to)
            .copied()
            .or_else(|| espec.to.parse::<u64>().ok());
        if let (Some(sid), Some(did)) = (src_id, dst_id) {
            let eid = next_id;
            next_id += 1;
            edges.push(build_edge_json(eid, sid, did, espec));
        }
    }

    let (node_count, edge_count) = commit_and_broadcast_scene(state, room_id, nodes, edges).await?;
    Ok(json!({
        "ok": true,
        "room_id": room_id,
        "url": public_room_url(state, room_id),
        "node_count": node_count,
        "edge_count": edge_count,
        "added_node_ids": key_to_id
    }))
}

// ---------- REST API Handlers ----------

pub async fn ai_get_scene(
    State(state): State<Arc<AppState>>,
    Path(room_id): Path<String>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if let Err((code, msg)) = authenticate_ai_caller(&state, &headers).await {
        return (code, Json(json!({ "error": msg }))).into_response();
    }
    match read_room_scene_parts(&state, &room_id).await {
        Ok((nodes, edges, _)) => {
            let url = public_room_url(&state, &room_id);
            (StatusCode::OK, Json(summarize_scene(&room_id, &nodes, &edges, url))).into_response()
        }
        Err((code, msg)) => (code, Json(json!({ "error": msg }))).into_response(),
    }
}

pub async fn ai_draw_scene(
    State(state): State<Arc<AppState>>,
    Path(room_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<AiDrawRequest>,
) -> impl IntoResponse {
    let caller = match authenticate_ai_caller(&state, &headers).await {
        Ok(c) => c,
        Err((code, msg)) => return (code, Json(json!({ "error": msg }))).into_response(),
    };
    match execute_draw(&state, &room_id, req).await {
        Ok(res) => {
            state.log_event("info", format!("AI draw into room '{room_id}' by {caller}"));
            (StatusCode::OK, Json(res)).into_response()
        }
        Err((code, msg)) => (code, Json(json!({ "error": msg }))).into_response(),
    }
}

pub async fn ai_patch_scene(
    State(state): State<Arc<AppState>>,
    Path(room_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<AiPatchRequest>,
) -> impl IntoResponse {
    let caller = match authenticate_ai_caller(&state, &headers).await {
        Ok(c) => c,
        Err((code, msg)) => return (code, Json(json!({ "error": msg }))).into_response(),
    };
    match execute_patch(&state, &room_id, req).await {
        Ok(res) => {
            state.log_event("info", format!("AI patch into room '{room_id}' by {caller}"));
            (StatusCode::OK, Json(res)).into_response()
        }
        Err((code, msg)) => (code, Json(json!({ "error": msg }))).into_response(),
    }
}

pub async fn ai_clear_scene(
    State(state): State<Arc<AppState>>,
    Path(room_id): Path<String>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let caller = match authenticate_ai_caller(&state, &headers).await {
        Ok(c) => c,
        Err((code, msg)) => return (code, Json(json!({ "error": msg }))).into_response(),
    };
    match commit_and_broadcast_scene(&state, &room_id, Vec::new(), Vec::new()).await {
        Ok(_) => {
            state.log_event("info", format!("AI cleared room '{room_id}' by {caller}"));
            (
                StatusCode::OK,
                Json(json!({ "ok": true, "room_id": room_id, "node_count": 0, "edge_count": 0 })),
            )
                .into_response()
        }
        Err((code, msg)) => (code, Json(json!({ "error": msg }))).into_response(),
    }
}

// ---------- Streamable HTTP MCP Endpoint (POST /api/mcp) ----------

#[derive(Debug, Deserialize)]
pub struct McpRequest {
    #[serde(default)]
    pub jsonrpc: Option<String>,
    #[serde(default)]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Option<Value>,
}

fn mcp_tools_list() -> Value {
    json!({
        "tools": [
            {
                "name": "get_diagram_catalog",
                "description": "List all available shapes, cloud/infra/M365 icons, edge routing styles, animations, and hit effects supported by Bohat Draw.",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                }
            },
            {
                "name": "read_diagram",
                "description": "Read the current nodes and edges from a live Bohat Draw room.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "room_id": { "type": "string", "description": "Live room ID (e.g. 'arch-demo')" }
                    },
                    "required": ["room_id"]
                }
            },
            {
                "name": "draw_diagram",
                "description": "Draw or append a diagram (nodes, sections, edges, animations, hit effects, linked flow rules) live into a Bohat Draw room. Changes stream immediately to everyone viewing the room.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "room_id": { "type": "string", "description": "Target room ID" },
                        "mode": { "type": "string", "enum": ["replace", "append"], "default": "replace" },
                        "auto_layout": { "type": "boolean", "default": true },
                        "direction": { "type": "string", "enum": ["LR", "TB"], "default": "LR" },
                        "nodes": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "key": { "type": "string" },
                                    "title": { "type": "string" },
                                    "body": { "type": "string" },
                                    "shape": { "type": "string" },
                                    "icon": { "type": "string" },
                                    "x": { "type": "number" },
                                    "y": { "type": "number" },
                                    "w": { "type": "number" },
                                    "h": { "type": "number" },
                                    "fill": { "type": "string", "description": "Hex color e.g. #eff6ff" },
                                    "stroke": { "type": "string", "description": "Hex color e.g. #3b82f6" },
                                    "section": { "type": "string", "description": "Optional Section group name" },
                                    "locked": { "type": "boolean" }
                                },
                                "required": ["key", "title"]
                            }
                        },
                        "edges": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "from": { "type": "string", "description": "Source node key or numeric ID" },
                                    "to": { "type": "string", "description": "Target node key or numeric ID" },
                                    "label": { "type": "string" },
                                    "kind": { "type": "string", "enum": ["Bezier", "SmoothStep", "Orthogonal", "Straight"] },
                                    "arrow": { "type": "string", "enum": ["OneWay", "TwoWay", "None", "Open", "Diamond"] },
                                    "animation": { "type": "string", "enum": ["Static", "Ants", "Pulse", "Packets", "Neon", "Error", "Warning"] },
                                    "hit_effect": { "type": "string", "enum": ["None", "PulseGlow", "RippleRing", "Bounce", "SparkBurst", "ErrorShake", "WarningAlert"] },
                                    "color": { "type": "string" }
                                },
                                "required": ["from", "to"]
                            }
                        }
                    },
                    "required": ["room_id", "nodes"]
                }
            },
            {
                "name": "patch_diagram",
                "description": "Incrementally add, update, or delete specific nodes and edges in an existing live Bohat Draw room.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "room_id": { "type": "string" },
                        "add_nodes": { "type": "array", "items": { "type": "object" } },
                        "update_nodes": { "type": "array", "items": { "type": "object" } },
                        "delete_node_ids": { "type": "array", "items": { "type": "integer" } },
                        "add_edges": { "type": "array", "items": { "type": "object" } },
                        "delete_edge_ids": { "type": "array", "items": { "type": "integer" } }
                    },
                    "required": ["room_id"]
                }
            },
            {
                "name": "clear_diagram",
                "description": "Clear all nodes and edges in a live Bohat Draw room.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "room_id": { "type": "string" }
                    },
                    "required": ["room_id"]
                }
            }
        ]
    })
}

fn mcp_cors_headers() -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, header::HeaderValue::from_static("*"));
    h.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        header::HeaderValue::from_static("POST, OPTIONS"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        header::HeaderValue::from_static("Content-Type, Authorization, X-API-Key, Mcp-Session-Id"),
    );
    h
}

pub async fn mcp_options() -> impl IntoResponse {
    (StatusCode::NO_CONTENT, mcp_cors_headers())
}

pub async fn mcp_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<McpRequest>,
) -> impl IntoResponse {
    let cors = mcp_cors_headers();
    let authed_caller = authenticate_ai_caller(&state, &headers).await.ok();

    if req.method == "notifications/initialized" {
        return (StatusCode::ACCEPTED, cors).into_response();
    }

    let id = req.id.clone().unwrap_or(Value::Null);
    let body = match req.method.as_str() {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "bohat-draw-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        }),
        "ping" => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
        "tools/list" => json!({ "jsonrpc": "2.0", "id": id, "result": mcp_tools_list() }),
        "tools/call" => {
            let params = req.params.unwrap_or_else(|| json!({}));
            let tool_name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

            // Room read/write/clear tools require valid AI API key or active authenticated session.
            let requires_auth = matches!(
                tool_name,
                "read_diagram" | "draw_diagram" | "patch_diagram" | "clear_diagram"
            );
            let caller = if requires_auth {
                match authed_caller.as_deref() {
                    Some(c) => c,
                    None => {
                        return (
                            StatusCode::UNAUTHORIZED,
                            cors,
                            Json(json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "error": {
                                    "code": -32001,
                                    "message": "Authentication required: provide Authorization: Bearer <api_key> or X-API-Key"
                                }
                            })),
                        )
                            .into_response();
                    }
                }
            } else {
                authed_caller.as_deref().unwrap_or("public-mcp")
            };

            let tool_result: Result<Value, String> = match tool_name {
                "get_diagram_catalog" => Ok(catalog_json()),
                "read_diagram" => {
                    let room_id = args.get("room_id").and_then(Value::as_str).unwrap_or("");
                    match read_room_scene_parts(&state, room_id).await {
                        Ok((nodes, edges, _)) => {
                            let url = public_room_url(&state, room_id);
                            Ok(summarize_scene(room_id, &nodes, &edges, url))
                        }
                        Err((_, msg)) => Err(msg),
                    }
                }
                "draw_diagram" => {
                    let room_id = args.get("room_id").and_then(Value::as_str).unwrap_or("").to_string();
                    match serde_json::from_value::<AiDrawRequest>(args) {
                        Ok(draw_req) => match execute_draw(&state, &room_id, draw_req).await {
                            Ok(v) => {
                                state.log_event("info", format!("MCP draw_diagram room '{room_id}' by {caller}"));
                                Ok(v)
                            }
                            Err((_, msg)) => Err(msg),
                        },
                        Err(e) => Err(format!("Invalid draw_diagram arguments: {e}")),
                    }
                }
                "patch_diagram" => {
                    let room_id = args.get("room_id").and_then(Value::as_str).unwrap_or("").to_string();
                    match serde_json::from_value::<AiPatchRequest>(args) {
                        Ok(patch_req) => match execute_patch(&state, &room_id, patch_req).await {
                            Ok(v) => {
                                state.log_event("info", format!("MCP patch_diagram room '{room_id}' by {caller}"));
                                Ok(v)
                            }
                            Err((_, msg)) => Err(msg),
                        },
                        Err(e) => Err(format!("Invalid patch_diagram arguments: {e}")),
                    }
                }
                "clear_diagram" => {
                    let room_id = args.get("room_id").and_then(Value::as_str).unwrap_or("");
                    match commit_and_broadcast_scene(&state, room_id, Vec::new(), Vec::new()).await {
                        Ok(_) => {
                            state.log_event("info", format!("MCP clear_diagram room '{room_id}' by {caller}"));
                            Ok(json!({ "ok": true, "room_id": room_id, "node_count": 0, "edge_count": 0 }))
                        }
                        Err((_, msg)) => Err(msg),
                    }
                }
                other => Err(format!("Unknown tool: {other}")),
            };

            match tool_result {
                Ok(val) => {
                    let text = serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".to_string());
                    json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "content": [{ "type": "text", "text": text }],
                            "isError": false
                        }
                    })
                }
                Err(err_msg) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": err_msg }],
                        "isError": true
                    }
                }),
            }
        }
        other => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Method not found: {other}") }
        }),
    };
    (StatusCode::OK, cors, Json(body)).into_response()
}
