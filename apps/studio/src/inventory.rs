use rustflow_collab_protocol::{
    AuthMeResponse, DriveCreateFolderReq, DriveFolderBrowseResponse, DriveItem, DriveListResponse,
    DriveLoadDiagramResp, DriveSaveDiagramReq, DriveSaveDiagramResp, DriveSetRootReq,
    DriveUpdateItemReq, UserProfile,
};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use rustflow_stdx::json::{parse_json, JsonValue};

#[cfg(not(target_arch = "wasm32"))]
use rustflow_stdx::https_client::https_request;

#[derive(Debug, Clone)]
pub enum InventoryEvent {
    AuthLoaded(AuthMeResponse),
    #[allow(dead_code)]
    NativeTokenReceived(String),
    LoggedOut,
    ListLoaded(DriveListResponse),
    PickerFoldersLoaded(DriveFolderBrowseResponse),
    RootFolderChanged(String, String),
    DiagramLoaded(DriveLoadDiagramResp),
    PreviewLoaded(String, String),
    DiagramSaved(DriveSaveDiagramResp),
    Mutated(String),
    Error(String),
}

pub struct InventoryState {
    pub user: Option<UserProfile>,
    pub google_enabled: bool,
    pub auth_checked: bool,
    pub bearer_token: Option<String>,
    pub server_base: String,
    pub root_folder_id: Option<String>,
    pub root_folder_name: String,
    pub folder_stack: Vec<(String, String)>,
    pub items: Vec<DriveItem>,
    pub preview_textures: HashMap<String, egui::TextureHandle>,
    pub preview_requested: HashSet<String>,
    pub show_folder_picker: bool,
    pub picker_stack: Vec<(String, String)>,
    pub picker_folders: Vec<DriveItem>,
    pub picker_search: String,
    pub active_file_id: Option<String>,
    pub active_file_name: String,
    pub active_folder_id: Option<String>,
    pub show_modal: bool,
    pub show_setup_help: bool,
    pub list_view: bool,
    pub search: String,
    pub new_folder_name: String,
    pub show_new_folder_bar: bool,
    pub save_as_name: String,
    pub selected_item_id: Option<String>,
    pub renaming_item: Option<(String, String)>,
    pub loading: bool,
    pub last_error: Option<String>,
    events: Arc<Mutex<Vec<InventoryEvent>>>,
}

impl InventoryState {
    pub fn new() -> Self {
        #[cfg(target_arch = "wasm32")]
        let server_base = String::new();
        #[cfg(not(target_arch = "wasm32"))]
        let server_base = std::env::var("BOHAT_SERVER_URL")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "http://127.0.0.1:6130".to_string());

        Self {
            user: None,
            google_enabled: false,
            auth_checked: false,
            bearer_token: None,
            server_base,
            root_folder_id: None,
            root_folder_name: "Bohat Draw.io".to_string(),
            folder_stack: Vec::new(),
            items: Vec::new(),
            preview_textures: HashMap::new(),
            preview_requested: HashSet::new(),
            show_folder_picker: false,
            picker_stack: vec![("root".to_string(), "My Drive".to_string())],
            picker_folders: Vec::new(),
            picker_search: String::new(),
            active_file_id: None,
            active_file_name: "Untitled Diagram".to_string(),
            active_folder_id: None,
            show_modal: false,
            show_setup_help: false,
            list_view: false,
            search: String::new(),
            new_folder_name: String::new(),
            show_new_folder_bar: false,
            save_as_name: "Untitled Diagram".to_string(),
            selected_item_id: None,
            renaming_item: None,
            loading: false,
            last_error: None,
            events: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn current_folder_id(&self) -> Option<String> {
        self.folder_stack
            .last()
            .map(|(id, _)| id.clone())
            .or_else(|| self.root_folder_id.clone())
    }

    pub fn drain_events(&self) -> Vec<InventoryEvent> {
        if let Ok(mut guard) = self.events.lock() {
            std::mem::take(&mut *guard)
        } else {
            Vec::new()
        }
    }

    pub fn fetch_auth_me(&mut self, ctx: egui::Context) {
        let url = format!("{}/api/auth/me", self.server_base);
        let token = self.bearer_token.clone();
        let events = Arc::clone(&self.events);
        spawn_http_json("GET", url, None, token, ctx, move |res| {
            let ev = match res {
                Ok(body) => match AuthMeResponse::from_json_str(&body) {
                    Ok(me) => InventoryEvent::AuthLoaded(me),
                    Err(e) => InventoryEvent::Error(format!("Auth parse error: {e}")),
                },
                Err(_) => InventoryEvent::AuthLoaded(AuthMeResponse {
                    authenticated: false,
                    google_enabled: false,
                    user: None,
                }),
            };
            push_event(&events, ev);
        });
    }

    pub fn start_google_login(&mut self, ctx: egui::Context) {
        if !self.google_enabled {
            self.show_setup_help = true;
            return;
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = ctx;
            crate::wasm_host::js_navigate("/api/auth/google/login");
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = ctx;
            let base = self.server_base.clone();
            let events = Arc::clone(&self.events);
            std::thread::spawn(move || {
                use std::io::{Read, Write};
                let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:0") else {
                    push_event(
                        &events,
                        InventoryEvent::Error("Could not bind local OAuth callback port".into()),
                    );
                    return;
                };
                let Ok(addr) = listener.local_addr() else { return };
                let login_url = format!("{base}/api/auth/google/login?native_port={}", addr.port());
                open_browser_url(&login_url);
                let _ = listener.set_nonblocking(false);
                if let Ok((mut stream, _)) = listener.accept() {
                    let mut buf = [0u8; 4096];
                    if let Ok(n) = stream.read(&mut buf) {
                        let req_str = String::from_utf8_lossy(&buf[..n]);
                        if let Some(first_line) = req_str.lines().next() {
                            if let Some(path) = first_line.split_whitespace().nth(1) {
                                if let Some(q) = path.split('?').nth(1) {
                                    for pair in q.split('&') {
                                        if let Some(tok) = pair.strip_prefix("token=") {
                                            push_event(
                                                &events,
                                                InventoryEvent::NativeTokenReceived(tok.to_string()),
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                    let html = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\n<html><body style='font-family:sans-serif;padding:28px'><h2>Signed in to Bohat Draw.io!</h2><p>You can close this tab and return to the desktop app.</p></body></html>";
                    let _ = stream.write_all(html.as_bytes());
                }
            });
        }
    }

    pub fn logout(&mut self, ctx: egui::Context) {
        let url = format!("{}/api/auth/logout", self.server_base);
        let token = self.bearer_token.clone();
        let events = Arc::clone(&self.events);
        self.user = None;
        self.bearer_token = None;
        self.items.clear();
        self.preview_textures.clear();
        self.preview_requested.clear();
        self.folder_stack.clear();
        self.root_folder_id = None;
        self.active_file_id = None;
        self.show_modal = false;
        spawn_http_json("POST", url, Some("{}".to_string()), token, ctx, move |_| {
            push_event(&events, InventoryEvent::LoggedOut);
        });
    }

    pub fn fetch_folder(&mut self, folder_id: Option<String>, ctx: egui::Context) {
        if self.user.is_none() {
            return;
        }
        self.loading = true;
        self.last_error = None;
        let url = match folder_id {
            Some(ref fid) if !fid.is_empty() => {
                format!("{}/api/drive/list?folder_id={fid}", self.server_base)
            }
            _ => format!("{}/api/drive/list", self.server_base),
        };
        let token = self.bearer_token.clone();
        let events = Arc::clone(&self.events);
        spawn_http_json("GET", url, None, token, ctx, move |res| {
            let ev = match res {
                Ok(body) => match DriveListResponse::from_json_str(&body) {
                    Ok(list) => InventoryEvent::ListLoaded(list),
                    Err(e) => InventoryEvent::Error(format!("Drive list parse error: {e}")),
                },
                Err(err) => InventoryEvent::Error(err),
            };
            push_event(&events, ev);
        });
    }

    pub fn browse_drive_folders(&mut self, parent_id: Option<String>, ctx: egui::Context) {
        if self.user.is_none() {
            return;
        }
        self.loading = true;
        self.last_error = None;
        let pid = parent_id.unwrap_or_else(|| "root".to_string());
        let url = format!("{}/api/drive/browse-folders?parent_id={pid}", self.server_base);
        let token = self.bearer_token.clone();
        let events = Arc::clone(&self.events);
        spawn_http_json("GET", url, None, token, ctx, move |res| {
            let ev = match res {
                Ok(body) => match DriveFolderBrowseResponse::from_json_str(&body) {
                    Ok(parsed) => InventoryEvent::PickerFoldersLoaded(parsed),
                    Err(e) => InventoryEvent::Error(format!("Folder browse parse error: {e}")),
                },
                Err(err) => InventoryEvent::Error(err),
            };
            push_event(&events, ev);
        });
    }

    pub fn select_root_folder(
        &mut self,
        folder_id: Option<String>,
        folder_name: Option<String>,
        ctx: egui::Context,
    ) {
        if self.user.is_none() {
            return;
        }
        self.loading = true;
        self.last_error = None;
        let req = DriveSetRootReq {
            folder_id,
            folder_name,
        };
        let body = req.to_json_string();
        let url = format!("{}/api/drive/root", self.server_base);
        let token = self.bearer_token.clone();
        let events = Arc::clone(&self.events);
        spawn_http_json("POST", url, Some(body), token, ctx, move |res| {
            let ev = match res {
                Ok(txt) => match parse_json(&txt) {
                    Ok(JsonValue::Object(map)) => {
                        let mut root_id = "root".to_string();
                        let mut root_name = "Bohat Draw.io".to_string();
                        for (k, v) in map {
                            if k == "root_folder_id" {
                                if let Some(s) = v.as_str() {
                                    root_id = s.to_string();
                                }
                            } else if k == "root_folder_name" {
                                if let Some(s) = v.as_str() {
                                    root_name = s.to_string();
                                }
                            }
                        }
                        InventoryEvent::RootFolderChanged(root_id, root_name)
                    }
                    Ok(_) => InventoryEvent::Error("Invalid root response json".into()),
                    Err(e) => InventoryEvent::Error(format!("Set root parse error: {e}")),
                },
                Err(err) => InventoryEvent::Error(err),
            };
            push_event(&events, ev);
        });
    }

    pub fn create_folder(&mut self, name: String, ctx: egui::Context) {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() || self.user.is_none() {
            return;
        }
        self.loading = true;
        self.last_error = None;
        let req = DriveCreateFolderReq {
            name: trimmed.clone(),
            parent_id: self.current_folder_id(),
        };
        let body = req.to_json_string();
        let url = format!("{}/api/drive/folders", self.server_base);
        let token = self.bearer_token.clone();
        let events = Arc::clone(&self.events);
        spawn_http_json("POST", url, Some(body), token, ctx, move |res| {
            let ev = match res {
                Ok(_) => InventoryEvent::Mutated(format!("Created folder '{trimmed}'")),
                Err(err) => InventoryEvent::Error(err),
            };
            push_event(&events, ev);
        });
    }

    pub fn save_diagram(
        &mut self,
        file_id: Option<String>,
        parent_folder_id: Option<String>,
        name: String,
        scene_json: String,
        ctx: egui::Context,
    ) {
        if self.user.is_none() {
            return;
        }
        self.loading = true;
        self.last_error = None;
        let req = DriveSaveDiagramReq {
            file_id,
            parent_folder_id: parent_folder_id.or_else(|| self.current_folder_id()),
            name,
            scene_json,
        };
        let body = req.to_json_string();
        let url = format!("{}/api/drive/diagrams", self.server_base);
        let token = self.bearer_token.clone();
        let events = Arc::clone(&self.events);
        spawn_http_json("POST", url, Some(body), token, ctx, move |res| {
            let ev = match res {
                Ok(txt) => match DriveSaveDiagramResp::from_json_str(&txt) {
                    Ok(saved) => InventoryEvent::DiagramSaved(saved),
                    Err(e) => InventoryEvent::Error(format!("Save parse error: {e}")),
                },
                Err(err) => InventoryEvent::Error(err),
            };
            push_event(&events, ev);
        });
    }

    pub fn load_diagram(&mut self, file_id: String, ctx: egui::Context) {
        if self.user.is_none() {
            return;
        }
        self.loading = true;
        self.last_error = None;
        let url = format!("{}/api/drive/diagrams/{file_id}", self.server_base);
        let token = self.bearer_token.clone();
        let events = Arc::clone(&self.events);
        spawn_http_json("GET", url, None, token, ctx, move |res| {
            let ev = match res {
                Ok(txt) => match DriveLoadDiagramResp::from_json_str(&txt) {
                    Ok(loaded) => InventoryEvent::DiagramLoaded(loaded),
                    Err(e) => InventoryEvent::Error(format!("Load parse error: {e}")),
                },
                Err(err) => InventoryEvent::Error(err),
            };
            push_event(&events, ev);
        });
    }

    pub fn request_diagram_preview(&mut self, file_id: String, cache_key: String, ctx: egui::Context) {
        if self.user.is_none()
            || self.preview_textures.contains_key(&cache_key)
            || !self.preview_requested.insert(cache_key.clone())
        {
            return;
        }
        let url = format!("{}/api/drive/diagrams/{file_id}", self.server_base);
        let token = self.bearer_token.clone();
        let events = Arc::clone(&self.events);
        spawn_http_json("GET", url, None, token, ctx, move |res| {
            if let Ok(txt) = res {
                if let Ok(loaded) = DriveLoadDiagramResp::from_json_str(&txt) {
                    push_event(&events, InventoryEvent::PreviewLoaded(cache_key, loaded.scene_json));
                }
            }
        });
    }

    pub fn rename_item(&mut self, item_id: String, new_name: String, ctx: egui::Context) {
        let trimmed = new_name.trim().to_string();
        if trimmed.is_empty() || self.user.is_none() {
            return;
        }
        self.loading = true;
        self.last_error = None;
        let req = DriveUpdateItemReq {
            name: Some(trimmed.clone()),
            new_parent_id: None,
            old_parent_id: None,
        };
        let body = req.to_json_string();
        let url = format!("{}/api/drive/items/{item_id}", self.server_base);
        let token = self.bearer_token.clone();
        let events = Arc::clone(&self.events);
        spawn_http_json("PATCH", url, Some(body), token, ctx, move |res| {
            let ev = match res {
                Ok(_) => InventoryEvent::Mutated(format!("Renamed to '{trimmed}'")),
                Err(err) => InventoryEvent::Error(err),
            };
            push_event(&events, ev);
        });
    }

    pub fn move_item_to_folder(
        &mut self,
        item_id: String,
        old_parent: String,
        new_parent: String,
        ctx: egui::Context,
    ) {
        if self.user.is_none() {
            return;
        }
        self.loading = true;
        self.last_error = None;
        let req = DriveUpdateItemReq {
            name: None,
            new_parent_id: Some(new_parent),
            old_parent_id: Some(old_parent),
        };
        let body = req.to_json_string();
        let url = format!("{}/api/drive/items/{item_id}", self.server_base);
        let token = self.bearer_token.clone();
        let events = Arc::clone(&self.events);
        spawn_http_json("PATCH", url, Some(body), token, ctx, move |res| {
            let ev = match res {
                Ok(_) => InventoryEvent::Mutated("Moved item".to_string()),
                Err(err) => InventoryEvent::Error(err),
            };
            push_event(&events, ev);
        });
    }

    pub fn delete_item(&mut self, item_id: String, ctx: egui::Context) {
        if self.user.is_none() {
            return;
        }
        self.loading = true;
        self.last_error = None;
        let url = format!("{}/api/drive/items/{item_id}", self.server_base);
        let token = self.bearer_token.clone();
        let events = Arc::clone(&self.events);
        spawn_http_json("DELETE", url, None, token, ctx, move |res| {
            let ev = match res {
                Ok(_) => InventoryEvent::Mutated("Moved to Google Drive Trash".to_string()),
                Err(err) => InventoryEvent::Error(err),
            };
            push_event(&events, ev);
        });
    }
}

pub(crate) fn format_http_error(status: u16, text: &str) -> String {
    if let Ok(v) = parse_json(text) {
        if let Some(JsonValue::Object(map)) = Some(&v) {
            for (k, val) in map {
                if k == "error" {
                    if let Some(msg) = val.as_str() {
                        return msg.to_string();
                    }
                }
            }
        }
    }
    if text.trim_start().starts_with('<') {
        return format!("HTTP {status} (server/gateway error — please retry or Sign Out & Sign In again)");
    }
    format!("HTTP {status}: {}", text.chars().take(180).collect::<String>())
}

fn push_event(events: &Arc<Mutex<Vec<InventoryEvent>>>, ev: InventoryEvent) {
    if let Ok(mut guard) = events.lock() {
        guard.push(ev);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn open_browser_url(url: &str) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_http_json(
    method: &'static str,
    url: String,
    body: Option<String>,
    bearer: Option<String>,
    ctx: egui::Context,
    on_done: impl FnOnce(Result<String, String>) + Send + 'static,
) {
    let _ = ctx;
    std::thread::spawn(move || {
        let mut owned_headers = Vec::new();
        if let Some(tok) = bearer {
            owned_headers.push(("Authorization", format!("Bearer {tok}")));
        }
        if body.is_some() {
            owned_headers.push(("Content-Type", "application/json".to_string()));
        }
        let header_refs: Vec<(&str, &str)> = owned_headers
            .iter()
            .map(|(k, v)| (*k, v.as_str()))
            .collect();
        let body_bytes = body.map(|b| b.into_bytes());

        let res = match https_request(method, &url, &header_refs, body_bytes.as_deref()) {
            Ok(resp) => {
                let text = String::from_utf8_lossy(&resp.body).to_string();
                if (200..300).contains(&resp.status) {
                    Ok(text)
                } else {
                    Err(format_http_error(resp.status, &text))
                }
            }
            Err(e) => Err(format!("Network error: {e}")),
        };
        on_done(res);
    });
}

#[cfg(target_arch = "wasm32")]
fn spawn_http_json(
    method: &'static str,
    url: String,
    body: Option<String>,
    _bearer: Option<String>,
    ctx: egui::Context,
    on_done: impl FnOnce(Result<String, String>) + 'static,
) {
    crate::wasm_host::js_http_fetch(method, &url, body.as_deref(), move |res| {
        on_done(res);
        ctx.request_repaint();
    });
}
