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
