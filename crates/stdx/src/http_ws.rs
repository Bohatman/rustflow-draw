//! Fast, rock-solid HTTP/1.1 + RFC 6455 WebSocket server and client codec over `std::net::{TcpListener, TcpStream}`.
//! 100% pure Rust `std`, zero external dependencies.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;

use crate::encoding::{base64_encode, url_decode};

/// HTTP Request representation
#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: String,
    pub raw_target: String,
    pub path: String,
    pub query: String,
    pub headers: Vec<(String, String)>, // lowercased header names
    pub body: Vec<u8>,
}

impl HttpRequest {
    /// Get a header value case-insensitively
    pub fn header(&self, name: &str) -> Option<&str> {
        let lower = name.to_ascii_lowercase();
        for (k, v) in &self.headers {
            if k == &lower {
                return Some(v.as_str());
            }
        }
        None
    }

    /// Get a query parameter decoded via `crate::encoding::url_decode`
    pub fn query_param(&self, key: &str) -> Option<String> {
        if self.query.is_empty() {
            return None;
        }
        for pair in self.query.split('&') {
            let mut parts = pair.splitn(2, '=');
            let k = parts.next()?;
            let v = parts.next().unwrap_or("");
            if let Ok(decoded_k) = url_decode(k) {
                if decoded_k == key {
                    return url_decode(v).ok();
                }
            }
        }
        None
    }

    /// Get a cookie value by name
    pub fn cookie(&self, name: &str) -> Option<String> {
        let cookie_header = self.header("cookie")?;
        for cookie_str in cookie_header.split(';') {
            let cookie_str = cookie_str.trim();
            let mut parts = cookie_str.splitn(2, '=');
            let k = parts.next()?.trim();
            let v = parts.next().unwrap_or("").trim();
            if k == name {
                return Some(v.to_string());
            }
        }
        None
    }

    /// Check if the request is a WebSocket upgrade request
    pub fn is_websocket_upgrade(&self) -> bool {
        let upgrade = self.header("upgrade").unwrap_or("");
        let connection = self.header("connection").unwrap_or("");
        upgrade.to_ascii_lowercase() == "websocket"
            && connection.to_ascii_lowercase().split(',').any(|s| s.trim() == "upgrade")
    }
}

/// HTTP Response representation & builder
#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn new(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    pub fn header(mut self, k: &str, v: &str) -> Self {
        self.headers.push((k.to_string(), v.to_string()));
        self
    }

    pub fn json(status: u16, body: impl Into<String>) -> Self {
        Self::new(status)
            .header("content-type", "application/json; charset=utf-8")
            .body(body.into().into_bytes())
    }

    pub fn text(status: u16, body: impl Into<String>) -> Self {
        Self::new(status)
            .header("content-type", "text/plain; charset=utf-8")
            .body(body.into().into_bytes())
    }

    pub fn html(status: u16, body: impl Into<Vec<u8>>) -> Self {
        Self::new(status)
            .header("content-type", "text/html; charset=utf-8")
            .body(body.into())
    }

    pub fn redirect(location: &str) -> Self {
        Self::new(302).header("location", location)
    }

    pub fn bytes(status: u16, content_type: &str, body: Vec<u8>) -> Self {
        Self::new(status)
            .header("content-type", content_type)
            .body(body)
    }

    pub fn body(mut self, body: Vec<u8>) -> Self {
        self.body = body;
        self
    }

    /// Write response to TcpStream with standard security headers
    pub fn write_to(&self, stream: &mut TcpStream) -> std::io::Result<()> {
        let status_text = match self.status {
            200 => "OK",
            201 => "Created",
            204 => "No Content",
            301 => "Moved Permanently",
            302 => "Found",
            304 => "Not Modified",
            400 => "Bad Request",
            401 => "Unauthorized",
            403 => "Forbidden",
            404 => "Not Found",
            500 => "Internal Server Error",
            _ => "OK",
        };

        let mut out = Vec::new();
        out.extend_from_slice(format!("HTTP/1.1 {} {}\r\n", self.status, status_text).as_bytes());

        // Standard security headers
        let mut has_x_content = false;
        let mut has_x_frame = false;
        let mut has_referrer = false;
        let mut has_content_len = false;
        let mut has_connection = false;

        for (k, v) in &self.headers {
            let lower = k.to_ascii_lowercase();
            if lower == "x-content-type-options" { has_x_content = true; }
            if lower == "x-frame-options" { has_x_frame = true; }
            if lower == "referrer-policy" { has_referrer = true; }
            if lower == "content-length" { has_content_len = true; }
            if lower == "connection" { has_connection = true; }
            out.extend_from_slice(format!("{}: {}\r\n", k, v).as_bytes());
        }

        if !has_x_content {
            out.extend_from_slice(b"X-Content-Type-Options: nosniff\r\n");
        }
        if !has_x_frame {
            out.extend_from_slice(b"X-Frame-Options: SAMEORIGIN\r\n");
        }
        if !has_referrer {
            out.extend_from_slice(b"Referrer-Policy: strict-origin-when-cross-origin\r\n");
        }
        if !has_content_len {
            out.extend_from_slice(format!("Content-Length: {}\r\n", self.body.len()).as_bytes());
        }
        if !has_connection {
            out.extend_from_slice(b"Connection: close\r\n");
        }

        out.extend_from_slice(b"\r\n");
        out.extend_from_slice(&self.body);

        stream.write_all(&out)?;
        stream.flush()?;
        Ok(())
    }
}

/// Read HTTP request from stream up to `max_body_bytes`.
/// Reads until `\r\n\r\n` (up to 64KB header limit), parses request line + headers, reads exact `Content-Length`.
pub fn read_http_request(stream: &mut TcpStream, max_body_bytes: usize) -> Result<Option<HttpRequest>, String> {
    let mut header_buf = Vec::new();
    let mut one_byte = [0u8; 1];
    const MAX_HEADER_SIZE: usize = 65536;

    loop {
        match stream.read(&mut one_byte) {
            Ok(0) => {
                if header_buf.is_empty() {
                    return Ok(None);
                }
                return Err("Unexpected EOF while reading HTTP headers".into());
            }
            Ok(_) => {
                header_buf.push(one_byte[0]);
                if header_buf.len() > MAX_HEADER_SIZE {
                    return Err("HTTP header limit exceeded (64KB)".into());
                }
                if header_buf.ends_with(b"\r\n\r\n") {
                    break;
                }
            }
            Err(e) => {
                if header_buf.is_empty() {
                    return Ok(None);
                }
                return Err(format!("IO error reading HTTP headers: {}", e));
            }
        }
    }

    let header_str = String::from_utf8_lossy(&header_buf);
    let mut lines = header_str.split("\r\n");
    let req_line = lines.next().ok_or("Missing HTTP request line")?;
    let mut req_parts = req_line.split_whitespace();
    let method = req_parts.next().ok_or("Missing HTTP method")?.to_string();
    let raw_target = req_parts.next().ok_or("Missing HTTP target")?.to_string();

    let (path, query) = if let Some(idx) = raw_target.find('?') {
        (raw_target[..idx].to_string(), raw_target[idx + 1..].to_string())
    } else {
        (raw_target.clone(), String::new())
    };

    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            break;
        }
        let mut parts = line.splitn(2, ':');
        let k = parts.next().unwrap_or("").trim().to_ascii_lowercase();
        let v = parts.next().unwrap_or("").trim().to_string();
        if !k.is_empty() {
            headers.push((k, v));
        }
    }

    // Determine Content-Length
    let mut content_length = 0usize;
    for (k, v) in &headers {
        if k == "content-length" {
            content_length = v.parse().unwrap_or(0);
        }
    }

    if content_length > max_body_bytes {
        return Err(format!("Request body size {} exceeds limit {}", content_length, max_body_bytes));
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        stream.read_exact(&mut body).map_err(|e| format!("Failed to read request body: {}", e))?;
    }

    Ok(Some(HttpRequest {
        method,
        raw_target,
        path,
        query,
        headers,
        body,
    }))
}

/// Serve static files safely preventing path traversal, guessing MIME types, and setting caching headers.
pub fn serve_static_file(static_dir: &Path, req_path: &str) -> HttpResponse {
    // Sanitize path: prevent path traversal
    let clean_path = req_path.split('?').next().unwrap_or("/");
    if clean_path.contains("..") || clean_path.contains('\0') {
        return HttpResponse::text(400, "Bad Request: Path traversal prohibited");
    }

    let mut target_path = static_dir.to_path_buf();
    let trimmed = clean_path.trim_start_matches('/');
    if trimmed.is_empty() {
        target_path.push("index.html");
    } else {
        for segment in trimmed.split('/') {
            if segment == ".." || segment == "." || segment.is_empty() {
                continue;
            }
            target_path.push(segment);
        }
    }

    // If file doesn't exist or is a directory, fall back to index.html for SPA routes
    let file_to_read = if target_path.is_file() {
        target_path
    } else {
        let mut index_path = static_dir.to_path_buf();
        index_path.push("index.html");
        index_path
    };

    match std::fs::read(&file_to_read) {
        Ok(bytes) => {
            let ext = file_to_read
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();

            let (mime, cache_control) = match ext.as_str() {
                "html" | "htm" => ("text/html; charset=utf-8", "no-cache"),
                "wasm" => ("application/wasm", "public, max-age=31536000, immutable"),
                "js" | "mjs" => ("application/javascript; charset=utf-8", "public, max-age=31536000, immutable"),
                "css" => ("text/css; charset=utf-8", "public, max-age=31536000, immutable"),
                "svg" => ("image/svg+xml", "public, max-age=31536000, immutable"),
                "png" => ("image/png", "public, max-age=31536000, immutable"),
                "jpg" | "jpeg" => ("image/jpeg", "public, max-age=31536000, immutable"),
                "json" => ("application/json; charset=utf-8", "no-cache"),
                "ico" => ("image/x-icon", "public, max-age=31536000, immutable"),
                _ => ("application/octet-stream", "no-cache"),
            };

            HttpResponse::new(200)
                .header("content-type", mime)
                .header("cache-control", cache_control)
                .body(bytes)
        }
        Err(_) => HttpResponse::text(404, "404 Not Found"),
    }
}

// RFC 6455 WebSocket Support
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WsOpcode {
    Text = 0x1,
    Binary = 0x2,
    Close = 0x8,
    Ping = 0x9,
    Pong = 0xA,
}

impl WsOpcode {
    pub fn from_u8(v: u8) -> Result<Self, String> {
        match v & 0x0F {
            0x1 => Ok(Self::Text),
            0x2 => Ok(Self::Binary),
            0x8 => Ok(Self::Close),
            0x9 => Ok(Self::Ping),
            0xA => Ok(Self::Pong),
            _ => Err(format!("Unknown WebSocket opcode: {}", v)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct WsFrame {
    pub opcode: WsOpcode,
    pub payload: Vec<u8>,
}

/// Compute Sec-WebSocket-Accept key per RFC 6455 (Key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11" -> SHA1 -> Base64)
pub fn upgrade_websocket(req: &HttpRequest, stream: &mut TcpStream) -> Result<(), String> {
    let key = req.header("sec-websocket-key").ok_or("Missing Sec-WebSocket-Key header")?;
    let accept_key = crate::crypto::websocket_accept_key(key);

    let response_raw = format!(
        "HTTP/1.1 101 Switching Protocols\r\n\
         Upgrade: websocket\r\n\
         Connection: Upgrade\r\n\
         Sec-WebSocket-Accept: {}\r\n\
         \r\n",
        accept_key
    );

    stream.write_all(response_raw.as_bytes()).map_err(|e| format!("Failed to write WebSocket handshake: {}", e))?;
    stream.flush().map_err(|e| format!("Failed to flush WebSocket handshake: {}", e))?;
    Ok(())
}

/// Read a WebSocket frame from stream, handling fragmentation, masking, and extended lengths.
pub fn read_ws_frame(stream: &mut impl Read) -> std::io::Result<WsFrame> {
    let mut current_opcode = WsOpcode::Text;
    let mut assembled_payload = Vec::new();

    loop {
        let mut header = [0u8; 2];
        stream.read_exact(&mut header)?;

        let fin = (header[0] & 0x80) != 0;
        let opcode_val = header[0] & 0x0F;
        let masked = (header[1] & 0x80) != 0;
        let mut payload_len = (header[1] & 0x7F) as u64;

        if payload_len == 126 {
            let mut ext = [0u8; 2];
            stream.read_exact(&mut ext)?;
            payload_len = u16::from_be_bytes(ext) as u64;
        } else if payload_len == 127 {
            let mut ext = [0u8; 8];
            stream.read_exact(&mut ext)?;
            payload_len = u64::from_be_bytes(ext);
        }

        if payload_len > 32 * 1024 * 1024 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "WebSocket payload length exceeds 32MB limit",
            ));
        }

        let mut masking_key = [0u8; 4];
        if masked {
            stream.read_exact(&mut masking_key)?;
        }

        let mut payload = vec![0u8; payload_len as usize];
        if payload_len > 0 {
            stream.read_exact(&mut payload)?;
        }

        if masked {
            for (i, b) in payload.iter_mut().enumerate() {
                *b ^= masking_key[i % 4];
            }
        }

        let opcode = WsOpcode::from_u8(opcode_val).map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, e)
        })?;

        // Control frames (Close, Ping, Pong) cannot be fragmented and can interrupt data frames
        if opcode == WsOpcode::Close || opcode == WsOpcode::Ping || opcode == WsOpcode::Pong {
            return Ok(WsFrame { opcode, payload });
        }

        if current_opcode == WsOpcode::Text || current_opcode == WsOpcode::Binary {
            if opcode_val != 0x0 {
                current_opcode = opcode;
            }
        }

        assembled_payload.extend_from_slice(&payload);

        if fin {
            return Ok(WsFrame {
                opcode: current_opcode,
                payload: assembled_payload,
            });
        }
    }
}

/// Write a WebSocket frame to stream. Server-to-client uses `mask: None`; client-to-server uses `mask: Some([..])`.
pub fn write_ws_frame(stream: &mut impl Write, opcode: WsOpcode, payload: &[u8], mask: Option<[u8; 4]>) -> std::io::Result<()> {
    let mut header = Vec::new();
    let opcode_byte = match opcode {
        WsOpcode::Text => 0x1,
        WsOpcode::Binary => 0x2,
        WsOpcode::Close => 0x8,
        WsOpcode::Ping => 0x9,
        WsOpcode::Pong => 0xA,
    };

    // FIN = 1, RSV = 0, Opcode
    header.push(0x80 | opcode_byte);

    let len = payload.len();
    let mask_bit = if mask.is_some() { 0x80 } else { 0 };

    if len < 126 {
        header.push(mask_bit | (len as u8));
    } else if len <= 65535 {
        header.push(mask_bit | 126);
        header.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        header.push(mask_bit | 127);
        header.extend_from_slice(&(len as u64).to_be_bytes());
    }

    stream.write_all(&header)?;

    if let Some(m) = mask {
        stream.write_all(&m)?;
        let mut masked_payload = payload.to_vec();
        for (i, b) in masked_payload.iter_mut().enumerate() {
            *b ^= m[i % 4];
        }
        stream.write_all(&masked_payload)?;
    } else {
        stream.write_all(payload)?;
    }

    stream.flush()?;
    Ok(())
}

/// Lightweight pure-std WebSocket client helper for local integration tests & native desktop collab
pub fn ws_connect_local(addr: &str, path: &str) -> Result<TcpStream, String> {
    let mut stream = TcpStream::connect(addr).map_err(|e| format!("Failed to connect to {}: {}", addr, e))?;
    
    let random_bytes = [
        (addr.len() as u8).wrapping_add(13),
        (path.len() as u8).wrapping_add(42),
        99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112
    ];
    let ws_key = base64_encode(&random_bytes);

    let req = format!(
        "GET {} HTTP/1.1\r\n\
         Host: {}\r\n\
         Upgrade: websocket\r\n\
         Connection: Upgrade\r\n\
         Sec-WebSocket-Key: {}\r\n\
         Sec-WebSocket-Version: 13\r\n\
         \r\n",
        path, addr, ws_key
    );

    stream.write_all(req.as_bytes()).map_err(|e| format!("Failed to send WS handshake request: {}", e))?;
    stream.flush().map_err(|e| format!("Failed to flush WS handshake request: {}", e))?;

    let mut response_buf = Vec::new();
    let mut one_byte = [0u8; 1];
    loop {
        stream.read_exact(&mut one_byte).map_err(|e| format!("Failed to read WS handshake response: {}", e))?;
        response_buf.push(one_byte[0]);
        if response_buf.ends_with(b"\r\n\r\n") {
            break;
        }
        if response_buf.len() > 8192 {
            return Err("WS handshake response headers too large".into());
        }
    }

    let response_str = String::from_utf8_lossy(&response_buf);
    if !response_str.starts_with("HTTP/1.1 101") && !response_str.starts_with("HTTP/1.0 101") {
        return Err(format!("WebSocket handshake failed: {}", response_str.lines().next().unwrap_or("")));
    }

    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn test_ws_frame_roundtrip_sizes() {
        let mut buf = Vec::new();
        let payload_small = b"Hello small WebSocket frame (125B)";
        
        let mask = Some([0x12, 0x34, 0x56, 0x78]);
        write_ws_frame(&mut buf, WsOpcode::Text, payload_small, mask).unwrap();

        let mut cursor = Cursor::new(buf);
        let frame = read_ws_frame(&mut cursor).unwrap();
        assert_eq!(frame.opcode, WsOpcode::Text);
        assert_eq!(frame.payload, payload_small);

        let payload_medium = vec![0xABu8; 1000];
        let mut buf_med = Vec::new();
        write_ws_frame(&mut buf_med, WsOpcode::Binary, &payload_medium, mask).unwrap();
        let mut cursor_med = Cursor::new(buf_med);
        let frame_med = read_ws_frame(&mut cursor_med).unwrap();
        assert_eq!(frame_med.opcode, WsOpcode::Binary);
        assert_eq!(frame_med.payload, payload_medium);

        let payload_large = vec![0xCDu8; 70000];
        let mut buf_large = Vec::new();
        write_ws_frame(&mut buf_large, WsOpcode::Binary, &payload_large, None).unwrap();
        let mut cursor_large = Cursor::new(buf_large);
        let frame_large = read_ws_frame(&mut cursor_large).unwrap();
        assert_eq!(frame_large.opcode, WsOpcode::Binary);
        assert_eq!(frame_large.payload, payload_large);
    }

    #[test]
    fn test_local_websocket_echo_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();

        let server_thread = thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                if let Ok(Some(req)) = read_http_request(&mut stream, 1024) {
                    if req.is_websocket_upgrade() {
                        upgrade_websocket(&req, &mut stream).unwrap();
                        if let Ok(frame) = read_ws_frame(&mut stream) {
                            write_ws_frame(&mut stream, frame.opcode, &frame.payload, None).unwrap();
                        }
                    }
                }
            }
        });

        let mut client_stream = ws_connect_local(&addr, "/ws").unwrap();
        let client_mask = Some([0x5A, 0x6B, 0x7C, 0x8D]);
        write_ws_frame(&mut client_stream, WsOpcode::Text, b"Echo test!", client_mask).unwrap();

        let echo_frame = read_ws_frame(&mut client_stream).unwrap();
        assert_eq!(echo_frame.opcode, WsOpcode::Text);
        assert_eq!(echo_frame.payload, b"Echo test!");

        server_thread.join().unwrap();
    }
}
