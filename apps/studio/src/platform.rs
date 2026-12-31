pub fn sanitize_room_id(room: &str) -> String {
    let clean: String = room
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(48)
        .collect();
    if clean.is_empty() {
        "lobby".to_string()
    } else {
        clean
    }
}

fn format_room_id_bytes(bytes: &[u8; 16]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(34);
    out.push_str("r-");
    for b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
const MAX_LOCAL_FILE_BYTES: u64 = 16 * 1024 * 1024;

#[cfg(not(target_arch = "wasm32"))]
fn ensure_private_dir(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn write_private_new_file(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(path)?;
    file.write_all(data)?;
    file.sync_all()?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn private_temp_dir() -> Option<std::path::PathBuf> {
    if let Ok(runtime) = std::env::var("XDG_RUNTIME_DIR") {
        let trimmed = runtime.trim();
        if !trimmed.is_empty() {
            return Some(std::path::PathBuf::from(trimmed).join("bohat-draw/tmp"));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let trimmed = home.trim();
        if !trimmed.is_empty() {
            return Some(std::path::PathBuf::from(trimmed).join(".cache/bohat-draw/tmp"));
        }
    }
    if let Ok(appdata) = std::env::var("LOCALAPPDATA").or_else(|_| std::env::var("APPDATA")) {
        let trimmed = appdata.trim();
        if !trimmed.is_empty() {
            return Some(std::path::PathBuf::from(trimmed).join("bohat-draw/tmp"));
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn write_private_temp_file(prefix: &str, ext: &str, data: &[u8]) -> Result<std::path::PathBuf, String> {
    let dir = private_temp_dir()
        .ok_or_else(|| "No private user directory available (HOME/XDG_RUNTIME_DIR unset)".to_string())?;
    ensure_private_dir(&dir).map_err(|e| format!("Private temp dir failed: {e}"))?;
    let suffix = generate_unique_room_id();
    let path = dir.join(format!("{prefix}-{suffix}.{ext}"));
    write_private_new_file(&path, data).map_err(|e| format!("Private temp file write failed: {e}"))?;
    Ok(path)
}

#[cfg(not(target_arch = "wasm32"))]
fn pipe_to_command(program: &str, args: &[&str], data: &[u8]) -> bool {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let Ok(mut child) = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        if stdin.write_all(data).is_err() {
            let _ = child.kill();
            return false;
        }
    }
    child.wait().is_ok_and(|s| s.success())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn copy_png_to_clipboard(png_bytes: &[u8]) -> Result<String, String> {
    copy_png_to_system_clipboard(png_bytes)?;
    Ok("Copied 2x PNG picture to clipboard (ready to paste into PowerPoint / Slides)".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn copy_png_to_system_clipboard(png_bytes: &[u8]) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let path = write_private_temp_file("clipboard", "png", png_bytes)?;
        let escaped = path.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!("set the clipboard to (read (POSIX file \"{escaped}\") as «class PNGf»)");
        let ok = std::process::Command::new("osascript")
            .args(["-e", &script])
            .status()
            .is_ok_and(|s| s.success());
        let _ = std::fs::remove_file(&path);
        if ok {
            return Ok(());
        }
        return Err("Clipboard failed (osascript returned an error)".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        let path = write_private_temp_file("clipboard", "png", png_bytes)?;
        let escaped = path.to_string_lossy().replace('\'', "''");
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; Add-Type -AssemblyName System.Drawing; \
             $img = [System.Drawing.Image]::FromFile('{escaped}'); \
             [System.Windows.Forms.Clipboard]::SetImage($img); $img.Dispose()"
        );
        let ok = std::process::Command::new("powershell")
            .args(["-NoProfile", "-STA", "-Command", &ps])
            .status()
            .is_ok_and(|s| s.success());
        let _ = std::fs::remove_file(&path);
        if ok {
            return Ok(());
        }
        return Err("Clipboard failed (PowerShell SetImage error)".to_string());
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let on_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        if on_wayland && pipe_to_command("wl-copy", &["--type", "image/png"], png_bytes) {
            return Ok(());
        }
        if pipe_to_command("xclip", &["-selection", "clipboard", "-t", "image/png", "-i"], png_bytes) {
            return Ok(());
        }
        if !on_wayland && pipe_to_command("wl-copy", &["--type", "image/png"], png_bytes) {
            return Ok(());
        }
        match write_private_temp_file("clipboard", "png", png_bytes) {
            Ok(fallback) => Err(format!(
                "Install wl-copy or xclip for clipboard copy (saved PNG to {})",
                fallback.display()
            )),
            Err(_) => Err("Install wl-copy or xclip for clipboard copy".to_string()),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn copy_animated_gif_or_save(gif_bytes: &[u8]) -> Result<String, String> {
    let path = write_private_temp_file("animation", "gif", gif_bytes)?;
    let html = format!(
        "<img src=\"data:image/gif;base64,{}\" alt=\"Bohat Draw Animation\"/>",
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, gif_bytes)
    );
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let on_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        if !(on_wayland && pipe_to_command("wl-copy", &["--type", "text/html"], html.as_bytes())) {
            let _ = pipe_to_command(
                "xclip",
                &["-selection", "clipboard", "-t", "text/html", "-i"],
                html.as_bytes(),
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = pipe_to_command("pbcopy", &[], html.as_bytes());
    }
    #[cfg(target_os = "windows")]
    {
        let _ = pipe_to_command("clip", &[], html.as_bytes());
    }
    Ok(format!("Copied animated GIF & saved to {}", path.display()))
}

#[cfg(not(target_arch = "wasm32"))]
static ACTIVE_LOCAL_SAVE_PATH: std::sync::OnceLock<std::sync::Mutex<Option<std::path::PathBuf>>> =
    std::sync::OnceLock::new();

#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
pub fn clear_active_local_file() {
    if let Ok(mut g) = ACTIVE_LOCAL_SAVE_PATH
        .get_or_init(|| std::sync::Mutex::new(None))
        .lock()
    {
        *g = None;
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_local_json_in_place(default_name: &str, bytes: &[u8]) -> Result<String, String> {
    let lock = ACTIVE_LOCAL_SAVE_PATH.get_or_init(|| std::sync::Mutex::new(None));
    let existing = lock.lock().ok().and_then(|g| g.clone());
    if let Some(path) = existing {
        std::fs::write(&path, bytes).map_err(|e| format!("Save failed: {e}"))?;
        let fname = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| path.display().to_string());
        return Ok(format!("Saved {fname}"));
    }
    let Some(path) = rfd::FileDialog::new().set_file_name(default_name).save_file() else {
        return Err("Save cancelled".to_string());
    };
    std::fs::write(&path, bytes).map_err(|e| format!("Save failed: {e}"))?;
    if let Ok(mut g) = lock.lock() {
        *g = Some(path.clone());
    }
    Ok(format!("Saved {}", path.display()))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_bytes_dialog(default_name: &str, bytes: &[u8]) -> Result<String, String> {
    let Some(path) = rfd::FileDialog::new().set_file_name(default_name).save_file() else {
        return Err("Save cancelled".to_string());
    };
    std::fs::write(&path, bytes).map_err(|e| format!("Save failed: {e}"))?;
    Ok(format!("Saved {}", path.display()))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn pick_image_file_sync() -> Option<(String, Vec<u8>)> {
    let path = rfd::FileDialog::new()
        .add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp"])
        .pick_file()?;
    let meta = std::fs::metadata(&path).ok()?;
    if meta.len() > MAX_LOCAL_FILE_BYTES {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Image".to_string());
    Some((name, bytes))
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
    let path = rfd::FileDialog::new()
        .add_filter("Diagram", &["json", "drawio", "xml"])
        .pick_file()?;
    let meta = std::fs::metadata(&path).ok()?;
    if meta.len() > MAX_LOCAL_FILE_BYTES {
        return None;
    }
    let content = std::fs::read_to_string(&path).ok()?;
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "diagram".to_string());
    Some((name, content))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn trigger_wasm_text_picker(
    _slot: std::rc::Rc<std::cell::RefCell<Option<(String, String)>>>,
    _ctx: egui::Context,
) {
}

#[cfg(not(target_arch = "wasm32"))]
pub fn default_ws_url(room: &str) -> String {
    let safe = sanitize_room_id(room);
    format!("ws://127.0.0.1:6129/ws?room={safe}")
}

#[cfg(not(target_arch = "wasm32"))]
pub fn share_room_url(room: &str) -> String {
    let safe = sanitize_room_id(room);
    format!("http://127.0.0.1:6129/?room={safe}")
}

#[cfg(not(target_arch = "wasm32"))]
pub fn embed_room_iframe(room: &str) -> String {
    let url = share_room_url(room);
    format!(
        "<iframe src=\"{url}&embed=1\" width=\"100%\" height=\"560\" style=\"border:1px solid #cbd5e1;border-radius:8px\" loading=\"lazy\"></iframe>"
    )
}

#[cfg(not(target_arch = "wasm32"))]
pub fn url_query_param(_key: &str) -> Option<String> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub fn is_page_https() -> bool {
    false
}

#[cfg(not(target_arch = "wasm32"))]
pub fn generate_unique_room_id() -> String {
    let mut bytes = [0u8; 16];
    let mut filled = false;
    #[cfg(unix)]
    {
        use std::io::Read;
        if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
            if f.read_exact(&mut bytes).is_ok() {
                filled = true;
            }
        }
    }
    if !filled {
        use std::collections::hash_map::RandomState;
        use std::hash::{BuildHasher, Hasher};
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::time::{SystemTime, UNIX_EPOCH};
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e37_79b9_7f4a_7c15);
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut h1 = RandomState::new().build_hasher();
        h1.write_u64(nanos);
        h1.write_u64(seq);
        let mut h2 = RandomState::new().build_hasher();
        h2.write_u64(std::process::id() as u64);
        h2.write_u64(seq.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        bytes[..8].copy_from_slice(&h1.finish().to_le_bytes());
        bytes[8..].copy_from_slice(&h2.finish().to_le_bytes());
    }
    format_room_id_bytes(&bytes)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn initial_room_from_url() -> Option<String> {
    std::env::var("BOHAT_ROOM")
        .ok()
        .filter(|s| !s.is_empty())
        .map(|s| sanitize_room_id(&s))
}

#[cfg(not(target_arch = "wasm32"))]
fn native_autosave_path() -> Option<std::path::PathBuf> {
    let base = std::env::var("HOME")
        .or_else(|_| std::env::var("APPDATA"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from)?;
    Some(base.join(".local/share/bohat-draw/autosave.json"))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_local_clipboard(_json: &str) {}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_local_clipboard() -> Option<String> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_local_autosave(json: &str) {
    let Some(path) = native_autosave_path() else {
        return;
    };
    let Some(parent) = path.parent() else {
        return;
    };
    if ensure_private_dir(parent).is_err() {
        return;
    }
    let tmp_path = parent.join(format!(".autosave-{}.tmp", generate_unique_room_id()));
    if write_private_new_file(&tmp_path, json.as_bytes()).is_ok() {
        if std::fs::rename(&tmp_path, &path).is_err() {
            let _ = std::fs::remove_file(&tmp_path);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_local_autosave() -> Option<String> {
    let path = native_autosave_path()?;
    let meta = std::fs::metadata(&path).ok()?;
    if meta.len() > MAX_LOCAL_FILE_BYTES {
        return None;
    }
    let content = std::fs::read_to_string(path).ok()?;
    if content.trim().is_empty() {
        None
    } else {
        Some(content)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn clear_local_autosave() {
    if let Some(path) = native_autosave_path() {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn native_custom_symbols_path() -> Option<std::path::PathBuf> {
    let base = std::env::var("HOME")
        .ok()
        .or_else(|| std::env::var("APPDATA").ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from)?;
    Some(base.join(".local/share/bohat-draw/custom_symbols.json"))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn now_unix_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_custom_symbols_local(json: &str) -> Result<(), String> {
    let path = native_custom_symbols_path()
        .ok_or_else(|| "Could not determine local storage directory (HOME/APPDATA unset)".to_string())?;
    let parent = path
        .parent()
        .ok_or_else(|| "Invalid custom symbols storage path".to_string())?;
    ensure_private_dir(parent)
        .map_err(|e| format!("Failed to create symbols directory: {e}"))?;
    let tmp_path = parent.join(format!(".custom-symbols-{}.tmp", generate_unique_room_id()));
    write_private_new_file(&tmp_path, json.as_bytes())
        .map_err(|e| format!("Failed to write custom symbols: {e}"))?;
    if let Err(e) = std::fs::rename(&tmp_path, &path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("Failed to commit custom symbols file: {e}"));
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_custom_symbols_local() -> Option<String> {
    let path = native_custom_symbols_path()?;
    let meta = std::fs::metadata(&path).ok()?;
    if meta.len() > MAX_LOCAL_FILE_BYTES {
        return None;
    }
    let content = std::fs::read_to_string(path).ok()?;
    if content.trim().is_empty() {
        None
    } else {
        Some(content)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn set_browser_dirty_flag(_dirty: bool) {}

#[cfg(not(target_arch = "wasm32"))]
pub fn hide_browser_splash() {}

#[cfg(not(target_arch = "wasm32"))]
pub fn is_page_hidden() -> bool {
    false
}

#[cfg(target_arch = "wasm32")]
use base64 as _;

#[cfg(target_arch = "wasm32")]
struct ActiveWasmPicker {
    _input: web_sys::HtmlInputElement,
    _onchange: wasm_bindgen::closure::Closure<dyn FnMut()>,
    reader: Option<(web_sys::FileReader, wasm_bindgen::closure::Closure<dyn FnMut()>)>,
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static ACTIVE_IMAGE_PICKER: std::cell::RefCell<Option<ActiveWasmPicker>> = const { std::cell::RefCell::new(None) };
    static ACTIVE_TEXT_PICKER: std::cell::RefCell<Option<ActiveWasmPicker>> = const { std::cell::RefCell::new(None) };
}

#[cfg(target_arch = "wasm32")]
fn trigger_browser_download(filename: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
    use wasm_bindgen::JsCast;
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    let u8_array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&u8_array.buffer());
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &opts)
        .map_err(|_| "blob failed")?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|_| "object url failed")?;
    let anchor: web_sys::HtmlAnchorElement = document
        .create_element("a")
        .map_err(|_| "create anchor failed")?
        .dyn_into()
        .map_err(|_| "cast anchor failed")?;
    anchor.set_href(&url);
    anchor.set_download(filename);
    anchor.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub fn copy_png_to_system_clipboard(png_bytes: &[u8]) -> Result<(), String> {
    use wasm_bindgen::JsCast;
    let win = web_sys::window().ok_or("no window")?;
    let u8_array = js_sys::Uint8Array::from(png_bytes);
    if let Ok(val) = js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__bohatCopyPng")) {
        if let Ok(func) = val.dyn_into::<js_sys::Function>() {
            let _ = func.call1(&win, &u8_array);
            return Ok(());
        }
    }
    Err("Clipboard helper unavailable".to_string())
}

#[cfg(target_arch = "wasm32")]
pub fn copy_png_to_clipboard(png_bytes: &[u8]) -> Result<String, String> {
    let _ = copy_png_to_system_clipboard(png_bytes);
    Ok("Copied 2x PNG picture to clipboard (ready to paste into PowerPoint / Slides)".to_string())
}

#[cfg(target_arch = "wasm32")]
pub fn copy_animated_gif_or_save(gif_bytes: &[u8]) -> Result<String, String> {
    trigger_browser_download("bohat-draw-animated.gif", "image/gif", gif_bytes)?;
    Ok("Exported Animated GIF".to_string())
}

#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
pub fn clear_active_local_file() {
    use wasm_bindgen::JsCast;
    if let Some(win) = web_sys::window() {
        if let Ok(f) = js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__bohatClearLocalFileHandle")) {
            if let Ok(func) = f.dyn_into::<js_sys::Function>() {
                let _ = func.call0(&win);
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn save_local_json_in_place(default_name: &str, bytes: &[u8]) -> Result<String, String> {
    use wasm_bindgen::JsCast;
    if let Some(win) = web_sys::window() {
        if let Ok(f) = js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__bohatSaveLocalFile")) {
            if let Ok(func) = f.dyn_into::<js_sys::Function>() {
                let u8a = js_sys::Uint8Array::from(bytes);
                if let Ok(res) = func.call3(
                    &win,
                    &wasm_bindgen::JsValue::from_str(default_name),
                    &u8a,
                    &wasm_bindgen::JsValue::FALSE,
                ) {
                    if let Some(fname) = res.as_string() {
                        if !fname.is_empty() {
                            return Ok(format!("Saved {fname}"));
                        }
                    }
                }
            }
        }
    }
    save_bytes_dialog(default_name, bytes)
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
    trigger_browser_download(default_name, mime, bytes)?;
    Ok(format!("Downloaded {default_name}"))
}

#[cfg(target_arch = "wasm32")]
pub fn pick_image_file_sync() -> Option<(String, Vec<u8>)> {
    None
}

#[cfg(target_arch = "wasm32")]
pub fn trigger_wasm_image_picker(
    target_node: Option<u64>,
    slot: std::rc::Rc<std::cell::RefCell<Option<(Option<u64>, String, Vec<u8>)>>>,
    ctx: egui::Context,
) {
    use wasm_bindgen::{closure::Closure, JsCast};
    let Some(window) = web_sys::window() else { return };
    let Some(document) = window.document() else { return };
    let Ok(el) = document.create_element("input") else { return };
    let Ok(input) = el.dyn_into::<web_sys::HtmlInputElement>() else { return };
    input.set_type("file");
    input.set_accept("image/png,image/jpeg,image/gif,image/webp,image/*");
    let input_clone = input.clone();
    let onchange = Closure::<dyn FnMut()>::new(move || {
        let Some(files) = input_clone.files() else { return };
        let Some(file) = files.get(0) else { return };
        let name = file.name();
        let Ok(reader) = web_sys::FileReader::new() else { return };
        let reader_clone = reader.clone();
        let slot_clone = slot.clone();
        let ctx_clone = ctx.clone();
        let onload = Closure::<dyn FnMut()>::new(move || {
            if let Ok(res) = reader_clone.result() {
                let arr = js_sys::Uint8Array::new(&res);
                if (arr.length() as usize) > 16 * 1024 * 1024 {
                    return;
                }
                let mut bytes = vec![0u8; arr.length() as usize];
                arr.copy_to(&mut bytes);
                *slot_clone.borrow_mut() = Some((target_node, name.clone(), bytes));
                ctx_clone.request_repaint();
            }
        });
        reader.set_onload(Some(onload.as_ref().unchecked_ref()));
        let _ = reader.read_as_array_buffer(&file);
        ACTIVE_IMAGE_PICKER.with(|cell| {
            if let Some(active) = cell.borrow_mut().as_mut() {
                active.reader = Some((reader, onload));
            }
        });
    });
    input.set_onchange(Some(onchange.as_ref().unchecked_ref()));
    let click_input = input.clone();
    ACTIVE_IMAGE_PICKER.with(|cell| {
        *cell.borrow_mut() = Some(ActiveWasmPicker {
            _input: input,
            _onchange: onchange,
            reader: None,
        });
    });
    click_input.click();
}

#[cfg(target_arch = "wasm32")]
pub fn open_text_dialog() -> Option<(String, String)> {
    None
}

#[cfg(target_arch = "wasm32")]
pub fn trigger_wasm_text_picker(
    slot: std::rc::Rc<std::cell::RefCell<Option<(String, String)>>>,
    ctx: egui::Context,
) {
    use wasm_bindgen::{closure::Closure, JsCast};
    let Some(window) = web_sys::window() else { return };
    let Some(document) = window.document() else { return };
    let Ok(el) = document.create_element("input") else { return };
    let Ok(input) = el.dyn_into::<web_sys::HtmlInputElement>() else { return };
    input.set_type("file");
    input.set_accept(".json,.bohat.json,.drawio,.xml,application/json,text/xml,application/xml");
    let input_clone = input.clone();
    let onchange = Closure::<dyn FnMut()>::new(move || {
        let Some(files) = input_clone.files() else { return };
        let Some(file) = files.get(0) else { return };
        let name = file.name();
        let Ok(reader) = web_sys::FileReader::new() else { return };
        let reader_clone = reader.clone();
        let slot_clone = slot.clone();
        let ctx_clone = ctx.clone();
        let onload = Closure::<dyn FnMut()>::new(move || {
            if let Ok(res) = reader_clone.result() {
                if let Some(text) = res.as_string() {
                    if text.len() > 16 * 1024 * 1024 {
                        return;
                    }
                    *slot_clone.borrow_mut() = Some((name.clone(), text));
                    ctx_clone.request_repaint();
                }
            }
        });
        reader.set_onload(Some(onload.as_ref().unchecked_ref()));
        let _ = reader.read_as_text(&file);
        ACTIVE_TEXT_PICKER.with(|cell| {
            if let Some(active) = cell.borrow_mut().as_mut() {
                active.reader = Some((reader, onload));
            }
        });
    });
    input.set_onchange(Some(onchange.as_ref().unchecked_ref()));
    let click_input = input.clone();
    ACTIVE_TEXT_PICKER.with(|cell| {
        *cell.borrow_mut() = Some(ActiveWasmPicker {
            _input: input,
            _onchange: onchange,
            reader: None,
        });
    });
    click_input.click();
}

#[cfg(target_arch = "wasm32")]
pub fn default_ws_url(room: &str) -> String {
    let safe = sanitize_room_id(room);
    if let Some(win) = web_sys::window() {
        let loc = win.location();
        let proto = loc.protocol().unwrap_or_else(|_| "http:".into());
        let host = loc.host().unwrap_or_else(|_| "127.0.0.1:6129".into());
        let ws_proto = if proto == "https:" { "wss" } else { "ws" };
        return format!("{ws_proto}://{host}/ws?room={safe}");
    }
    format!("ws://127.0.0.1:6129/ws?room={safe}")
}

#[cfg(target_arch = "wasm32")]
pub fn share_room_url(room: &str) -> String {
    let safe = sanitize_room_id(room);
    if let Some(win) = web_sys::window() {
        let loc = win.location();
        let proto = loc.protocol().unwrap_or_else(|_| "http:".into());
        let host = loc.host().unwrap_or_else(|_| "127.0.0.1:6129".into());
        return format!("{proto}//{host}/?room={safe}");
    }
    format!("http://127.0.0.1:6129/?room={safe}")
}

#[cfg(target_arch = "wasm32")]
pub fn embed_room_iframe(room: &str) -> String {
    let url = share_room_url(room);
    format!(
        "<iframe src=\"{url}&embed=1\" width=\"100%\" height=\"560\" style=\"border:1px solid #cbd5e1;border-radius:8px\" loading=\"lazy\"></iframe>"
    )
}

#[cfg(target_arch = "wasm32")]
pub fn url_query_param(key: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    let trimmed = search.trim_start_matches('?');
    let prefix = format!("{key}=");
    for pair in trimmed.split('&') {
        if let Some(val) = pair.strip_prefix(&prefix) {
            let clean = val.trim();
            if !clean.is_empty() && clean.len() <= 80 {
                return Some(clean.to_string());
            }
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
pub fn is_page_https() -> bool {
    web_sys::window()
        .and_then(|w| w.location().protocol().ok())
        .as_deref()
        == Some("https:")
}

#[cfg(target_arch = "wasm32")]
pub fn generate_unique_room_id() -> String {
    use wasm_bindgen::JsCast;
    let mut bytes = [0u8; 16];
    let mut filled = false;
    if let Some(win) = web_sys::window() {
        if let Ok(crypto) = js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("crypto")) {
            if let Ok(get_rv) =
                js_sys::Reflect::get(&crypto, &wasm_bindgen::JsValue::from_str("getRandomValues"))
            {
                if let Ok(func) = get_rv.dyn_into::<js_sys::Function>() {
                    let arr = js_sys::Uint8Array::new_with_length(16);
                    if func.call1(&crypto, &arr).is_ok() {
                        arr.copy_to(&mut bytes);
                        filled = true;
                    }
                }
            }
        }
    }
    if !filled {
        for b in &mut bytes {
            *b = (js_sys::Math::random() * 256.0) as u8;
        }
    }
    format_room_id_bytes(&bytes)
}

#[cfg(target_arch = "wasm32")]
pub fn initial_room_from_url() -> Option<String> {
    let win = web_sys::window()?;
    let search = win.location().search().ok()?;
    for pair in search.trim_start_matches('?').split('&') {
        if let Some(val) = pair.strip_prefix("room=") {
            if !val.is_empty() {
                return Some(sanitize_room_id(val));
            }
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
pub fn save_local_clipboard(json: &str) {
    if let Some(win) = web_sys::window() {
        if let Ok(Some(storage)) = win.local_storage() {
            let _ = storage.set_item("bohat_draw_clipboard_v1", json);
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn load_local_clipboard() -> Option<String> {
    let win = web_sys::window()?;
    let storage = win.local_storage().ok()??;
    let val = storage.get_item("bohat_draw_clipboard_v1").ok()??;
    if val.trim().is_empty() {
        None
    } else {
        Some(val)
    }
}

#[cfg(target_arch = "wasm32")]
pub fn save_local_autosave(json: &str) {
    if let Some(win) = web_sys::window() {
        if let Ok(Some(storage)) = win.local_storage() {
            let _ = storage.set_item("bohat_draw_autosave_v1", json);
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn load_local_autosave() -> Option<String> {
    let win = web_sys::window()?;
    let storage = win.local_storage().ok()??;
    let val = storage.get_item("bohat_draw_autosave_v1").ok()??;
    if val.trim().is_empty() {
        None
    } else {
        Some(val)
    }
}

#[cfg(target_arch = "wasm32")]
pub fn clear_local_autosave() {
    if let Some(win) = web_sys::window() {
        if let Ok(Some(storage)) = win.local_storage() {
            let _ = storage.remove_item("bohat_draw_autosave_v1");
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn now_unix_ms() -> u64 {
    let ms = js_sys::Date::now();
    if ms.is_finite() && ms >= 0.0 {
        ms as u64
    } else {
        0
    }
}

#[cfg(target_arch = "wasm32")]
pub fn save_custom_symbols_local(json: &str) -> Result<(), String> {
    let win = web_sys::window().ok_or_else(|| "Browser window unavailable".to_string())?;
    let storage = win
        .local_storage()
        .map_err(|e| format!("localStorage unavailable: {e:?}"))?
        .ok_or_else(|| "localStorage is disabled in this browser".to_string())?;
    storage
        .set_item("bohat_draw_custom_symbols_v1", json)
        .map_err(|e| {
            let msg = e
                .as_string()
                .or_else(|| {
                    js_sys::Reflect::get(&e, &wasm_bindgen::JsValue::from_str("name"))
                        .ok()
                        .and_then(|v| v.as_string())
                })
                .unwrap_or_else(|| format!("{e:?}"));
            if msg.contains("QuotaExceeded") || msg.contains("QUOTA_EXCEEDED") {
                "Browser storage quota exceeded — delete unused symbols or sign in to Google Drive"
                    .to_string()
            } else {
                format!("Browser localStorage write failed: {msg}")
            }
        })
}

#[cfg(target_arch = "wasm32")]
pub fn load_custom_symbols_local() -> Option<String> {
    let win = web_sys::window()?;
    let storage = win.local_storage().ok()??;
    let val = storage.get_item("bohat_draw_custom_symbols_v1").ok()??;
    if val.trim().is_empty() {
        None
    } else {
        Some(val)
    }
}

#[cfg(target_arch = "wasm32")]
pub fn set_browser_dirty_flag(dirty: bool) {
    if let Some(win) = web_sys::window() {
        let _ = js_sys::Reflect::set(
            &win,
            &wasm_bindgen::JsValue::from_str("__bohatDirty"),
            &wasm_bindgen::JsValue::from_bool(dirty),
        );
    }
}

#[cfg(target_arch = "wasm32")]
pub fn hide_browser_splash() {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("bohat_splash"))
    {
        el.remove();
    }
}

#[cfg(target_arch = "wasm32")]
pub fn is_page_hidden() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .map(|d| d.hidden())
        .unwrap_or(false)
}

/// Returns `(pressure_0_to_1, has_real_hardware_pressure)` from browser PointerEvents
/// (Apple Pencil, S Pen, Wacom, Surface Pen).
#[cfg(target_arch = "wasm32")]
pub fn current_pointer_pressure() -> (f32, bool) {
    let Some(win) = web_sys::window() else {
        return (0.5, false);
    };
    let p = js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__bohatPointerPressure"))
        .ok()
        .and_then(|v| v.as_f64())
        .map(|v| (v as f32).clamp(0.05, 1.0))
        .unwrap_or(0.5);
    let real = js_sys::Reflect::get(
        &win,
        &wasm_bindgen::JsValue::from_str("__bohatPointerHasRealPressure"),
    )
    .ok()
    .and_then(|v| v.as_bool())
    .unwrap_or(false);
    (p, real)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn current_pointer_pressure() -> (f32, bool) {
    (0.5, false)
}

#[cfg(target_arch = "wasm32")]
pub fn is_browser_fullscreen() -> bool {
    use wasm_bindgen::JsCast;
    let Some(win) = web_sys::window() else {
        return false;
    };
    js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__bohatIsFullscreen"))
        .ok()
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
        .and_then(|f| f.call0(&win).ok())
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

#[cfg(target_arch = "wasm32")]
pub fn toggle_browser_fullscreen() {
    use wasm_bindgen::JsCast;
    if let Some(win) = web_sys::window() {
        if let Ok(f) = js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__bohatToggleFullscreen")) {
            if let Ok(func) = f.dyn_into::<js_sys::Function>() {
                let _ = func.call0(&win);
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn is_browser_fullscreen() -> bool {
    false
}

#[cfg(not(target_arch = "wasm32"))]
pub fn toggle_browser_fullscreen() {}

#[cfg(target_arch = "wasm32")]
pub fn start_utf8_font_fetch() {
    use wasm_bindgen::JsCast;
    if let Some(win) = web_sys::window() {
        if let Ok(f) = js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__bohatFetchUtf8Fonts")) {
            if let Ok(func) = f.dyn_into::<js_sys::Function>() {
                let _ = func.call0(&win);
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn take_loaded_utf8_fonts() -> Vec<(String, Vec<u8>)> {
    use wasm_bindgen::JsCast;
    let mut out = Vec::new();
    let Some(win) = web_sys::window() else {
        return out;
    };
    let Ok(arr_val) = js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__bohatLoadedFonts")) else {
        return out;
    };
    let Ok(arr) = arr_val.dyn_into::<js_sys::Array>() else {
        return out;
    };
    if arr.length() == 0 {
        return out;
    }
    while arr.length() > 0 {
        let item = arr.shift();
        let name = js_sys::Reflect::get(&item, &wasm_bindgen::JsValue::from_str("name"))
            .ok()
            .and_then(|v| v.as_string());
        let bytes_val = js_sys::Reflect::get(&item, &wasm_bindgen::JsValue::from_str("bytes")).ok();
        if let (Some(name), Some(bv)) = (name, bytes_val) {
            if let Ok(u8a) = bv.dyn_into::<js_sys::Uint8Array>() {
                let mut vec = vec![0u8; u8a.length() as usize];
                u8a.copy_to(&mut vec);
                out.push((name, vec));
            }
        }
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
pub fn start_utf8_font_fetch() {}

#[cfg(not(target_arch = "wasm32"))]
pub fn take_loaded_utf8_fonts() -> Vec<(String, Vec<u8>)> {
    Vec::new()
}

/// Drains pending browser `copy`, `cut`, and `paste` events captured by `index.html`.
/// Needed on Web/WASM because `eframe` ignores `paste` events when the OS clipboard holds an
/// `image/png` (no `text/plain` payload).
#[cfg(target_arch = "wasm32")]
pub fn take_browser_clipboard_action() -> (bool, bool, Option<String>) {
    let Some(win) = web_sys::window() else {
        return (false, false, None);
    };
    let copy_key = wasm_bindgen::JsValue::from_str("__bohatPendingCopy");
    let cut_key = wasm_bindgen::JsValue::from_str("__bohatPendingCut");
    let paste_key = wasm_bindgen::JsValue::from_str("__bohatPendingPaste");

    let do_copy = js_sys::Reflect::get(&win, &copy_key)
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if do_copy {
        let _ = js_sys::Reflect::set(&win, &copy_key, &wasm_bindgen::JsValue::FALSE);
    }

    let do_cut = js_sys::Reflect::get(&win, &cut_key)
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if do_cut {
        let _ = js_sys::Reflect::set(&win, &cut_key, &wasm_bindgen::JsValue::FALSE);
    }

    let paste_val = js_sys::Reflect::get(&win, &paste_key).ok();
    let pasted = match paste_val {
        Some(v) if !v.is_null() && !v.is_undefined() => {
            let _ = js_sys::Reflect::set(&win, &paste_key, &wasm_bindgen::JsValue::NULL);
            Some(v.as_string().unwrap_or_default())
        }
        _ => None,
    };
    (do_copy, do_cut, pasted)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn take_browser_clipboard_action() -> (bool, bool, Option<String>) {
    (false, false, None)
}

/// Drains an externally pasted image (`image/*` from OS clipboard) captured by `index.html`.
#[cfg(target_arch = "wasm32")]
pub fn take_browser_pasted_image() -> Option<(String, Vec<u8>)> {
    use wasm_bindgen::JsCast;
    let win = web_sys::window()?;
    let key = wasm_bindgen::JsValue::from_str("__bohatPendingPasteImage");
    let val = js_sys::Reflect::get(&win, &key).ok()?;
    if val.is_null() || val.is_undefined() {
        return None;
    }
    let _ = js_sys::Reflect::set(&win, &key, &wasm_bindgen::JsValue::NULL);
    let name = js_sys::Reflect::get(&val, &wasm_bindgen::JsValue::from_str("name"))
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_else(|| "Pasted Image".to_string());
    let bytes_val = js_sys::Reflect::get(&val, &wasm_bindgen::JsValue::from_str("bytes")).ok()?;
    let u8a = bytes_val.dyn_into::<js_sys::Uint8Array>().ok()?;
    let mut vec = vec![0u8; u8a.length() as usize];
    u8a.copy_to(&mut vec);
    if vec.is_empty() {
        None
    } else {
        Some((name, vec))
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn take_browser_pasted_image() -> Option<(String, Vec<u8>)> {
    None
}

#[cfg(target_arch = "wasm32")]
pub fn can_install_pwa() -> bool {
    use wasm_bindgen::JsCast;
    let Some(win) = web_sys::window() else {
        return false;
    };
    js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__bohatCanInstallApp"))
        .ok()
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
        .and_then(|f| f.call0(&win).ok())
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

#[cfg(target_arch = "wasm32")]
pub fn trigger_pwa_install() {
    use wasm_bindgen::JsCast;
    if let Some(win) = web_sys::window() {
        if let Ok(f) = js_sys::Reflect::get(&win, &wasm_bindgen::JsValue::from_str("__bohatTriggerInstallApp")) {
            if let Ok(func) = f.dyn_into::<js_sys::Function>() {
                let _ = func.call0(&win);
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn can_install_pwa() -> bool {
    false
}

#[cfg(not(target_arch = "wasm32"))]
pub fn trigger_pwa_install() {}

#[cfg(target_arch = "wasm32")]
pub fn open_url_in_new_tab(url: &str) {
    if let Some(win) = web_sys::window() {
        let _ = win.open_with_url_and_target(url, "_blank");
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn open_url_in_new_tab(_url: &str) {}

#[cfg(target_arch = "wasm32")]
pub fn publish_doc_to_personal_blog(
    title: String,
    subtitle: String,
    body_markdown: String,
    drive_file_id: Option<String>,
    ctx: egui::Context,
) {
    use wasm_bindgen::JsCast;
    wasm_bindgen_futures::spawn_local(async move {
        let Some(win) = web_sys::window() else { return };
        let payload = serde_json::json!({
            "title": title,
            "subtitle": subtitle,
            "tags": ["Architecture", "Doc"],
            "body_markdown": body_markdown,
            "status": "published",
            "drive_file_id": drive_file_id,
        });
        let Ok(body_str) = serde_json::to_string(&payload) else { return };
        let opts = web_sys::RequestInit::new();
        opts.set_method("POST");
        opts.set_credentials(web_sys::RequestCredentials::Include);
        opts.set_body(&wasm_bindgen::JsValue::from_str(&body_str));
        let Ok(headers) = web_sys::Headers::new() else { return };
        let _ = headers.set("Content-Type", "application/json");
        opts.set_headers(&headers);
        let Ok(req) = web_sys::Request::new_with_str_and_init("/api/km/posts", &opts) else {
            return;
        };
        let Ok(resp_val) = wasm_bindgen_futures::JsFuture::from(win.fetch_with_request(&req)).await else {
            return;
        };
        let Ok(resp) = resp_val.dyn_into::<web_sys::Response>() else { return };
        if resp.status() == 401 {
            let _ = win.open_with_url_and_target("/api/auth/google/login?next=/km", "_blank");
            return;
        }
        if !resp.ok() {
            return;
        }
        let Ok(text_promise) = resp.text() else { return };
        let Ok(text_val) = wasm_bindgen_futures::JsFuture::from(text_promise).await else { return };
        let Some(text) = text_val.as_string() else { return };
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(slug) = json.get("slug").and_then(|v| v.as_str()) {
                let origin = win.location().origin().unwrap_or_default();
                let full_url = format!("{origin}/km/{slug}");
                ctx.copy_text(full_url.clone());
                let _ = win.open_with_url_and_target(&full_url, "_blank");
            }
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub fn publish_doc_to_personal_blog(
    _title: String,
    _subtitle: String,
    _body_markdown: String,
    _drive_file_id: Option<String>,
    _ctx: egui::Context,
) {
}
