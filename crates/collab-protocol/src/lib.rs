use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeerInfo {
    pub id: String,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub cursor: Option<[f32; 2]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuelInfo {
    pub item_id: u64,
    pub item_label: String,
    pub challenger_id: String,
    pub challenger_name: String,
    pub challenger_color: String,
    pub defender_id: String,
    pub defender_name: String,
    pub defender_color: String,
    pub challenger_taps: u32,
    pub defender_taps: u32,
    pub remaining_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveSketchPayload {
    pub points: Vec<[f32; 2]>,
    #[serde(default)]
    pub pressures: Vec<f32>,
    pub color: [f32; 4],
    pub width: f32,
    pub pen_style: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    Join {
        name: String,
        color: String,
    },
    Cursor {
        x: f32,
        y: f32,
    },
    Snapshot {
        scene_json: String,
    },
    Lock {
        item_id: u64,
    },
    Unlock {
        item_id: u64,
    },
    DuelStart {
        item_id: u64,
        item_label: String,
    },
    DuelMash {
        item_id: u64,
    },
    PresentStep {
        active: bool,
        step_index: usize,
    },
    SketchLive {
        node_id: u64,
        stroke: Option<LiveSketchPayload>,
    },
}

impl ClientMsg {
    pub fn validate(&self, max_snapshot_bytes: usize) -> bool {
        match self {
            ClientMsg::Join { name, color } => name.len() <= 256 && color.len() <= 64,
            ClientMsg::Cursor { x, y } => {
                x.is_finite() && y.is_finite() && x.abs() <= 1e7 && y.abs() <= 1e7
            }
            ClientMsg::Snapshot { scene_json } => {
                scene_json.len() <= max_snapshot_bytes
                    && scene_json.trim_start().starts_with('{')
            }
            ClientMsg::Lock { .. } | ClientMsg::Unlock { .. } | ClientMsg::DuelMash { .. } => true,
            ClientMsg::DuelStart { item_label, .. } => item_label.len() <= 256,
            ClientMsg::PresentStep { step_index, .. } => *step_index <= 256,
            ClientMsg::SketchLive { stroke, .. } => match stroke {
                None => true,
                Some(s) => {
                    s.points.len() <= 2048
                        && s.pressures.len() <= 2048
                        && s.pen_style.len() <= 32
                        && s.width.is_finite()
                        && s.width >= 0.1
                        && s.width <= 128.0
                        && s.color.iter().all(|c| c.is_finite())
                        && s.points.iter().all(|p| p[0].is_finite() && p[1].is_finite())
                        && s.pressures.iter().all(|p| p.is_finite())
                }
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Welcome {
        client_id: String,
        room_id: String,
        peers: Vec<PeerInfo>,
        locks: HashMap<u64, String>,
        snapshot: Option<String>,
    },
    Peers {
        peers: Vec<PeerInfo>,
    },
    Cursor {
        client_id: String,
        x: f32,
        y: f32,
    },
    Snapshot {
        sender_id: String,
        scene_json: String,
    },
    Locks {
        locks: HashMap<u64, String>,
    },
    DuelStarted {
        duel: DuelInfo,
    },
    DuelTick {
        duel: DuelInfo,
    },
    DuelEnded {
        item_id: u64,
        winner_id: String,
        winner_name: String,
        challenger_taps: u32,
        defender_taps: u32,
    },
    Notice {
        message: String,
    },
    PresentStep {
        sender_id: String,
        presenter_name: String,
        active: bool,
        step_index: usize,
    },
    SketchLive {
        sender_id: String,
        node_id: u64,
        stroke: Option<LiveSketchPayload>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserProfile {
    pub id: String,
    pub email: String,
    pub name: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthMeResponse {
    pub authenticated: bool,
    pub google_enabled: bool,
    #[serde(default)]
    pub user: Option<UserProfile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveItem {
    pub id: String,
    pub name: String,
    pub is_folder: bool,
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub modified_time: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveListResponse {
    pub root_folder_id: String,
    #[serde(default)]
    pub root_folder_name: String,
    pub current_folder_id: String,
    pub items: Vec<DriveItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveSetRootReq {
    #[serde(default)]
    pub folder_id: Option<String>,
    #[serde(default)]
    pub folder_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveFolderBrowseResponse {
    pub current_folder_id: String,
    pub folders: Vec<DriveItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveCreateFolderReq {
    pub name: String,
    #[serde(default)]
    pub parent_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveSaveDiagramReq {
    #[serde(default)]
    pub file_id: Option<String>,
    #[serde(default)]
    pub parent_folder_id: Option<String>,
    pub name: String,
    pub scene_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveSaveDiagramResp {
    pub id: String,
    pub name: String,
    pub parent_folder_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveLoadDiagramResp {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub parent_folder_id: Option<String>,
    pub scene_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveUpdateItemReq {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub new_parent_id: Option<String>,
    #[serde(default)]
    pub old_parent_id: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_sym_w() -> f32 {
    140.0
}

fn default_sym_h() -> f32 {
    88.0
}

fn default_fill_hex() -> String {
    "#FFFFFF".to_string()
}

fn default_stroke_hex() -> String {
    "#00008B".to_string()
}

fn default_group_color() -> String {
    "#4F46E5".to_string()
}

fn default_anim_speed() -> f32 {
    1.0
}

fn default_anim_count() -> u32 {
    3
}

fn default_theme_mode() -> String {
    "light".to_string()
}

fn default_canvas_bg() -> String {
    "dots".to_string()
}

fn default_edge_routing() -> String {
    "bezier".to_string()
}

fn default_none_str() -> String {
    "none".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminGlobalSymbol {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub group: String,
    #[serde(default = "default_shape_name")]
    pub shape: String,
    #[serde(default = "default_sym_w")]
    pub width: f32,
    #[serde(default = "default_sym_h")]
    pub height: f32,
    #[serde(default = "default_fill_hex")]
    pub fill_hex: String,
    #[serde(default = "default_stroke_hex")]
    pub stroke_hex: String,
    #[serde(default)]
    pub depth_25d: f32,
    #[serde(default)]
    pub height_3d: f32,
    #[serde(default)]
    pub image_b64: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_shape_name() -> String {
    "RoundedRect".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminSymbolGroup {
    pub id: String,
    pub name: String,
    #[serde(default = "default_group_color")]
    pub color_hex: String,
    #[serde(default)]
    pub symbol_ids: Vec<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminCustomAnimation {
    pub id: String,
    pub name: String,
    /// One of: "marching_ants", "pulse_particles", "data_packets", "neon_beam", "error", "issue"
    pub kind: String,
    #[serde(default = "default_anim_speed")]
    pub speed: f32,
    #[serde(default = "default_group_color")]
    pub color_hex: String,
    #[serde(default = "default_anim_count")]
    pub count: u32,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminDefaultSettings {
    #[serde(default = "default_theme_mode")]
    pub theme_mode: String,
    #[serde(default = "default_canvas_bg")]
    pub canvas_bg: String,
    #[serde(default = "default_true")]
    pub snap_to_grid: bool,
    #[serde(default = "default_true")]
    pub show_grid: bool,
    #[serde(default = "default_edge_routing")]
    pub default_edge_routing: String,
    #[serde(default = "default_none_str")]
    pub default_edge_anim: String,
    #[serde(default = "default_none_str")]
    pub default_hit_effect: String,
    #[serde(default)]
    pub default_3d_mode: bool,
}

impl Default for AdminDefaultSettings {
    fn default() -> Self {
        Self {
            theme_mode: default_theme_mode(),
            canvas_bg: default_canvas_bg(),
            snap_to_grid: true,
            show_grid: true,
            default_edge_routing: default_edge_routing(),
            default_edge_anim: default_none_str(),
            default_hit_effect: default_none_str(),
            default_3d_mode: false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AdminAppConfig {
    #[serde(default)]
    pub disabled_categories: Vec<String>,
    #[serde(default)]
    pub disabled_symbols: Vec<String>,
    #[serde(default)]
    pub symbol_groups: Vec<AdminSymbolGroup>,
    #[serde(default)]
    pub global_symbols: Vec<AdminGlobalSymbol>,
    #[serde(default)]
    pub disabled_edge_animations: Vec<String>,
    #[serde(default)]
    pub disabled_hit_animations: Vec<String>,
    #[serde(default)]
    pub custom_edge_animations: Vec<AdminCustomAnimation>,
    #[serde(default)]
    pub defaults: AdminDefaultSettings,
}

fn clean_label(s: &str, max_len: usize) -> String {
    s.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(max_len)
        .collect()
}

fn clean_id(s: &str, max_len: usize) -> String {
    s.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        .take(max_len)
        .collect()
}

fn clean_hex(s: &str, fallback: &str) -> String {
    let t = s.trim();
    let hex = t.strip_prefix('#').unwrap_or(t);
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        format!("#{}", hex.to_ascii_uppercase())
    } else {
        fallback.to_string()
    }
}

impl AdminAppConfig {
    /// Bounds and sanitizes untrusted config payloads before persistence or distribution.
    pub fn sanitize(&mut self) {
        self.disabled_categories = self
            .disabled_categories
            .iter()
            .map(|s| clean_id(s, 48))
            .filter(|s| !s.is_empty())
            .take(32)
            .collect();
        self.disabled_symbols = self
            .disabled_symbols
            .iter()
            .map(|s| clean_id(s, 64))
            .filter(|s| !s.is_empty())
            .take(512)
            .collect();
        self.disabled_edge_animations = self
            .disabled_edge_animations
            .iter()
            .map(|s| clean_id(s, 48))
            .filter(|s| !s.is_empty())
            .take(32)
            .collect();
        self.disabled_hit_animations = self
            .disabled_hit_animations
            .iter()
            .map(|s| clean_id(s, 48))
            .filter(|s| !s.is_empty())
            .take(32)
            .collect();

        self.symbol_groups.truncate(64);
        for g in &mut self.symbol_groups {
            g.id = clean_id(&g.id, 48);
            g.name = clean_label(&g.name, 48);
            g.color_hex = clean_hex(&g.color_hex, "#4F46E5");
            g.symbol_ids = g
                .symbol_ids
                .iter()
                .map(|s| clean_id(s, 64))
                .filter(|s| !s.is_empty())
                .take(128)
                .collect();
        }
        self.symbol_groups.retain(|g| !g.id.is_empty() && !g.name.is_empty());

        self.global_symbols.truncate(128);
        for s in &mut self.global_symbols {
            s.id = clean_id(&s.id, 48);
            s.label = clean_label(&s.label, 48);
            s.group = clean_label(&s.group, 48);
            s.shape = clean_id(&s.shape, 32);
            if s.shape.is_empty() {
                s.shape = "RoundedRect".to_string();
            }
            s.width = if s.width.is_finite() { s.width.clamp(40.0, 420.0) } else { 140.0 };
            s.height = if s.height.is_finite() { s.height.clamp(40.0, 320.0) } else { 88.0 };
            s.depth_25d = if s.depth_25d.is_finite() { s.depth_25d.clamp(0.0, 48.0) } else { 0.0 };
            s.height_3d = if s.height_3d.is_finite() { s.height_3d.clamp(0.0, 120.0) } else { 28.0 };
            s.fill_hex = clean_hex(&s.fill_hex, "#FFFFFF");
            s.stroke_hex = clean_hex(&s.stroke_hex, "#00008B");
            if let Some(ref b64) = s.image_b64 {
                if b64.len() > 450_000 {
                    s.image_b64 = None;
                }
            }
        }
        self.global_symbols.retain(|s| !s.id.is_empty() && !s.label.is_empty());

        self.custom_edge_animations.truncate(64);
        for a in &mut self.custom_edge_animations {
            a.id = clean_id(&a.id, 48);
            a.name = clean_label(&a.name, 40);
            a.kind = match a.kind.as_str() {
                "marching_ants" | "pulse_particles" | "data_packets" | "neon_beam" | "error" | "issue" => a.kind.clone(),
                _ => "pulse_particles".to_string(),
            };
            a.speed = if a.speed.is_finite() { a.speed.clamp(0.1, 6.0) } else { 1.0 };
            a.count = a.count.clamp(1, 12);
            a.color_hex = clean_hex(&a.color_hex, "#4F46E5");
        }
        self.custom_edge_animations.retain(|a| !a.id.is_empty() && !a.name.is_empty());

        self.defaults.theme_mode = match self.defaults.theme_mode.as_str() {
            "dark" => "dark".to_string(),
            _ => "light".to_string(),
        };
        self.defaults.canvas_bg = match self.defaults.canvas_bg.as_str() {
            "dots" | "grid" | "crosshair" | "isometric" | "none" => self.defaults.canvas_bg.clone(),
            _ => "dots".to_string(),
        };
        self.defaults.default_edge_routing = match self.defaults.default_edge_routing.as_str() {
            "bezier" | "smooth" | "orthogonal" | "straight" => self.defaults.default_edge_routing.clone(),
            _ => "bezier".to_string(),
        };
        self.defaults.default_edge_anim = match self.defaults.default_edge_anim.as_str() {
            "none" | "marching_ants" | "pulse_particles" | "data_packets" | "neon_beam" | "error" | "issue" => self.defaults.default_edge_anim.clone(),
            _ => "none".to_string(),
        };
        self.defaults.default_hit_effect = match self.defaults.default_hit_effect.as_str() {
            "none" | "glow" | "ripple" | "bounce" | "spark" | "error_shake" | "warning_alert" => self.defaults.default_hit_effect.clone(),
            _ => "none".to_string(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_protocol_messages() {
        let msg = ClientMsg::DuelStart {
            item_id: 42,
            item_label: "API Gateway".into(),
        };
        let raw = serde_json::to_string(&msg).unwrap();
        let parsed: ClientMsg = serde_json::from_str(&raw).unwrap();
        assert_eq!(msg, parsed);

        let srv = ServerMsg::DuelEnded {
            item_id: 42,
            winner_id: "p1".into(),
            winner_name: "Alice".into(),
            challenger_taps: 31,
            defender_taps: 24,
        };
        let sraw = serde_json::to_string(&srv).unwrap();
        let sparsed: ServerMsg = serde_json::from_str(&sraw).unwrap();
        assert_eq!(srv, sparsed);

        let notice = ServerMsg::Notice {
            message: "Snapshot too large".into(),
        };
        let nraw = serde_json::to_string(&notice).unwrap();
        let nparsed: ServerMsg = serde_json::from_str(&nraw).unwrap();
        assert_eq!(notice, nparsed);
    }

    #[test]
    fn client_msg_validation_enforces_bounds() {
        assert!(ClientMsg::Cursor { x: 10.0, y: -5.0 }.validate(1024));
        assert!(!ClientMsg::Cursor { x: f32::NAN, y: 0.0 }.validate(1024));
        assert!(!ClientMsg::Cursor { x: 1e8, y: 0.0 }.validate(1024));

        assert!(ClientMsg::Snapshot {
            scene_json: "{\"nodes\":[]}".into()
        }
        .validate(1024));
        assert!(!ClientMsg::Snapshot {
            scene_json: "not-json".into()
        }
        .validate(1024));
        assert!(!ClientMsg::Snapshot {
            scene_json: format!("{{\"a\":\"{}\"}}", "x".repeat(2048))
        }
        .validate(1024));

        assert!(!ClientMsg::Join {
            name: "a".repeat(300),
            color: "#fff".into()
        }
        .validate(1024));
        assert!(!ClientMsg::DuelStart {
            item_id: 1,
            item_label: "a".repeat(300)
        }
        .validate(1024));
    }
}
