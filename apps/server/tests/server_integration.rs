use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use rustflow_collab_protocol::{ClientMsg, ServerMsg};
use rustflow_server::{spawn_server, ServerConfig};
use rustflow_stdx::http_ws::{read_ws_frame, write_ws_frame, ws_connect_local, WsOpcode};
use rustflow_stdx::json::{parse_json, JsonValue};

struct RawHttpResp {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl RawHttpResp {
    fn header(&self, name: &str) -> Option<&str> {
        let target = name.to_ascii_lowercase();
        for (k, v) in &self.headers {
            if k == &target {
                return Some(v.as_str());
            }
        }
        None
    }

    fn all_headers(&self, name: &str) -> Vec<&str> {
        let target = name.to_ascii_lowercase();
        self.headers
            .iter()
            .filter(|(k, _)| k == &target)
            .map(|(_, v)| v.as_str())
            .collect()
    }

    fn body_str(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

fn send_http(addr: SocketAddr, method: &str, target: &str, extra_headers: &[(&str, &str)]) -> RawHttpResp {
    let mut stream = TcpStream::connect(addr).expect("connect to ephemeral server");
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

    let mut req = format!(
        "{} {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
        method, target, addr
    );
    for (k, v) in extra_headers {
        req.push_str(&format!("{}: {}\r\n", k, v));
    }
    req.push_str("\r\n");
    stream.write_all(req.as_bytes()).unwrap();
    stream.flush().unwrap();

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();

    let sep = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("HTTP response missing CRLFCRLF");
    let head_str = String::from_utf8_lossy(&raw[..sep]);
    let body = raw[sep + 4..].to_vec();

    let mut lines = head_str.split("\r\n");
    let status_line = lines.next().expect("missing status line");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .expect("missing status code")
        .parse()
        .expect("invalid status code");

    let mut headers = Vec::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }

    RawHttpResp {
        status,
        headers,
        body,
    }
}

fn start_ephemeral_server(static_dir: PathBuf) -> SocketAddr {
    let cfg = ServerConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        static_dir,
    };
    let (addr, _state) = spawn_server(cfg).expect("spawn ephemeral server");
    addr
}

fn make_temp_static_dir(tag: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("static_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.html"), b"<!doctype html><html><body>Bohat</body></html>").unwrap();
    std::fs::write(dir.join("app.js"), b"console.log('bohat');").unwrap();
    std::fs::write(dir.join("app_bg.wasm"), b"\x00asm\x01\x00\x00\x00").unwrap();
    dir
}

#[test]
fn http_healthz_version_auth_and_drive_unauthenticated() {
    let static_dir = make_temp_static_dir("api");
    let addr = start_ephemeral_server(static_dir);

    // 1. GET /healthz
    let healthz = send_http(addr, "GET", "/healthz", &[]);
    assert_eq!(healthz.status, 200);
    assert_eq!(healthz.header("cache-control"), Some("no-store"));
    assert_eq!(healthz.header("x-content-type-options"), Some("nosniff"));
    let hj = parse_json(&healthz.body_str()).expect("/healthz should return valid JSON");
    assert_eq!(hj.get_str("status"), Some("ok"));
    assert_eq!(hj.get_str("engine"), Some("pure-rust-std-zero-deps"));

    // 2. GET /api/version
    let version = send_http(addr, "GET", "/api/version", &[]);
    assert_eq!(version.status, 200);
    assert_eq!(version.header("cache-control"), Some("no-store"));
    let vj = parse_json(&version.body_str()).expect("/api/version should return valid JSON");
    assert_eq!(vj.get_str("status"), Some("ok"));

    // 3. GET /api/auth/me (unauthenticated guest)
    let auth_me = send_http(addr, "GET", "/api/auth/me", &[]);
    assert_eq!(auth_me.status, 200);
    let mj = parse_json(&auth_me.body_str()).expect("/api/auth/me should return JSON");
    assert_eq!(mj.get_bool("authenticated"), Some(false));
    assert_eq!(mj.get("user"), Some(&JsonValue::Null));

    // 4. POST /api/auth/logout clears session cookie
    let logout = send_http(addr, "POST", "/api/auth/logout", &[("Cookie", "bohat_session=dummy-token")]);
    assert_eq!(logout.status, 200);
    let set_cookies = logout.all_headers("set-cookie");
    assert!(
        set_cookies.iter().any(|c| c.contains("bohat_session=;") && c.contains("Max-Age=0")),
        "expected Set-Cookie clearing bohat_session, got {:?}",
        set_cookies
    );
    let lj = parse_json(&logout.body_str()).expect("/api/auth/logout should return JSON");
    assert_eq!(lj.get_bool("ok"), Some(true));

    // 5. GET /api/drive/list without cookie returns 401 JSON {"error": ...} (never 502)
    let drive = send_http(addr, "GET", "/api/drive/list", &[]);
    assert_eq!(drive.status, 401);
    let dj = parse_json(&drive.body_str()).expect("/api/drive/list 401 should return JSON");
    assert!(
        dj.get_str("error").map(|s| !s.is_empty()).unwrap_or(false),
        "expected non-empty JSON error field, got {:?}",
        dj
    );
}

#[test]
fn http_static_cache_headers_and_path_traversal_blocked() {
    let static_dir = make_temp_static_dir("static");
    let addr = start_ephemeral_server(static_dir);

    // / -> index.html with Cache-Control: no-cache
    let root = send_http(addr, "GET", "/", &[]);
    assert_eq!(root.status, 200);
    assert_eq!(root.header("cache-control"), Some("no-cache"));
    assert!(root.body_str().contains("Bohat"));

    // .js -> immutable 1-year cache
    let js = send_http(addr, "GET", "/app.js", &[]);
    assert_eq!(js.status, 200);
    assert_eq!(js.header("cache-control"), Some("public, max-age=31536000, immutable"));
    assert!(js.header("content-type").unwrap_or("").contains("javascript"));

    // .wasm -> immutable 1-year cache
    let wasm = send_http(addr, "GET", "/app_bg.wasm", &[]);
    assert_eq!(wasm.status, 200);
    assert_eq!(wasm.header("cache-control"), Some("public, max-age=31536000, immutable"));
    assert_eq!(wasm.header("content-type"), Some("application/wasm"));

    // Path traversal blocked
    let trav1 = send_http(addr, "GET", "/../../etc/passwd", &[]);
    assert_eq!(trav1.status, 400);
    assert!(!trav1.body_str().contains("root:"));

    let trav2 = send_http(addr, "GET", "/sub/../../../etc/passwd", &[]);
    assert_eq!(trav2.status, 400);
    assert!(!trav2.body_str().contains("root:"));
}

fn recv_server_msg(ws: &mut TcpStream) -> ServerMsg {
    loop {
        let frame = read_ws_frame(ws).expect("read ws frame");
        if frame.opcode == WsOpcode::Text {
            let text = String::from_utf8_lossy(&frame.payload);
            return ServerMsg::from_json_str(&text)
                .unwrap_or_else(|e| panic!("invalid ServerMsg {:?}: {}", text, e));
        }
    }
}

fn send_client_msg(ws: &mut TcpStream, msg: &ClientMsg, mask: [u8; 4]) {
    write_ws_frame(ws, WsOpcode::Text, msg.to_json_string().as_bytes(), Some(mask))
        .expect("write ws frame");
}

fn recv_until<F>(ws: &mut TcpStream, timeout: Duration, mut pred: F) -> ServerMsg
where
    F: FnMut(&ServerMsg) -> bool,
{
    let start = Instant::now();
    ws.set_read_timeout(Some(timeout)).unwrap();
    loop {
        assert!(start.elapsed() < timeout, "timed out waiting for expected ServerMsg");
        let msg = recv_server_msg(ws);
        if pred(&msg) {
            return msg;
        }
    }
}

#[test]
fn ws_qa_room_join_cursor_snapshot_lock_unlock_and_duel_completion() {
    let static_dir = make_temp_static_dir("ws");
    let addr = start_ephemeral_server(static_dir);
    let host_port = format!("127.0.0.1:{}", addr.port());

    let mask1 = [0x12, 0x34, 0x56, 0x78];
    let mask2 = [0x9A, 0xBC, 0xDE, 0xF0];

    // 1. Connect Client 1 & Join
    let mut ws1 = ws_connect_local(&host_port, "/ws?room=qa-room").expect("ws1 connect");
    let ws1_id = match recv_server_msg(&mut ws1) {
        ServerMsg::Welcome { client_id, room_id, snapshot, .. } => {
            assert_eq!(room_id, "qa-room");
            assert_eq!(snapshot, None);
            client_id
        }
        other => panic!("expected Welcome for ws1, got {:?}", other),
    };
    send_client_msg(
        &mut ws1,
        &ClientMsg::Join {
            name: "Alice".into(),
            color: "#ff0000".into(),
        },
        mask1,
    );
    let _ = recv_until(&mut ws1, Duration::from_secs(2), |m| {
        matches!(m, ServerMsg::Peers { peers } if peers.iter().any(|p| p.id == ws1_id && p.name == "Alice"))
    });

    // 2. Connect Client 2 & Join
    let mut ws2 = ws_connect_local(&host_port, "/ws?room=qa-room").expect("ws2 connect");
    let ws2_id = match recv_server_msg(&mut ws2) {
        ServerMsg::Welcome { client_id, room_id, .. } => {
            assert_eq!(room_id, "qa-room");
            client_id
        }
        other => panic!("expected Welcome for ws2, got {:?}", other),
    };
    send_client_msg(
        &mut ws2,
        &ClientMsg::Join {
            name: "Bob".into(),
            color: "#00ff00".into(),
        },
        mask2,
    );
    let _ = recv_until(&mut ws1, Duration::from_secs(2), |m| {
        matches!(m, ServerMsg::Peers { peers } if peers.iter().any(|p| p.id == ws2_id && p.name == "Bob"))
    });
    let _ = recv_until(&mut ws2, Duration::from_secs(2), |m| {
        matches!(m, ServerMsg::Peers { peers } if peers.len() >= 2 && peers.iter().any(|p| p.name == "Alice") && peers.iter().any(|p| p.name == "Bob"))
    });

    // 3. Cursor broadcast
    send_client_msg(&mut ws1, &ClientMsg::Cursor { x: 120.5, y: 240.25 }, mask1);
    let cursor_msg = recv_until(&mut ws2, Duration::from_secs(2), |m| {
        matches!(m, ServerMsg::Cursor { .. })
    });
    assert_eq!(
        cursor_msg,
        ServerMsg::Cursor {
            client_id: ws1_id.clone(),
            x: 120.5,
            y: 240.25,
        }
    );

    // 4. Snapshot broadcast & late-joiner Welcome snapshot
    let scene = r#"{"nodes":[{"id":1,"label":"Gateway"}]}"#.to_string();
    send_client_msg(
        &mut ws1,
        &ClientMsg::Snapshot {
            scene_json: scene.clone(),
        },
        mask1,
    );
    let snap_msg = recv_until(&mut ws2, Duration::from_secs(2), |m| {
        matches!(m, ServerMsg::Snapshot { .. })
    });
    assert_eq!(
        snap_msg,
        ServerMsg::Snapshot {
            sender_id: ws1_id.clone(),
            scene_json: scene.clone(),
        }
    );

    // Late joiner ws3 sees snapshot in Welcome
    let mut ws3 = ws_connect_local(&host_port, "/ws?room=qa-room").expect("ws3 connect");
    match recv_server_msg(&mut ws3) {
        ServerMsg::Welcome { room_id, snapshot, .. } => {
            assert_eq!(room_id, "qa-room");
            assert_eq!(snapshot, Some(scene));
        }
        other => panic!("expected Welcome with snapshot for ws3, got {:?}", other),
    }
    let _ = write_ws_frame(&mut ws3, WsOpcode::Close, &[], Some(mask1));
    drop(ws3);
    // Drain ws3 peer leave updates
    let _ = recv_until(&mut ws1, Duration::from_secs(2), |m| {
        matches!(m, ServerMsg::Peers { peers } if peers.len() == 2)
    });
    let _ = recv_until(&mut ws2, Duration::from_secs(2), |m| {
        matches!(m, ServerMsg::Peers { peers } if peers.len() == 2)
    });

    // 5. Lock & Unlock (and ensure ws2 cannot steal ws1's lock directly)
    send_client_msg(&mut ws1, &ClientMsg::Lock { item_id: 77 }, mask1);
    let _ = recv_until(&mut ws2, Duration::from_secs(2), |m| {
        matches!(m, ServerMsg::Locks { locks } if locks.get(&77) == Some(&ws1_id))
    });
    let _ = recv_until(&mut ws1, Duration::from_secs(2), |m| {
        matches!(m, ServerMsg::Locks { locks } if locks.get(&77) == Some(&ws1_id))
    });

    // ws2 cannot overwrite ws1's lock directly
    send_client_msg(&mut ws2, &ClientMsg::Lock { item_id: 77 }, mask2);

    // ws1 unlocks item 77
    send_client_msg(&mut ws1, &ClientMsg::Unlock { item_id: 77 }, mask1);
    let _ = recv_until(&mut ws2, Duration::from_secs(2), |m| {
        matches!(m, ServerMsg::Locks { locks } if !locks.contains_key(&77))
    });
    let _ = recv_until(&mut ws1, Duration::from_secs(2), |m| {
        matches!(m, ServerMsg::Locks { locks } if !locks.contains_key(&77))
    });

    // 6. Ownership Duel completion: ws1 holds lock 88, ws2 challenges & wins via mashes
    send_client_msg(&mut ws1, &ClientMsg::Lock { item_id: 88 }, mask1);
    let _ = recv_until(&mut ws2, Duration::from_secs(2), |m| {
        matches!(m, ServerMsg::Locks { locks } if locks.get(&88) == Some(&ws1_id))
    });

    send_client_msg(
        &mut ws2,
        &ClientMsg::DuelStart {
            item_id: 88,
            item_label: "DB Cluster".into(),
        },
        mask2,
    );
    let started = recv_until(&mut ws1, Duration::from_secs(2), |m| {
        matches!(m, ServerMsg::DuelStarted { .. })
    });
    match started {
        ServerMsg::DuelStarted { duel } => {
            assert_eq!(duel.item_id, 88);
            assert_eq!(duel.challenger_id, ws2_id);
            assert_eq!(duel.defender_id, ws1_id);
        }
        _ => unreachable!(),
    }

    for _ in 0..6 {
        send_client_msg(&mut ws2, &ClientMsg::DuelMash { item_id: 88 }, mask2);
    }
    for _ in 0..2 {
        send_client_msg(&mut ws1, &ClientMsg::DuelMash { item_id: 88 }, mask1);
    }

    // Wait for the 5-second duel timer to end and inspect DuelEnded + final Locks
    let deadline = Instant::now() + Duration::from_secs(8);
    ws2.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
    let mut saw_ended = false;
    let mut latest_locks: HashMap<u64, String> = HashMap::new();
    while Instant::now() < deadline {
        match recv_server_msg(&mut ws2) {
            ServerMsg::Locks { locks } => {
                latest_locks = locks;
                if saw_ended {
                    break;
                }
            }
            ServerMsg::DuelEnded {
                item_id,
                winner_id,
                winner_name,
                challenger_taps,
                defender_taps,
            } => {
                assert_eq!(item_id, 88);
                assert_eq!(winner_id, ws2_id);
                assert_eq!(winner_name, "Bob");
                assert_eq!(challenger_taps, 6);
                assert_eq!(defender_taps, 2);
                saw_ended = true;
                if latest_locks.get(&88) == Some(&ws2_id) {
                    break;
                }
            }
            _ => {}
        }
    }
    assert!(saw_ended, "expected DuelEnded within 8s");
    assert_eq!(latest_locks.get(&88), Some(&ws2_id));
}
