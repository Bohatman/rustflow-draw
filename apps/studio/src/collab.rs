use rustflow_collab_protocol::{ClientMsg, DuelInfo, PeerInfo, ServerMsg};
use std::collections::HashMap;

#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{self, Receiver, Sender};
#[cfg(not(target_arch = "wasm32"))]
use std::thread;
#[cfg(not(target_arch = "wasm32"))]
use rustflow_stdx::http_ws::{ws_connect_local, read_ws_frame, write_ws_frame, WsOpcode};

pub struct CollabClient {
    pub room_id: String,
    pub display_name: String,
    pub user_color: String,
    pub client_id: Option<String>,
    pub connected: bool,
    pub peers: Vec<PeerInfo>,
    pub locks: HashMap<u64, String>,
    pub active_duel: Option<DuelInfo>,
    pub last_duel_banner: Option<String>,
    #[cfg(target_arch = "wasm32")]
    ws_id: Option<u32>,
    #[cfg(not(target_arch = "wasm32"))]
    tx: Option<Sender<ClientMsg>>,
    #[cfg(not(target_arch = "wasm32"))]
    rx: Option<Receiver<ServerMsg>>,
}

impl Default for CollabClient {
    fn default() -> Self {
        Self {
            room_id: "lobby".to_string(),
            display_name: "Architect".to_string(),
            user_color: "#3b82f6".to_string(),
            client_id: None,
            connected: false,
            peers: Vec::new(),
            locks: HashMap::new(),
            active_duel: None,
            last_duel_banner: None,
            #[cfg(target_arch = "wasm32")]
            ws_id: None,
            #[cfg(not(target_arch = "wasm32"))]
            tx: None,
            #[cfg(not(target_arch = "wasm32"))]
            rx: None,
        }
    }
}

impl CollabClient {
    pub fn connect(&mut self, url: &str, room_id: &str, ctx: egui::Context) {
        let _ = &ctx;
        self.disconnect();
        self.room_id = room_id.to_string();

        #[cfg(target_arch = "wasm32")]
        {
            let id = crate::wasm_host::js_ws_connect(url);
            self.ws_id = Some(id);
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut addr = "127.0.0.1:6130".to_string();
            let mut path = format!("/ws?room={room_id}");
            if let Some(stripped) = url.strip_prefix("ws://") {
                if let Some(idx) = stripped.find('/') {
                    addr = stripped[..idx].to_string();
                    path = stripped[idx..].to_string();
                } else {
                    addr = stripped.to_string();
                }
            }

            let (client_msg_tx, client_msg_rx) = mpsc::channel::<ClientMsg>();
            let (server_msg_tx, server_msg_rx) = mpsc::channel::<ServerMsg>();
            self.tx = Some(client_msg_tx);
            self.rx = Some(server_msg_rx);

            thread::spawn(move || {
                match ws_connect_local(&addr, &path) {
                    Ok(mut stream) => {
                        let _ = stream.set_nonblocking(true);
                        loop {
                            while let Ok(msg) = client_msg_rx.try_recv() {
                                let txt = msg.to_json_string();
                                let _ = write_ws_frame(
                                    &mut stream,
                                    WsOpcode::Text,
                                    txt.as_bytes(),
                                    Some([0x42, 0x6f, 0x68, 0x74]),
                                );
                            }

                            match read_ws_frame(&mut stream) {
                                Ok(frame) => {
                                    if frame.opcode == WsOpcode::Close {
                                        break;
                                    }
                                    if frame.opcode == WsOpcode::Text || frame.opcode == WsOpcode::Binary {
                                        if let Ok(s) = std::str::from_utf8(&frame.payload) {
                                            if let Ok(srv_msg) = ServerMsg::from_json_str(s) {
                                                let _ = server_msg_tx.send(srv_msg);
                                            }
                                        }
                                    }
                                }
                                Err(_) => {
                                    thread::sleep(std::time::Duration::from_millis(10));
                                }
                            }
                        }
                    }
                    Err(_) => {}
                }
            });
        }
    }

    pub fn disconnect(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(id) = self.ws_id.take() {
                crate::wasm_host::js_ws_close(id);
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.tx = None;
            self.rx = None;
        }

        self.connected = false;
        self.client_id = None;
        self.peers.clear();
        self.locks.clear();
        self.active_duel = None;
    }

    pub fn send(&mut self, msg: &ClientMsg) {
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(id) = self.ws_id {
                let txt = msg.to_json_string();
                crate::wasm_host::js_ws_send(id, &txt);
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(tx) = &self.tx {
                let _ = tx.send(msg.clone());
            }
        }
    }

    pub fn poll(&mut self) -> Vec<ServerMsg> {
        let mut incoming = Vec::new();

        let mut should_send_join = false;

        #[cfg(target_arch = "wasm32")]
        {
            if let Some(id) = self.ws_id {
                let events = crate::wasm_host::drain_ws_events(id);
                for ev in events {
                    match ev {
                        crate::wasm_host::HostWsEvent::Opened => {
                            self.connected = true;
                            should_send_join = true;
                        }
                        crate::wasm_host::HostWsEvent::Closed => {
                            self.connected = false;
                        }
                        crate::wasm_host::HostWsEvent::Text(txt) => {
                            if let Ok(msg) = ServerMsg::from_json_str(&txt) {
                                incoming.push(msg);
                            }
                        }
                    }
                }
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(rx) = &self.rx {
                while let Ok(msg) = rx.try_recv() {
                    if matches!(msg, ServerMsg::Welcome { .. }) {
                        self.connected = true;
                        should_send_join = true;
                    }
                    incoming.push(msg);
                }
            }
        }

        for msg in &incoming {
            match msg {
                ServerMsg::Welcome {
                    client_id,
                    peers,
                    locks,
                    ..
                } => {
                    self.client_id = Some(client_id.clone());
                    self.peers = peers.clone();
                    self.locks = locks.clone();
                    self.connected = true;
                }
                ServerMsg::Peers { peers } => {
                    self.peers = peers.clone();
                }
                ServerMsg::Cursor { client_id, x, y } => {
                    if let Some(p) = self.peers.iter_mut().find(|p| p.id == *client_id) {
                        p.cursor = Some([*x, *y]);
                    }
                }
                ServerMsg::Locks { locks } => {
                    self.locks = locks.clone();
                }
                ServerMsg::DuelStarted { duel } | ServerMsg::DuelTick { duel } => {
                    self.active_duel = Some(duel.clone());
                }
                ServerMsg::DuelEnded {
                    winner_name,
                    challenger_taps,
                    defender_taps,
                    ..
                } => {
                    self.active_duel = None;
                    self.last_duel_banner = Some(format!(
                        "{winner_name} won ownership ({challenger_taps} vs {defender_taps})"
                    ));
                }
                ServerMsg::Snapshot { .. } => {}
            }
        }

        if should_send_join {
            self.send(&ClientMsg::Join {
                name: self.display_name.clone(),
                color: self.user_color.clone(),
            });
        }

        incoming
    }

    pub fn locked_by_other(&self, item_id: u64) -> Option<String> {
        let owner = self.locks.get(&item_id)?;
        if self.client_id.as_deref() == Some(owner.as_str()) {
            return None;
        }
        let name = self
            .peers
            .iter()
            .find(|p| p.id == *owner)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| owner.clone());
        Some(name)
    }
}
