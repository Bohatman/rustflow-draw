#[cfg(not(target_arch = "wasm32"))]
pub fn copy_png_to_clipboard(png_bytes: &[u8]) -> Result<String, String> {
    copy_png_to_system_clipboard(png_bytes)?;
    Ok("Copied 2x PNG picture to clipboard (ready to paste into PowerPoint / Slides)".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn copy_png_to_system_clipboard(png_bytes: &[u8]) -> Result<(), String> {
    // Try wl-copy or xclip
    if let Ok(mut child) = std::process::Command::new("wl-copy")
        .arg("--type")
        .arg("image/png")
        .stdin(std::process::Stdio::piped())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(png_bytes);
        }
        let _ = child.wait();
        return Ok(());
    }

    if let Ok(mut child) = std::process::Command::new("xclip")
        .arg("-selection")
        .arg("clipboard")
        .arg("-t")
        .arg("image/png")
        .arg("-i")
        .stdin(std::process::Stdio::piped())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(png_bytes);
        }
        let _ = child.wait();
        return Ok(());
    }

    let path = std::env::temp_dir().join("bohat-draw-clipboard.png");
    let _ = std::fs::write(&path, png_bytes);
    Err(format!("No clipboard utility (wl-copy/xclip) found. Saved PNG to {}", path.display()))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn copy_animated_gif_or_save(gif_bytes: &[u8]) -> Result<String, String> {
    let path = std::env::temp_dir().join("bohat-draw-animation.gif");
    std::fs::write(&path, gif_bytes).map_err(|e| format!("Write GIF failed: {e}"))?;
    Ok(format!("Saved animated GIF to {}", path.display()))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_bytes_dialog(default_name: &str, bytes: &[u8]) -> Result<String, String> {
    let home = std::env::var("HOME").map(std::path::PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    let downloads = home.join("Downloads");
    let target_dir = if downloads.is_dir() { downloads } else { std::env::temp_dir() };
    let path = target_dir.join(default_name);
    std::fs::write(&path, bytes).map_err(|e| format!("Save failed: {e}"))?;
    Ok(format!("Saved {}", path.display()))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn pick_image_file_sync() -> Option<(String, Vec<u8>)> {
    if let Ok(output) = std::process::Command::new("zenity")
        .arg("--file-selection")
        .arg("--title=Select Image")
        .output()
    {
        if output.status.success() {
            let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path_str.is_empty() {
                let path = std::path::Path::new(&path_str);
                let bytes = std::fs::read(path).ok()?;
                let name = path.file_name()?.to_string_lossy().to_string();
                return Some((name, bytes));
            }
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub fn trigger_wasm_image_picker(
    _target_node: Option<u64>,
    _slot: std::rc::Rc<std::cell::RefCell<Option<(Option<u64>, String, Vec<u8>)>>>,
    _ctx: egui::Context,
) {
}

#[cfg(not(target_arch = "wasm32"))]
pub fn open_text_dialog() -> Option<(String, String)> {
    if let Ok(output) = std::process::Command::new("zenity")
        .arg("--file-selection")
        .arg("--title=Open Diagram")
        .output()
    {
        if output.status.success() {
            let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path_str.is_empty() {
                let path = std::path::Path::new(&path_str);
                let content = std::fs::read_to_string(path).ok()?;
                let name = path.file_name()?.to_string_lossy().to_string();
                return Some((name, content));
            }
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub fn trigger_wasm_text_picker(
    _slot: std::rc::Rc<std::cell::RefCell<Option<(String, String)>>>,
    _ctx: egui::Context,
) {
}

#[cfg(not(target_arch = "wasm32"))]
pub fn default_ws_url(room: &str) -> String {
    format!("ws://127.0.0.1:6130/ws?room={room}")
}

#[cfg(not(target_arch = "wasm32"))]
pub fn share_room_url(room: &str) -> String {
    format!("http://127.0.0.1:6130/?room={room}")
}

#[cfg(not(target_arch = "wasm32"))]
pub fn generate_unique_room_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e37_79b9_7f4a_7c15);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id() as u64;
    let mut x = nanos ^ (pid << 21) ^ seq.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    format!("r-{:08x}{:02x}", (x & 0xffff_ffff) as u32, ((x >> 32) & 0xff) as u8)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn initial_room_from_url() -> Option<String> {
    std::env::var("BOHAT_ROOM").ok().filter(|s| !s.is_empty())
}

#[cfg(not(target_arch = "wasm32"))]
fn native_autosave_path() -> std::path::PathBuf {
    let base = std::env::var("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join(".local/share/bohat-draw/autosave.json")
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_local_autosave(json: &str) {
    let path = native_autosave_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, json);
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_local_autosave() -> Option<String> {
    let content = std::fs::read_to_string(native_autosave_path()).ok()?;
    if content.trim().is_empty() {
        None
    } else {
        Some(content)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn clear_local_autosave() {
    let _ = std::fs::remove_file(native_autosave_path());
}

#[cfg(not(target_arch = "wasm32"))]
pub fn set_browser_dirty_flag(_dirty: bool) {}

#[cfg(not(target_arch = "wasm32"))]
pub fn hide_browser_splash() {}

#[cfg(target_arch = "wasm32")]
pub fn copy_png_to_system_clipboard(png_bytes: &[u8]) -> Result<(), String> {
    crate::wasm_host::js_copy_png(png_bytes);
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub fn copy_png_to_clipboard(png_bytes: &[u8]) -> Result<String, String> {
    crate::wasm_host::js_copy_png(png_bytes);
    Ok("Copied 2x PNG picture to clipboard (ready to paste into PowerPoint / Slides)".to_string())
}

#[cfg(target_arch = "wasm32")]
pub fn copy_animated_gif_or_save(gif_bytes: &[u8]) -> Result<String, String> {
    crate::wasm_host::js_download("bohat-draw-animated.gif", "image/gif", gif_bytes);
    Ok("Exported Animated GIF".to_string())
}

#[cfg(target_arch = "wasm32")]
pub fn save_bytes_dialog(default_name: &str, bytes: &[u8]) -> Result<String, String> {
    let mime = if default_name.ends_with(".svg") {
        "image/svg+xml"
    } else if default_name.ends_with(".png") {
        "image/png"
    } else if default_name.ends_with(".gif") {
        "image/gif"
    } else if default_name.ends_with(".drawio") || default_name.ends_with(".xml") {
        "application/xml"
    } else {
        "application/json"
    };
    crate::wasm_host::js_download(default_name, mime, bytes);
    Ok(format!("Downloaded {default_name}"))
}

#[cfg(target_arch = "wasm32")]
pub fn pick_image_file_sync() -> Option<(String, Vec<u8>)> {
    None
}

#[cfg(target_arch = "wasm32")]
pub fn trigger_wasm_image_picker(
    target_node: Option<u64>,
    _slot: std::rc::Rc<std::cell::RefCell<Option<(Option<u64>, String, Vec<u8>)>>>,
    _ctx: egui::Context,
) {
    crate::wasm_host::js_pick_image_file(target_node);
}

#[cfg(target_arch = "wasm32")]
pub fn open_text_dialog() -> Option<(String, String)> {
    None
}

#[cfg(target_arch = "wasm32")]
pub fn trigger_wasm_text_picker(
    _slot: std::rc::Rc<std::cell::RefCell<Option<(String, String)>>>,
    _ctx: egui::Context,
) {
    crate::wasm_host::js_pick_text_file();
}

#[cfg(target_arch = "wasm32")]
pub fn default_ws_url(room: &str) -> String {
    let (proto, host, _) = crate::wasm_host::js_location_parts();
    let ws_proto = if proto == "https:" { "wss" } else { "ws" };
    format!("{ws_proto}://{host}/ws?room={room}")
}

#[cfg(target_arch = "wasm32")]
pub fn share_room_url(room: &str) -> String {
    let (proto, host, _) = crate::wasm_host::js_location_parts();
    format!("{proto}//{host}/?room={room}")
}

#[cfg(target_arch = "wasm32")]
pub fn generate_unique_room_id() -> String {
    crate::wasm_host::js_random_room_id()
}

#[cfg(target_arch = "wasm32")]
pub fn initial_room_from_url() -> Option<String> {
    let (_, _, search) = crate::wasm_host::js_location_parts();
    for pair in search.trim_start_matches('?').split('&') {
        if let Some(val) = pair.strip_prefix("room=") {
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
pub fn save_local_autosave(json: &str) {
    crate::wasm_host::js_storage_set("bohat_draw_autosave_v1", json);
}

#[cfg(target_arch = "wasm32")]
pub fn load_local_autosave() -> Option<String> {
    crate::wasm_host::js_storage_get("bohat_draw_autosave_v1")
}

#[cfg(target_arch = "wasm32")]
pub fn clear_local_autosave() {
    crate::wasm_host::js_storage_remove("bohat_draw_autosave_v1");
}

#[cfg(target_arch = "wasm32")]
pub fn set_browser_dirty_flag(dirty: bool) {
    crate::wasm_host::js_set_dirty(dirty);
}

#[cfg(target_arch = "wasm32")]
pub fn hide_browser_splash() {
    crate::wasm_host::js_hide_splash();
}
