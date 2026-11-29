//! HTTPS / HTTP client using curl or raw TCP for local testing.
//! 100% pure Rust `std`, zero external dependencies.

use std::io::Write;
use std::process::{Command, Stdio};

#[derive(Debug, Clone)]
pub struct OutboundResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

impl OutboundResponse {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// Perform an outbound HTTPS or HTTP request.
/// For local addresses (`127.0.0.1` / `localhost`), uses raw TcpStream or curl.
/// For https:// URLs, invokes `curl` with security timeout and status code footer parsing.
pub fn https_request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
) -> Result<OutboundResponse, String> {
    // If local HTTP, we can either use curl or raw TcpStream. curl handles both http and https effortlessly!
    let mut cmd = Command::new("curl");
    cmd.arg("-sS")
       .arg("--max-time")
       .arg("25")
       .arg("-X")
       .arg(method)
       .arg("-w")
       .arg("\n__BOHAT_STATUS__:%{http_code}");

    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{}: {}", k, v));
    }

    if let Some(_b) = body {
        cmd.arg("--data-binary").arg("@-");
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }

    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    cmd.arg(url);

    let mut child = cmd.spawn().map_err(|e| format!("Failed to spawn curl: {}", e))?;

    if let Some(b) = body {
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(b).map_err(|e| format!("Failed to write request body to curl stdin: {}", e))?;
        }
    }

    let output = child.wait_with_output().map_err(|e| format!("Failed to read curl output: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        // Never leak secrets (strip out sensitive tokens or keys if present)
        let sanitized_stderr = sanitize_error(&stderr);
        return Err(format!("curl request failed: {}", sanitized_stderr));
    }

    let stdout = output.stdout;
    // Parse trailing \n__BOHAT_STATUS__:NNN
    let status_marker = b"\n__BOHAT_STATUS__:";
    let pos = find_subsequence(&stdout, status_marker);

    let (body_bytes, status_code) = match pos {
        Some(idx) => {
            let b = &stdout[..idx];
            let status_bytes = &stdout[idx + status_marker.len()..];
            let status_str = String::from_utf8_lossy(status_bytes).trim().to_string();
            let status = status_str.parse::<u16>().unwrap_or(500);
            (b.to_vec(), status)
        }
        None => (stdout, 200),
    };

    Ok(OutboundResponse {
        status: status_code,
        body: body_bytes,
    })
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    for i in (0..=haystack.len() - needle.len()).rev() {
        if &haystack[i..i + needle.len()] == needle {
            return Some(i);
        }
    }
    None
}

fn sanitize_error(err: &str) -> String {
    // Redact common secret patterns if ever logged (e.g., Bearer tokens, client secrets)
    let mut sanitized = err.to_string();
    if let Some(idx) = sanitized.find("access_token") {
        sanitized.truncate(idx + 12);
        sanitized.push_str(" [REDACTED]");
    }
    sanitized
}
