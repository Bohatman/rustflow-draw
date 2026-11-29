//! Raw `wasm32-unknown-unknown` `extern "C"` host bridge (0 external crates — replaces wasm-bindgen, js-sys, web-sys, ewebsock).

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
extern "C" {
    pub fn bohat_js_now_ms() -> f64;
    pub fn bohat_js_random_u32() -> u32;
    pub fn bohat_js_get_location_info(buf_ptr: *mut u8, buf_cap: usize) -> usize;
    pub fn bohat_js_navigate(url_ptr: *const u8, url_len: usize);
    pub fn bohat_js_download(
        name_ptr: *const u8,
        name_len: usize,
        mime_ptr: *const u8,
        mime_len: usize,
        data_ptr: *const u8,
        data_len: usize,
    );
    pub fn bohat_js_copy_text(ptr: *const u8, len: usize);
    pub fn bohat_js_copy_png(png_ptr: *const u8, png_len: usize);
    pub fn bohat_js_pick_file(kind: u32, target_lo: u32, target_hi: u32);
    pub fn bohat_js_storage_set(k_ptr: *const u8, k_len: usize, v_ptr: *const u8, v_len: usize);
    pub fn bohat_js_storage_get(
        k_ptr: *const u8,
        k_len: usize,
        out_ptr: *mut u8,
        out_cap: usize,
    ) -> i32;
    pub fn bohat_js_storage_remove(k_ptr: *const u8, k_len: usize);
    pub fn bohat_js_set_dirty(dirty: u32);
    pub fn bohat_js_hide_splash();
    pub fn bohat_js_http_fetch(
        req_id: u32,
        method_ptr: *const u8,
        method_len: usize,
        url_ptr: *const u8,
        url_len: usize,
        body_ptr: *const u8,
        body_len: usize,
    );
    pub fn bohat_js_ws_connect(ws_id: u32, url_ptr: *const u8, url_len: usize);
    pub fn bohat_js_ws_send(ws_id: u32, ptr: *const u8, len: usize);
    pub fn bohat_js_ws_close(ws_id: u32);
    pub fn bohat_js_upload_texture(
        tex_id: u32,
        width: u32,
        height: u32,
        rgba_ptr: *const u8,
        rgba_len: usize,
    );
}

#[derive(Debug, Clone)]
pub enum HostWsEvent {
    Opened,
    Text(String),
    Closed,
}

type HttpCallback = Box<dyn FnOnce(Result<String, String>)>;

struct HostCallbacks {
    next_http_id: u32,
    http_pending: HashMap<u32, HttpCallback>,
    next_ws_id: u32,
    ws_queues: HashMap<u32, Vec<HostWsEvent>>,
    picked_text_file: Option<(String, String)>,
    picked_image_file: Option<(Option<u64>, String, Vec<u8>)>,
}

impl Default for HostCallbacks {
    fn default() -> Self {
        Self {
            next_http_id: 1,
            http_pending: HashMap::new(),
            next_ws_id: 1,
            ws_queues: HashMap::new(),
            picked_text_file: None,
            picked_image_file: None,
        }
    }
}

thread_local! {
    static CALLBACKS: RefCell<HostCallbacks> = RefCell::new(HostCallbacks::default());
}

#[cfg(target_arch = "wasm32")]
pub fn js_location_parts() -> (String, String, String) {
    let mut buf = vec![0u8; 2048];
    let n = unsafe { bohat_js_get_location_info(buf.as_mut_ptr(), buf.len()) };
    let s = String::from_utf8_lossy(&buf[..n.min(buf.len())]).into_owned();
    let mut parts = s.splitn(3, '|');
    let proto = parts.next().unwrap_or("http:").to_string();
    let host = parts.next().unwrap_or("127.0.0.1:6130").to_string();
    let search = parts.next().unwrap_or("").to_string();
    (proto, host, search)
}

#[cfg(target_arch = "wasm32")]
pub fn js_navigate(url: &str) {
    unsafe { bohat_js_navigate(url.as_ptr(), url.len()) };
}

#[cfg(target_arch = "wasm32")]
pub fn js_download(filename: &str, mime: &str, bytes: &[u8]) {
    unsafe {
        bohat_js_download(
            filename.as_ptr(),
            filename.len(),
            mime.as_ptr(),
            mime.len(),
            bytes.as_ptr(),
            bytes.len(),
        );
    }
}

#[cfg(target_arch = "wasm32")]
pub fn js_copy_text(s: &str) {
    unsafe { bohat_js_copy_text(s.as_ptr(), s.len()) };
}

#[cfg(target_arch = "wasm32")]
pub fn js_copy_png(png_bytes: &[u8]) {
    unsafe { bohat_js_copy_png(png_bytes.as_ptr(), png_bytes.len()) };
}

#[cfg(target_arch = "wasm32")]
pub fn js_pick_text_file() {
    unsafe { bohat_js_pick_file(0, 0, 0) };
}

#[cfg(target_arch = "wasm32")]
pub fn js_pick_image_file(target_node: Option<u64>) {
    let (lo, hi) = match target_node {
        Some(id) => ((id & 0xffff_ffff) as u32, ((id >> 32) & 0xffff_ffff) as u32 | 0x8000_0000),
        None => (0, 0),
    };
    unsafe { bohat_js_pick_file(1, lo, hi) };
}

pub fn take_picked_text_file() -> Option<(String, String)> {
    CALLBACKS.with(|c| c.borrow_mut().picked_text_file.take())
}

pub fn take_picked_image_file() -> Option<(Option<u64>, String, Vec<u8>)> {
    CALLBACKS.with(|c| c.borrow_mut().picked_image_file.take())
}

#[cfg(target_arch = "wasm32")]
pub fn js_storage_set(key: &str, val: &str) {
    unsafe { bohat_js_storage_set(key.as_ptr(), key.len(), val.as_ptr(), val.len()) };
}

#[cfg(target_arch = "wasm32")]
pub fn js_storage_get(key: &str) -> Option<String> {
    let mut cap = 64 * 1024usize;
    for _ in 0..3 {
        let mut buf = vec![0u8; cap];
        let res =
            unsafe { bohat_js_storage_get(key.as_ptr(), key.len(), buf.as_mut_ptr(), buf.len()) };
        if res < 0 {
            return None;
        }
        let len = res as usize;
        if len <= cap {
            buf.truncate(len);
            return String::from_utf8(buf).ok();
        }
        cap = len + 1024;
    }
    None
}

#[cfg(target_arch = "wasm32")]
pub fn js_storage_remove(key: &str) {
    unsafe { bohat_js_storage_remove(key.as_ptr(), key.len()) };
}

#[cfg(target_arch = "wasm32")]
pub fn js_set_dirty(dirty: bool) {
    unsafe { bohat_js_set_dirty(u32::from(dirty)) };
}

#[cfg(target_arch = "wasm32")]
pub fn js_hide_splash() {
    unsafe { bohat_js_hide_splash() };
}

#[cfg(target_arch = "wasm32")]
pub fn js_random_room_id() -> String {
    let a = unsafe { bohat_js_random_u32() };
    let b = (unsafe { bohat_js_now_ms() } as u32) ^ unsafe { bohat_js_random_u32() };
    format!("r-{a:08x}{:04x}", b & 0xffff)
}

#[cfg(target_arch = "wasm32")]
pub fn js_http_fetch(
    method: &str,
    url: &str,
    body: Option<&str>,
    on_done: impl FnOnce(Result<String, String>) + 'static,
) {
    let req_id = CALLBACKS.with(|c| {
        let mut cb = c.borrow_mut();
        let id = cb.next_http_id;
        cb.next_http_id = cb.next_http_id.wrapping_add(1).max(1);
        cb.http_pending.insert(id, Box::new(on_done));
        id
    });
    let (b_ptr, b_len) = match body {
        Some(b) => (b.as_ptr(), b.len()),
        None => (std::ptr::null(), 0),
    };
    unsafe {
        bohat_js_http_fetch(
            req_id,
            method.as_ptr(),
            method.len(),
            url.as_ptr(),
            url.len(),
            b_ptr,
            b_len,
        );
    }
}

#[cfg(target_arch = "wasm32")]
pub fn js_ws_connect(url: &str) -> u32 {
    let ws_id = CALLBACKS.with(|c| {
        let mut cb = c.borrow_mut();
        let id = cb.next_ws_id;
        cb.next_ws_id = cb.next_ws_id.wrapping_add(1).max(1);
        cb.ws_queues.insert(id, Vec::new());
        id
    });
    unsafe { bohat_js_ws_connect(ws_id, url.as_ptr(), url.len()) };
    ws_id
}

#[cfg(target_arch = "wasm32")]
pub fn js_ws_send(ws_id: u32, text: &str) {
    unsafe { bohat_js_ws_send(ws_id, text.as_ptr(), text.len()) };
}

#[cfg(target_arch = "wasm32")]
pub fn js_ws_close(ws_id: u32) {
    CALLBACKS.with(|c| {
        c.borrow_mut().ws_queues.remove(&ws_id);
    });
    unsafe { bohat_js_ws_close(ws_id) };
}

pub fn drain_ws_events(ws_id: u32) -> Vec<HostWsEvent> {
    CALLBACKS.with(|c| {
        let mut cb = c.borrow_mut();
        cb.ws_queues
            .get_mut(&ws_id)
            .map(std::mem::take)
            .unwrap_or_default()
    })
}

pub fn deliver_http_done(req_id: u32, status: u32, text: String, err_fmt: fn(u16, &str) -> String) {
    let cb = CALLBACKS.with(|c| c.borrow_mut().http_pending.remove(&req_id));
    if let Some(f) = cb {
        if (200..300).contains(&status) {
            f(Ok(text));
        } else {
            f(Err(err_fmt(status as u16, &text)));
        }
    }
}

pub fn deliver_ws_event(ws_id: u32, ev: HostWsEvent) {
    CALLBACKS.with(|c| {
        if let Some(q) = c.borrow_mut().ws_queues.get_mut(&ws_id) {
            q.push(ev);
        }
    });
}

pub fn deliver_picked_file(kind: u32, target_node: Option<u64>, name: String, bytes: Vec<u8>) {
    CALLBACKS.with(|c| {
        let mut cb = c.borrow_mut();
        if kind == 0 {
            if let Ok(txt) = String::from_utf8(bytes) {
                cb.picked_text_file = Some((name, txt));
            }
        } else {
            cb.picked_image_file = Some((target_node, name, bytes));
        }
    });
}
