use rustflow_stdx::json::{parse_json, to_json_string, JsonValue};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct PeerInfo {
    pub id: String,
    pub name: String,
    pub color: String,
    pub cursor: Option<[f32; 2]>,
}

impl PeerInfo {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("id", JsonValue::Str(self.id.clone()));
        obj.insert("name", JsonValue::Str(self.name.clone()));
        obj.insert("color", JsonValue::Str(self.color.clone()));
        if let Some(c) = self.cursor {
            obj.insert(
                "cursor",
                JsonValue::Array(vec![JsonValue::Number(c[0] as f64), JsonValue::Number(c[1] as f64)]),
            );
        } else {
            obj.insert("cursor", JsonValue::Null);
        }
        obj
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let id = v.get_str("id").ok_or("PeerInfo missing id")?.to_string();
        let name = v.get_str("name").ok_or("PeerInfo missing name")?.to_string();
        let color = v.get_str("color").ok_or("PeerInfo missing color")?.to_string();
        let cursor = if let Some(JsonValue::Array(arr)) = v.get("cursor") {
            if arr.len() >= 2 {
                Some([
                    arr[0].as_f32().unwrap_or(0.0),
                    arr[1].as_f32().unwrap_or(0.0),
                ])
            } else {
                None
            }
        } else {
            None
        };
        Ok(Self {
            id,
            name,
            color,
            cursor,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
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

impl DuelInfo {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("item_id", JsonValue::Number(self.item_id as f64));
        obj.insert("item_label", JsonValue::Str(self.item_label.clone()));
        obj.insert("challenger_id", JsonValue::Str(self.challenger_id.clone()));
        obj.insert("challenger_name", JsonValue::Str(self.challenger_name.clone()));
        obj.insert("challenger_color", JsonValue::Str(self.challenger_color.clone()));
        obj.insert("defender_id", JsonValue::Str(self.defender_id.clone()));
        obj.insert("defender_name", JsonValue::Str(self.defender_name.clone()));
        obj.insert("defender_color", JsonValue::Str(self.defender_color.clone()));
        obj.insert("challenger_taps", JsonValue::Number(self.challenger_taps as f64));
        obj.insert("defender_taps", JsonValue::Number(self.defender_taps as f64));
        obj.insert("remaining_ms", JsonValue::Number(self.remaining_ms as f64));
        obj
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let item_id = v.get("item_id").and_then(|x| x.as_u64()).ok_or("DuelInfo missing item_id")?;
        let item_label = v.get_str("item_label").ok_or("DuelInfo missing item_label")?.to_string();
        let challenger_id = v.get_str("challenger_id").ok_or("DuelInfo missing challenger_id")?.to_string();
        let challenger_name = v.get_str("challenger_name").ok_or("DuelInfo missing challenger_name")?.to_string();
        let challenger_color = v.get_str("challenger_color").ok_or("DuelInfo missing challenger_color")?.to_string();
        let defender_id = v.get_str("defender_id").ok_or("DuelInfo missing defender_id")?.to_string();
        let defender_name = v.get_str("defender_name").ok_or("DuelInfo missing defender_name")?.to_string();
        let defender_color = v.get_str("defender_color").ok_or("DuelInfo missing defender_color")?.to_string();
        let challenger_taps = v.get("challenger_taps").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
        let defender_taps = v.get("defender_taps").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
        let remaining_ms = v.get("remaining_ms").and_then(|x| x.as_u64()).unwrap_or(0);
        Ok(Self {
            item_id,
            item_label,
            challenger_id,
            challenger_name,
            challenger_color,
            defender_id,
            defender_name,
            defender_color,
            challenger_taps,
            defender_taps,
            remaining_ms,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClientMsg {
    Join { name: String, color: String },
    Cursor { x: f32, y: f32 },
    Snapshot { scene_json: String },
    Lock { item_id: u64 },
    Unlock { item_id: u64 },
    DuelStart { item_id: u64, item_label: String },
    DuelMash { item_id: u64 },
}

impl ClientMsg {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        match self {
            ClientMsg::Join { name, color } => {
                obj.insert("type", JsonValue::Str("join".into()));
                obj.insert("name", JsonValue::Str(name.clone()));
                obj.insert("color", JsonValue::Str(color.clone()));
            }
            ClientMsg::Cursor { x, y } => {
                obj.insert("type", JsonValue::Str("cursor".into()));
                obj.insert("x", JsonValue::Number(*x as f64));
                obj.insert("y", JsonValue::Number(*y as f64));
            }
            ClientMsg::Snapshot { scene_json } => {
                obj.insert("type", JsonValue::Str("snapshot".into()));
                obj.insert("scene_json", JsonValue::Str(scene_json.clone()));
            }
            ClientMsg::Lock { item_id } => {
                obj.insert("type", JsonValue::Str("lock".into()));
                obj.insert("item_id", JsonValue::Number(*item_id as f64));
            }
            ClientMsg::Unlock { item_id } => {
                obj.insert("type", JsonValue::Str("unlock".into()));
                obj.insert("item_id", JsonValue::Number(*item_id as f64));
            }
            ClientMsg::DuelStart { item_id, item_label } => {
                obj.insert("type", JsonValue::Str("duel_start".into()));
                obj.insert("item_id", JsonValue::Number(*item_id as f64));
                obj.insert("item_label", JsonValue::Str(item_label.clone()));
            }
            ClientMsg::DuelMash { item_id } => {
                obj.insert("type", JsonValue::Str("duel_mash".into()));
                obj.insert("item_id", JsonValue::Number(*item_id as f64));
            }
        }
        obj
    }

    pub fn to_json_string(&self) -> String {
        to_json_string(&self.to_json_value())
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let t = v.get_str("type").ok_or("ClientMsg missing type")?;
        match t {
            "join" => {
                let name = v.get_str("name").ok_or("Join missing name")?.to_string();
                let color = v.get_str("color").ok_or("Join missing color")?.to_string();
                Ok(ClientMsg::Join { name, color })
            }
            "cursor" => {
                let x = v.get_f32("x").ok_or("Cursor missing x")?;
                let y = v.get_f32("y").ok_or("Cursor missing y")?;
                Ok(ClientMsg::Cursor { x, y })
            }
            "snapshot" => {
                let scene_json = v.get_str("scene_json").ok_or("Snapshot missing scene_json")?.to_string();
                Ok(ClientMsg::Snapshot { scene_json })
            }
            "lock" => {
                let item_id = v.get("item_id").and_then(|x| x.as_u64()).ok_or("Lock missing item_id")?;
                Ok(ClientMsg::Lock { item_id })
            }
            "unlock" => {
                let item_id = v.get("item_id").and_then(|x| x.as_u64()).ok_or("Unlock missing item_id")?;
                Ok(ClientMsg::Unlock { item_id })
            }
            "duel_start" => {
                let item_id = v.get("item_id").and_then(|x| x.as_u64()).ok_or("DuelStart missing item_id")?;
                let item_label = v.get_str("item_label").ok_or("DuelStart missing item_label")?.to_string();
                Ok(ClientMsg::DuelStart { item_id, item_label })
            }
            "duel_mash" => {
                let item_id = v.get("item_id").and_then(|x| x.as_u64()).ok_or("DuelMash missing item_id")?;
                Ok(ClientMsg::DuelMash { item_id })
            }
            other => Err(format!("Unknown ClientMsg type: {}", other)),
        }
    }

    pub fn from_json_str(s: &str) -> Result<Self, String> {
        let val = parse_json(s).map_err(|e| format!("JSON parse error: {:?}", e))?;
        Self::from_json_value(&val)
    }
}

#[derive(Debug, Clone, PartialEq)]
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
}

impl ServerMsg {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        match self {
            ServerMsg::Welcome { client_id, room_id, peers, locks, snapshot } => {
                obj.insert("type", JsonValue::Str("welcome".into()));
                obj.insert("client_id", JsonValue::Str(client_id.clone()));
                obj.insert("room_id", JsonValue::Str(room_id.clone()));
                let p_arr = peers.iter().map(|p| p.to_json_value()).collect();
                obj.insert("peers", JsonValue::Array(p_arr));
                let mut locks_obj = JsonValue::obj();
                for (k, val) in locks {
                    locks_obj.insert(k.to_string(), JsonValue::Str(val.clone()));
                }
                obj.insert("locks", locks_obj);
                if let Some(s) = snapshot {
                    obj.insert("snapshot", JsonValue::Str(s.clone()));
                } else {
                    obj.insert("snapshot", JsonValue::Null);
                }
            }
            ServerMsg::Peers { peers } => {
                obj.insert("type", JsonValue::Str("peers".into()));
                let p_arr = peers.iter().map(|p| p.to_json_value()).collect();
                obj.insert("peers", JsonValue::Array(p_arr));
            }
            ServerMsg::Cursor { client_id, x, y } => {
                obj.insert("type", JsonValue::Str("cursor".into()));
                obj.insert("client_id", JsonValue::Str(client_id.clone()));
                obj.insert("x", JsonValue::Number(*x as f64));
                obj.insert("y", JsonValue::Number(*y as f64));
            }
            ServerMsg::Snapshot { sender_id, scene_json } => {
                obj.insert("type", JsonValue::Str("snapshot".into()));
                obj.insert("sender_id", JsonValue::Str(sender_id.clone()));
                obj.insert("scene_json", JsonValue::Str(scene_json.clone()));
            }
            ServerMsg::Locks { locks } => {
                obj.insert("type", JsonValue::Str("locks".into()));
                let mut locks_obj = JsonValue::obj();
                for (k, val) in locks {
                    locks_obj.insert(k.to_string(), JsonValue::Str(val.clone()));
                }
                obj.insert("locks", locks_obj);
            }
            ServerMsg::DuelStarted { duel } => {
                obj.insert("type", JsonValue::Str("duel_started".into()));
                obj.insert("duel", duel.to_json_value());
            }
            ServerMsg::DuelTick { duel } => {
                obj.insert("type", JsonValue::Str("duel_tick".into()));
                obj.insert("duel", duel.to_json_value());
            }
            ServerMsg::DuelEnded { item_id, winner_id, winner_name, challenger_taps, defender_taps } => {
                obj.insert("type", JsonValue::Str("duel_ended".into()));
                obj.insert("item_id", JsonValue::Number(*item_id as f64));
                obj.insert("winner_id", JsonValue::Str(winner_id.clone()));
                obj.insert("winner_name", JsonValue::Str(winner_name.clone()));
                obj.insert("challenger_taps", JsonValue::Number(*challenger_taps as f64));
                obj.insert("defender_taps", JsonValue::Number(*defender_taps as f64));
            }
        }
        obj
    }

    pub fn to_json_string(&self) -> String {
        to_json_string(&self.to_json_value())
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let t = v.get_str("type").ok_or("ServerMsg missing type")?;
        match t {
            "welcome" => {
                let client_id = v.get_str("client_id").ok_or("Welcome missing client_id")?.to_string();
                let room_id = v.get_str("room_id").ok_or("Welcome missing room_id")?.to_string();
                let mut peers = Vec::new();
                if let Some(JsonValue::Array(arr)) = v.get("peers") {
                    for item in arr {
                        peers.push(PeerInfo::from_json_value(item)?);
                    }
                }
                let mut locks = HashMap::new();
                if let Some(JsonValue::Object(obj)) = v.get("locks") {
                    for (k, val) in obj {
                        if let Ok(id) = k.parse::<u64>() {
                            if let Some(s) = val.as_str() {
                                locks.insert(id, s.to_string());
                            }
                        }
                    }
                }
                let snapshot = v.get("snapshot").and_then(|x| x.as_str()).map(|s| s.to_string());
                Ok(ServerMsg::Welcome {
                    client_id,
                    room_id,
                    peers,
                    locks,
                    snapshot,
                })
            }
            "peers" => {
                let mut peers = Vec::new();
                if let Some(JsonValue::Array(arr)) = v.get("peers") {
                    for item in arr {
                        peers.push(PeerInfo::from_json_value(item)?);
                    }
                }
                Ok(ServerMsg::Peers { peers })
            }
            "cursor" => {
                let client_id = v.get_str("client_id").ok_or("Cursor missing client_id")?.to_string();
                let x = v.get_f32("x").ok_or("Cursor missing x")?;
                let y = v.get_f32("y").ok_or("Cursor missing y")?;
                Ok(ServerMsg::Cursor { client_id, x, y })
            }
            "snapshot" => {
                let sender_id = v.get_str("sender_id").ok_or("Snapshot missing sender_id")?.to_string();
                let scene_json = v.get_str("scene_json").ok_or("Snapshot missing scene_json")?.to_string();
                Ok(ServerMsg::Snapshot { sender_id, scene_json })
            }
            "locks" => {
                let mut locks = HashMap::new();
                if let Some(JsonValue::Object(obj)) = v.get("locks") {
                    for (k, val) in obj {
                        if let Ok(id) = k.parse::<u64>() {
                            if let Some(s) = val.as_str() {
                                locks.insert(id, s.to_string());
                            }
                        }
                    }
                }
                Ok(ServerMsg::Locks { locks })
            }
            "duel_started" => {
                let duel_val = v.get("duel").ok_or("DuelStarted missing duel")?;
                let duel = DuelInfo::from_json_value(duel_val)?;
                Ok(ServerMsg::DuelStarted { duel })
            }
            "duel_tick" => {
                let duel_val = v.get("duel").ok_or("DuelTick missing duel")?;
                let duel = DuelInfo::from_json_value(duel_val)?;
                Ok(ServerMsg::DuelTick { duel })
            }
            "duel_ended" => {
                let item_id = v.get("item_id").and_then(|x| x.as_u64()).ok_or("DuelEnded missing item_id")?;
                let winner_id = v.get_str("winner_id").ok_or("DuelEnded missing winner_id")?.to_string();
                let winner_name = v.get_str("winner_name").ok_or("DuelEnded missing winner_name")?.to_string();
                let challenger_taps = v.get("challenger_taps").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
                let defender_taps = v.get("defender_taps").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
                Ok(ServerMsg::DuelEnded {
                    item_id,
                    winner_id,
                    winner_name,
                    challenger_taps,
                    defender_taps,
                })
            }
            other => Err(format!("Unknown ServerMsg type: {}", other)),
        }
    }

    pub fn from_json_str(s: &str) -> Result<Self, String> {
        let val = parse_json(s).map_err(|e| format!("JSON parse error: {:?}", e))?;
        Self::from_json_value(&val)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserProfile {
    pub id: String,
    pub email: String,
    pub name: String,
    pub avatar_url: Option<String>,
}

impl UserProfile {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("id", JsonValue::Str(self.id.clone()));
        obj.insert("email", JsonValue::Str(self.email.clone()));
        obj.insert("name", JsonValue::Str(self.name.clone()));
        if let Some(ref u) = self.avatar_url {
            obj.insert("avatar_url", JsonValue::Str(u.clone()));
        } else {
            obj.insert("avatar_url", JsonValue::Null);
        }
        obj
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let id = v.get_str("id").ok_or("UserProfile missing id")?.to_string();
        let email = v.get_str("email").ok_or("UserProfile missing email")?.to_string();
        let name = v.get_str("name").ok_or("UserProfile missing name")?.to_string();
        let avatar_url = v.get("avatar_url").and_then(|x| x.as_str()).map(|s| s.to_string());
        Ok(Self { id, email, name, avatar_url })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthMeResponse {
    pub authenticated: bool,
    pub google_enabled: bool,
    pub user: Option<UserProfile>,
}

impl AuthMeResponse {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("authenticated", JsonValue::Bool(self.authenticated));
        obj.insert("google_enabled", JsonValue::Bool(self.google_enabled));
        if let Some(ref u) = self.user {
            obj.insert("user", u.to_json_value());
        } else {
            obj.insert("user", JsonValue::Null);
        }
        obj
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let authenticated = v.get("authenticated").and_then(|x| x.as_bool()).ok_or("AuthMeResponse missing authenticated")?;
        let google_enabled = v.get("google_enabled").and_then(|x| x.as_bool()).ok_or("AuthMeResponse missing google_enabled")?;
        let user = if let Some(uv) = v.get("user") {
            if matches!(uv, JsonValue::Null) {
                None
            } else {
                Some(UserProfile::from_json_value(uv)?)
            }
        } else {
            None
        };
        Ok(Self { authenticated, google_enabled, user })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveItem {
    pub id: String,
    pub name: String,
    pub is_folder: bool,
    pub parent_id: Option<String>,
    pub modified_time: Option<String>,
    pub size_bytes: Option<u64>,
}

impl DriveItem {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("id", JsonValue::Str(self.id.clone()));
        obj.insert("name", JsonValue::Str(self.name.clone()));
        obj.insert("is_folder", JsonValue::Bool(self.is_folder));
        if let Some(ref p) = self.parent_id {
            obj.insert("parent_id", JsonValue::Str(p.clone()));
        } else {
            obj.insert("parent_id", JsonValue::Null);
        }
        if let Some(ref m) = self.modified_time {
            obj.insert("modified_time", JsonValue::Str(m.clone()));
        } else {
            obj.insert("modified_time", JsonValue::Null);
        }
        if let Some(sz) = self.size_bytes {
            obj.insert("size_bytes", JsonValue::Number(sz as f64));
        } else {
            obj.insert("size_bytes", JsonValue::Null);
        }
        obj
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let id = v.get_str("id").ok_or("DriveItem missing id")?.to_string();
        let name = v.get_str("name").ok_or("DriveItem missing name")?.to_string();
        let is_folder = v.get("is_folder").and_then(|x| x.as_bool()).ok_or("DriveItem missing is_folder")?;
        let parent_id = v.get("parent_id").and_then(|x| x.as_str()).map(|s| s.to_string());
        let modified_time = v.get("modified_time").and_then(|x| x.as_str()).map(|s| s.to_string());
        let size_bytes = v.get("size_bytes").and_then(|x| x.as_u64());
        Ok(Self { id, name, is_folder, parent_id, modified_time, size_bytes })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveListResponse {
    pub root_folder_id: String,
    pub root_folder_name: String,
    pub current_folder_id: String,
    pub items: Vec<DriveItem>,
}

impl DriveListResponse {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("root_folder_id", JsonValue::Str(self.root_folder_id.clone()));
        obj.insert("root_folder_name", JsonValue::Str(self.root_folder_name.clone()));
        obj.insert("current_folder_id", JsonValue::Str(self.current_folder_id.clone()));
        obj.insert("items", JsonValue::Array(self.items.iter().map(|i| i.to_json_value()).collect()));
        obj
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let root_folder_id = v.get_str("root_folder_id").ok_or("DriveListResponse missing root_folder_id")?.to_string();
        let root_folder_name = v.get_str("root_folder_name").unwrap_or("").to_string();
        let current_folder_id = v.get_str("current_folder_id").ok_or("DriveListResponse missing current_folder_id")?.to_string();
        let mut items = Vec::new();
        if let Some(JsonValue::Array(arr)) = v.get("items") {
            for item in arr {
                items.push(DriveItem::from_json_value(item)?);
            }
        }
        Ok(Self { root_folder_id, root_folder_name, current_folder_id, items })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveSetRootReq {
    pub folder_id: Option<String>,
    pub folder_name: Option<String>,
}

impl DriveSetRootReq {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        if let Some(ref f) = self.folder_id {
            obj.insert("folder_id", JsonValue::Str(f.clone()));
        } else {
            obj.insert("folder_id", JsonValue::Null);
        }
        if let Some(ref n) = self.folder_name {
            obj.insert("folder_name", JsonValue::Str(n.clone()));
        } else {
            obj.insert("folder_name", JsonValue::Null);
        }
        obj
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let folder_id = v.get("folder_id").and_then(|x| x.as_str()).map(|s| s.to_string());
        let folder_name = v.get("folder_name").and_then(|x| x.as_str()).map(|s| s.to_string());
        Ok(Self { folder_id, folder_name })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveFolderBrowseResponse {
    pub current_folder_id: String,
    pub folders: Vec<DriveItem>,
}

impl DriveFolderBrowseResponse {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("current_folder_id", JsonValue::Str(self.current_folder_id.clone()));
        obj.insert("folders", JsonValue::Array(self.folders.iter().map(|i| i.to_json_value()).collect()));
        obj
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let current_folder_id = v.get_str("current_folder_id").ok_or("DriveFolderBrowseResponse missing current_folder_id")?.to_string();
        let mut folders = Vec::new();
        if let Some(JsonValue::Array(arr)) = v.get("folders") {
            for item in arr {
                folders.push(DriveItem::from_json_value(item)?);
            }
        }
        Ok(Self { current_folder_id, folders })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveCreateFolderReq {
    pub name: String,
    pub parent_id: Option<String>,
}

impl DriveCreateFolderReq {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("name", JsonValue::Str(self.name.clone()));
        if let Some(ref p) = self.parent_id {
            obj.insert("parent_id", JsonValue::Str(p.clone()));
        } else {
            obj.insert("parent_id", JsonValue::Null);
        }
        obj
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let name = v.get_str("name").ok_or("DriveCreateFolderReq missing name")?.to_string();
        let parent_id = v.get("parent_id").and_then(|x| x.as_str()).map(|s| s.to_string());
        Ok(Self { name, parent_id })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveSaveDiagramReq {
    pub file_id: Option<String>,
    pub parent_folder_id: Option<String>,
    pub name: String,
    pub scene_json: String,
}

impl DriveSaveDiagramReq {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        if let Some(ref f) = self.file_id {
            obj.insert("file_id", JsonValue::Str(f.clone()));
        } else {
            obj.insert("file_id", JsonValue::Null);
        }
        if let Some(ref p) = self.parent_folder_id {
            obj.insert("parent_folder_id", JsonValue::Str(p.clone()));
        } else {
            obj.insert("parent_folder_id", JsonValue::Null);
        }
        obj.insert("name", JsonValue::Str(self.name.clone()));
        obj.insert("scene_json", JsonValue::Str(self.scene_json.clone()));
        obj
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let file_id = v.get("file_id").and_then(|x| x.as_str()).map(|s| s.to_string());
        let parent_folder_id = v.get("parent_folder_id").and_then(|x| x.as_str()).map(|s| s.to_string());
        let name = v.get_str("name").ok_or("DriveSaveDiagramReq missing name")?.to_string();
        let scene_json = v.get_str("scene_json").ok_or("DriveSaveDiagramReq missing scene_json")?.to_string();
        Ok(Self { file_id, parent_folder_id, name, scene_json })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveSaveDiagramResp {
    pub id: String,
    pub name: String,
    pub parent_folder_id: String,
}

impl DriveSaveDiagramResp {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("id", JsonValue::Str(self.id.clone()));
        obj.insert("name", JsonValue::Str(self.name.clone()));
        obj.insert("parent_folder_id", JsonValue::Str(self.parent_folder_id.clone()));
        obj
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let id = v.get_str("id").ok_or("DriveSaveDiagramResp missing id")?.to_string();
        let name = v.get_str("name").ok_or("DriveSaveDiagramResp missing name")?.to_string();
        let parent_folder_id = v.get_str("parent_folder_id").unwrap_or("").to_string();
        Ok(Self { id, name, parent_folder_id })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveLoadDiagramResp {
    pub id: String,
    pub name: String,
    pub parent_folder_id: Option<String>,
    pub scene_json: String,
}

impl DriveLoadDiagramResp {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        obj.insert("id", JsonValue::Str(self.id.clone()));
        obj.insert("name", JsonValue::Str(self.name.clone()));
        if let Some(ref p) = self.parent_folder_id {
            obj.insert("parent_folder_id", JsonValue::Str(p.clone()));
        } else {
            obj.insert("parent_folder_id", JsonValue::Null);
        }
        obj.insert("scene_json", JsonValue::Str(self.scene_json.clone()));
        obj
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let id = v.get_str("id").ok_or("DriveLoadDiagramResp missing id")?.to_string();
        let name = v.get_str("name").ok_or("DriveLoadDiagramResp missing name")?.to_string();
        let parent_folder_id = v.get("parent_folder_id").and_then(|x| x.as_str()).map(|s| s.to_string());
        let scene_json = v.get_str("scene_json").ok_or("DriveLoadDiagramResp missing scene_json")?.to_string();
        Ok(Self { id, name, parent_folder_id, scene_json })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveUpdateItemReq {
    pub name: Option<String>,
    pub new_parent_id: Option<String>,
    pub old_parent_id: Option<String>,
}

impl DriveUpdateItemReq {
    pub fn to_json_value(&self) -> JsonValue {
        let mut obj = JsonValue::obj();
        if let Some(ref n) = self.name {
            obj.insert("name", JsonValue::Str(n.clone()));
        } else {
            obj.insert("name", JsonValue::Null);
        }
        if let Some(ref p) = self.new_parent_id {
            obj.insert("new_parent_id", JsonValue::Str(p.clone()));
        } else {
            obj.insert("new_parent_id", JsonValue::Null);
        }
        if let Some(ref o) = self.old_parent_id {
            obj.insert("old_parent_id", JsonValue::Str(o.clone()));
        } else {
            obj.insert("old_parent_id", JsonValue::Null);
        }
        obj
    }

    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let name = v.get("name").and_then(|x| x.as_str()).map(|s| s.to_string());
        let new_parent_id = v.get("new_parent_id").and_then(|x| x.as_str()).map(|s| s.to_string());
        let old_parent_id = v.get("old_parent_id").and_then(|x| x.as_str()).map(|s| s.to_string());
        Ok(Self { name, new_parent_id, old_parent_id })
    }

    pub fn to_json_string(&self) -> String {
        rustflow_stdx::json::to_json_string(&self.to_json_value())
    }

    pub fn from_json_str(s: &str) -> Result<Self, String> {
        let v = rustflow_stdx::json::parse_json(s)?;
        Self::from_json_value(&v)
    }
}

macro_rules! impl_json_str_helpers {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl $ty {
                pub fn to_json_string(&self) -> String {
                    rustflow_stdx::json::to_json_string(&self.to_json_value())
                }
                pub fn from_json_str(s: &str) -> Result<Self, String> {
                    let v = rustflow_stdx::json::parse_json(s)?;
                    Self::from_json_value(&v)
                }
            }
        )+
    };
}

impl_json_str_helpers!(
    AuthMeResponse,
    DriveItem,
    DriveListResponse,
    DriveSetRootReq,
    DriveFolderBrowseResponse,
    DriveCreateFolderReq,
    DriveSaveDiagramReq,
    DriveSaveDiagramResp,
    DriveLoadDiagramResp,
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_protocol_messages() {
        let msg = ClientMsg::DuelStart {
            item_id: 42,
            item_label: "API Gateway".into(),
        };
        let raw = msg.to_json_string();
        let parsed = ClientMsg::from_json_str(&raw).unwrap();
        assert_eq!(msg, parsed);

        let srv = ServerMsg::DuelEnded {
            item_id: 42,
            winner_id: "p1".into(),
            winner_name: "Alice".into(),
            challenger_taps: 31,
            defender_taps: 24,
        };
        let sraw = srv.to_json_string();
        let sparsed = ServerMsg::from_json_str(&sraw).unwrap();
        assert_eq!(srv, sparsed);
    }
}
