use crate::{
    auth::{
        extract_session_token, read_error_body_bounded, read_response_bounded, ReadBoundedError,
        StoredSession,
    },
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use rustflow_collab_protocol::{
    DriveCreateFolderReq, DriveFolderBrowseResponse, DriveItem, DriveListResponse,
    DriveLoadDiagramResp, DriveSaveDiagramReq, DriveSaveDiagramResp, DriveSetRootReq,
    DriveUpdateItemReq,
};
use serde::Deserialize;
use std::sync::Arc;

const FOLDER_MIME: &str = "application/vnd.google-apps.folder";
const DIAGRAM_MIME: &str = "application/json";
const ROOT_FOLDER_NAME: &str = "Bohat Draw.io";
const MAX_DIAGRAM_JSON_BYTES: usize = 8 * 1024 * 1024;
const MAX_DRIVE_META_BYTES: usize = 2 * 1024 * 1024;

pub(crate) fn is_valid_drive_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub(crate) fn sanitize_drive_name(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(180)
        .collect();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

fn invalid_id_response() -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(serde_json::json!({ "error": "Invalid Google Drive item ID" })),
    )
        .into_response()
}

fn record_drive_error(state: &AppState, level: &'static str, msg: impl Into<String>) {
    state
        .drive_errors_total
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    state.log_event(level, msg);
}

fn drive_err_response(
    state: &AppState,
    status: reqwest::StatusCode,
    context: &str,
    body: &str,
) -> Response {
    eprintln!("[drive] {context} ({status}): {body}");
    record_drive_error(
        state,
        if status.is_server_error() { "error" } else { "warn" },
        format!("Drive error: {context} (HTTP {})", status.as_u16()),
    );
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": "Google Drive permission required — please Sign Out and Sign in with Google again."
            })),
        )
            .into_response();
    }
    (
        StatusCode::BAD_GATEWAY,
        Json(serde_json::json!({ "error": format!("{context} (upstream status {})", status.as_u16()) })),
    )
        .into_response()
}

fn drive_net_err_response(
    state: &AppState,
    context: &str,
    err: impl std::fmt::Display,
) -> Response {
    eprintln!("[drive] {context}: {err}");
    record_drive_error(state, "error", format!("Drive network error: {context}"));
    (
        StatusCode::BAD_GATEWAY,
        Json(serde_json::json!({ "error": context })),
    )
        .into_response()
}

async fn parse_json_bounded<T: serde::de::DeserializeOwned>(
    resp: reqwest::Response,
    max_bytes: usize,
    context: &str,
) -> Result<T, String> {
    let bytes = read_response_bounded(resp, max_bytes).await.map_err(|e| match e {
        ReadBoundedError::TooLarge => {
            eprintln!("[drive] {context}: response exceeded {max_bytes} bytes");
            format!("{context}: upstream response too large")
        }
        ReadBoundedError::Network(err) => {
            eprintln!("[drive] {context}: read error: {err}");
            context.to_string()
        }
    })?;
    serde_json::from_slice::<T>(&bytes).map_err(|e| {
        eprintln!("[drive] {context}: JSON parse error: {e}");
        context.to_string()
    })
}

async fn require_session(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(String, StoredSession), Response> {
    let Some(tok) = extract_session_token(headers) else {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Not signed in" })),
        )
            .into_response());
    };
    let Some(sess) = state.auth.get_valid_session(&tok).await else {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Session expired, please sign in again" })),
        )
            .into_response());
    };
    Ok((tok, sess))
}

#[derive(Deserialize)]
struct DriveFileObj {
    id: String,
    name: String,
    #[serde(rename = "mimeType", default)]
    mime_type: String,
    #[serde(default)]
    parents: Option<Vec<String>>,
    #[serde(rename = "modifiedTime", default)]
    modified_time: Option<String>,
    #[serde(default)]
    size: Option<String>,
}

#[derive(Deserialize)]
struct DriveFilesList {
    #[serde(default)]
    files: Vec<DriveFileObj>,
}

async fn ensure_root_folder(
    state: &AppState,
    token: &str,
    sess: &StoredSession,
) -> Result<String, String> {
    if let Some(fid) = &sess.root_folder_id {
        return Ok(fid.clone());
    }
    let q = format!(
        "name = '{ROOT_FOLDER_NAME}' and mimeType = '{FOLDER_MIME}' and trashed = false"
    );
    let url = format!(
        "https://www.googleapis.com/drive/v3/files?q={}&fields=files(id,name)&pageSize=5",
        urlencoding::encode(&q)
    );
    let resp = state
        .auth
        .http
        .get(&url)
        .bearer_auth(&sess.access_token)
        .send()
        .await
        .map_err(|e| {
            eprintln!("[drive] root query error: {e}");
            "Failed to query Google Drive root folder".to_string()
        })?;
    if !resp.status().is_success() {
        let st = resp.status();
        let txt = read_error_body_bounded(resp).await;
        eprintln!("[drive] list root failed ({st}): {txt}");
        return Err("Failed to access Google Drive root folder".to_string());
    }
    let list = parse_json_bounded::<DriveFilesList>(
        resp,
        MAX_DRIVE_META_BYTES,
        "Failed to parse Google Drive root folder list",
    )
    .await?;
    if let Some(existing) = list.files.first() {
        state
            .auth
            .set_root_folder(
                token,
                Some(existing.id.clone()),
                Some(ROOT_FOLDER_NAME.to_string()),
            )
            .await;
        return Ok(existing.id.clone());
    }

    let create_resp = state
        .auth
        .http
        .post("https://www.googleapis.com/drive/v3/files?fields=id,name")
        .bearer_auth(&sess.access_token)
        .json(&serde_json::json!({
            "name": ROOT_FOLDER_NAME,
            "mimeType": FOLDER_MIME,
        }))
        .send()
        .await
        .map_err(|e| {
            eprintln!("[drive] create root error: {e}");
            "Failed to create Google Drive root folder".to_string()
        })?;
    if !create_resp.status().is_success() {
        let st = create_resp.status();
        let txt = read_error_body_bounded(create_resp).await;
        eprintln!("[drive] create root failed ({st}): {txt}");
        return Err("Failed to create Google Drive root folder".to_string());
    }
    let created = parse_json_bounded::<DriveFileObj>(
        create_resp,
        MAX_DRIVE_META_BYTES,
        "Failed to parse created Google Drive root folder",
    )
    .await?;
    state
        .auth
        .set_root_folder(
            token,
            Some(created.id.clone()),
            Some(ROOT_FOLDER_NAME.to_string()),
        )
        .await;
    Ok(created.id)
}

#[derive(Deserialize)]
pub struct ListQuery {
    pub folder_id: Option<String>,
}

pub async fn drive_list(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Response {
    let (tok, sess) = match require_session(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let root_id = match ensure_root_folder(&state, &tok, &sess).await {
        Ok(id) => id,
        Err(err) => {
            record_drive_error(&state, "error", format!("Drive root folder error: {err}"));
            return (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": err })),
            )
                .into_response();
        }
    };
    let current_id = query
        .folder_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| root_id.clone());
    if !is_valid_drive_id(&current_id) {
        return invalid_id_response();
    }
    let q = format!("'{current_id}' in parents and trashed = false");
    let url = format!(
        "https://www.googleapis.com/drive/v3/files?q={}&orderBy=folder,name&fields=files(id,name,mimeType,parents,modifiedTime,size)&pageSize=200",
        urlencoding::encode(&q)
    );
    let resp = match state
        .auth
        .http
        .get(&url)
        .bearer_auth(&sess.access_token)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            let st = r.status();
            let txt = read_error_body_bounded(r).await;
            return drive_err_response(&state, st, "Drive list failed", &txt);
        }
        Err(e) => return drive_net_err_response(&state, "Failed to list Google Drive items", e),
    };
    let parsed = match parse_json_bounded::<DriveFilesList>(
        resp,
        MAX_DRIVE_META_BYTES,
        "Failed to parse Google Drive list",
    )
    .await
    {
        Ok(l) => l,
        Err(msg) => {
            record_drive_error(&state, "error", msg.clone());
            return (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": msg })),
            )
                .into_response();
        }
    };

    let items: Vec<DriveItem> = parsed
        .files
        .into_iter()
        .map(|f| DriveItem {
            id: f.id,
            name: f.name,
            is_folder: f.mime_type == FOLDER_MIME,
            parent_id: f.parents.and_then(|p| p.into_iter().next()),
            modified_time: f.modified_time,
            size_bytes: f.size.and_then(|s| s.parse::<u64>().ok()),
        })
        .collect();

    let root_name = sess
        .root_folder_name
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| ROOT_FOLDER_NAME.to_string());

    Json(DriveListResponse {
        root_folder_id: root_id,
        root_folder_name: root_name,
        current_folder_id: current_id,
        items,
    })
    .into_response()
}

#[derive(Deserialize)]
pub struct BrowseFoldersQuery {
    pub parent_id: Option<String>,
}

pub async fn drive_browse_folders(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<BrowseFoldersQuery>,
) -> Response {
    let (_, sess) = match require_session(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let parent_id = query
        .parent_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "root".to_string());
    if !is_valid_drive_id(&parent_id) {
        return invalid_id_response();
    }
    let q = format!("'{parent_id}' in parents and mimeType = '{FOLDER_MIME}' and trashed = false");
    let url = format!(
        "https://www.googleapis.com/drive/v3/files?q={}&orderBy=name&fields=files(id,name,mimeType,parents,modifiedTime)&pageSize=200",
        urlencoding::encode(&q)
    );
    let resp = match state
        .auth
        .http
        .get(&url)
        .bearer_auth(&sess.access_token)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            let st = r.status();
            let txt = read_error_body_bounded(r).await;
            return drive_err_response(&state, st, "Browse folders failed", &txt);
        }
        Err(e) => return drive_net_err_response(&state, "Failed to browse Google Drive folders", e),
    };
    let parsed = match parse_json_bounded::<DriveFilesList>(
        resp,
        MAX_DRIVE_META_BYTES,
        "Failed to parse Google Drive folders",
    )
    .await
    {
        Ok(l) => l,
        Err(msg) => {
            record_drive_error(&state, "error", msg.clone());
            return (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": msg })),
            )
                .into_response();
        }
    };
    let folders: Vec<DriveItem> = parsed
        .files
        .into_iter()
        .map(|f| DriveItem {
            id: f.id,
            name: f.name,
            is_folder: true,
            parent_id: f.parents.and_then(|p| p.into_iter().next()),
            modified_time: f.modified_time,
            size_bytes: None,
        })
        .collect();
    Json(DriveFolderBrowseResponse {
        current_folder_id: parent_id,
        folders,
    })
    .into_response()
}

pub async fn drive_set_root(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<DriveSetRootReq>,
) -> Response {
    let (tok, sess) = match require_session(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let folder_id = req.folder_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let folder_name = req.folder_name.as_deref().and_then(sanitize_drive_name);

    if let Some(fid) = folder_id {
        if !is_valid_drive_id(&fid) {
            return invalid_id_response();
        }
        let fname: String = folder_name
            .unwrap_or_else(|| "Selected Folder".to_string())
            .chars()
            .take(128)
            .collect();
        state
            .auth
            .set_root_folder(&tok, Some(fid.clone()), Some(fname.clone()))
            .await;
        return Json(serde_json::json!({
            "ok": true,
            "root_folder_id": fid,
            "root_folder_name": fname,
        }))
        .into_response();
    }

    state.auth.set_root_folder(&tok, None, None).await;
    let mut cleared_sess = sess;
    cleared_sess.root_folder_id = None;
    cleared_sess.root_folder_name = None;
    match ensure_root_folder(&state, &tok, &cleared_sess).await {
        Ok(default_id) => Json(serde_json::json!({
            "ok": true,
            "root_folder_id": default_id,
            "root_folder_name": ROOT_FOLDER_NAME,
        }))
        .into_response(),
        Err(err) => {
            record_drive_error(&state, "error", format!("Drive reset root error: {err}"));
            (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": err })),
            )
                .into_response()
        }
    }
}

pub async fn drive_create_folder(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<DriveCreateFolderReq>,
) -> Response {
    let (tok, sess) = match require_session(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let Some(name) = sanitize_drive_name(&req.name) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Folder name required" })),
        )
            .into_response();
    };
    let parent_id = match req.parent_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        Some(pid) => {
            if !is_valid_drive_id(&pid) {
                return invalid_id_response();
            }
            pid
        }
        None => match ensure_root_folder(&state, &tok, &sess).await {
            Ok(id) => id,
            Err(err) => {
                record_drive_error(&state, "error", format!("Drive create folder root error: {err}"));
                return (
                    StatusCode::BAD_GATEWAY,
                    Json(serde_json::json!({ "error": err })),
                )
                    .into_response();
            }
        },
    };
    let resp = match state
        .auth
        .http
        .post("https://www.googleapis.com/drive/v3/files?fields=id,name,mimeType,parents,modifiedTime")
        .bearer_auth(&sess.access_token)
        .json(&serde_json::json!({
            "name": name,
            "mimeType": FOLDER_MIME,
            "parents": [parent_id],
        }))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            let st = r.status();
            let txt = read_error_body_bounded(r).await;
            return drive_err_response(&state, st, "Create folder failed", &txt);
        }
        Err(e) => return drive_net_err_response(&state, "Failed to create folder in Google Drive", e),
    };
    match parse_json_bounded::<DriveFileObj>(
        resp,
        MAX_DRIVE_META_BYTES,
        "Failed to parse created folder",
    )
    .await
    {
        Ok(f) => Json(DriveItem {
            id: f.id,
            name: f.name,
            is_folder: true,
            parent_id: f.parents.and_then(|p| p.into_iter().next()),
            modified_time: f.modified_time,
            size_bytes: None,
        })
        .into_response(),
        Err(msg) => {
            record_drive_error(&state, "error", msg.clone());
            (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": msg })),
            )
                .into_response()
        }
    }
}

pub async fn drive_save_diagram(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<DriveSaveDiagramReq>,
) -> Response {
    let (tok, sess) = match require_session(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let Some(clean_name) = sanitize_drive_name(&req.name) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Diagram name required" })),
        )
            .into_response();
    };
    if req.scene_json.len() > MAX_DIAGRAM_JSON_BYTES {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(serde_json::json!({ "error": "Diagram payload exceeds 8 MB limit" })),
        )
            .into_response();
    }
    let file_name = if clean_name.ends_with(".bohat.json") {
        clean_name
    } else {
        format!("{clean_name}.bohat.json")
    };
    let parent_id = match req.parent_folder_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        Some(pid) => {
            if !is_valid_drive_id(&pid) {
                return invalid_id_response();
            }
            pid
        }
        None => match ensure_root_folder(&state, &tok, &sess).await {
            Ok(id) => id,
            Err(err) => {
                record_drive_error(&state, "error", format!("Drive save root error: {err}"));
                return (
                    StatusCode::BAD_GATEWAY,
                    Json(serde_json::json!({ "error": err })),
                )
                    .into_response();
            }
        },
    };
    let existing_file_id = req.file_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if let Some(ref fid) = existing_file_id {
        if !is_valid_drive_id(fid) {
            return invalid_id_response();
        }
    }

    // Cryptographically random boundary prevents multipart boundary injection
    let mut boundary = format!("bohat_drive_{}", crate::auth::random_token_b64(18));
    while req.scene_json.contains(&boundary) {
        boundary = format!("bohat_drive_{}", crate::auth::random_token_b64(18));
    }
    let metadata = if existing_file_id.is_some() {
        serde_json::json!({ "name": file_name })
    } else {
        serde_json::json!({
            "name": file_name,
            "mimeType": DIAGRAM_MIME,
            "parents": [parent_id],
        })
    };
    let body = format!(
        "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{}\r\n--{boundary}\r\nContent-Type: {DIAGRAM_MIME}\r\n\r\n{}\r\n--{boundary}--",
        metadata, req.scene_json
    );
    let content_type = format!("multipart/related; boundary={boundary}");

    let request = if let Some(fid) = existing_file_id {
        let url = format!(
            "https://www.googleapis.com/upload/drive/v3/files/{}?uploadType=multipart&fields=id,name,parents",
            urlencoding::encode(&fid)
        );
        state.auth.http.patch(&url)
    } else {
        state.auth.http.post(
            "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id,name,parents",
        )
    };

    let resp = match request
        .bearer_auth(&sess.access_token)
        .header(header::CONTENT_TYPE, content_type)
        .body(body)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            let st = r.status();
            let txt = read_error_body_bounded(r).await;
            return drive_err_response(&state, st, "Save diagram failed", &txt);
        }
        Err(e) => return drive_net_err_response(&state, "Failed to save diagram to Google Drive", e),
    };

    match parse_json_bounded::<DriveFileObj>(
        resp,
        MAX_DRIVE_META_BYTES,
        "Failed to parse saved diagram response",
    )
    .await
    {
        Ok(f) => {
            state
                .drive_saves_total
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Json(DriveSaveDiagramResp {
                id: f.id,
                name: f.name,
                parent_folder_id: f
                    .parents
                    .and_then(|p| p.into_iter().next())
                    .unwrap_or(parent_id),
            })
            .into_response()
        }
        Err(msg) => {
            record_drive_error(&state, "error", msg.clone());
            (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": msg })),
            )
                .into_response()
        }
    }
}

pub async fn drive_load_diagram(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let (_, sess) = match require_session(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    if !is_valid_drive_id(&id) {
        return invalid_id_response();
    }
    let meta_url = format!(
        "https://www.googleapis.com/drive/v3/files/{}?fields=id,name,parents,size",
        urlencoding::encode(&id)
    );
    let meta = match state
        .auth
        .http
        .get(&meta_url)
        .bearer_auth(&sess.access_token)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => {
            match parse_json_bounded::<DriveFileObj>(
                r,
                MAX_DRIVE_META_BYTES,
                "Failed to parse diagram metadata",
            )
            .await
            {
                Ok(m) => m,
                Err(msg) => {
                    record_drive_error(&state, "error", msg.clone());
                    return (
                        StatusCode::BAD_GATEWAY,
                        Json(serde_json::json!({ "error": msg })),
                    )
                        .into_response();
                }
            }
        }
        Ok(r) => {
            let st = r.status();
            let txt = read_error_body_bounded(r).await;
            return drive_err_response(&state, st, "Load diagram metadata failed", &txt);
        }
        Err(e) => return drive_net_err_response(&state, "Failed to load diagram metadata", e),
    };

    if meta
        .size
        .as_deref()
        .and_then(|s| s.parse::<u64>().ok())
        .is_some_and(|sz| sz > MAX_DIAGRAM_JSON_BYTES as u64)
    {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(serde_json::json!({ "error": "Diagram exceeds 8 MB limit" })),
        )
            .into_response();
    }

    let media_url = format!(
        "https://www.googleapis.com/drive/v3/files/{}?alt=media",
        urlencoding::encode(&id)
    );
    let scene_json = match state
        .auth
        .http
        .get(&media_url)
        .bearer_auth(&sess.access_token)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => {
            match read_response_bounded(r, MAX_DIAGRAM_JSON_BYTES).await {
                Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                Err(ReadBoundedError::TooLarge) => {
                    return (
                        StatusCode::PAYLOAD_TOO_LARGE,
                        Json(serde_json::json!({ "error": "Diagram exceeds 8 MB limit" })),
                    )
                        .into_response();
                }
                Err(ReadBoundedError::Network(e)) => {
                    return drive_net_err_response(
                        &state,
                        "Failed to download diagram from Google Drive",
                        e,
                    );
                }
            }
        }
        Ok(r) => {
            let st = r.status();
            let txt = read_error_body_bounded(r).await;
            return drive_err_response(&state, st, "Download diagram failed", &txt);
        }
        Err(e) => {
            return drive_net_err_response(
                &state,
                "Failed to download diagram from Google Drive",
                e,
            )
        }
    };

    Json(DriveLoadDiagramResp {
        id: meta.id,
        name: meta.name,
        parent_folder_id: meta.parents.and_then(|p| p.into_iter().next()),
        scene_json,
    })
    .into_response()
}

pub async fn drive_update_item(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<DriveUpdateItemReq>,
) -> Response {
    let (_, sess) = match require_session(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    if !is_valid_drive_id(&id) {
        return invalid_id_response();
    }
    let mut url = format!(
        "https://www.googleapis.com/drive/v3/files/{}?fields=id,name,mimeType,parents,modifiedTime",
        urlencoding::encode(&id)
    );
    if let (Some(new_p), Some(old_p)) = (&req.new_parent_id, &req.old_parent_id) {
        if !is_valid_drive_id(new_p) || !is_valid_drive_id(old_p) {
            return invalid_id_response();
        }
        url.push_str(&format!(
            "&addParents={}&removeParents={}",
            urlencoding::encode(new_p),
            urlencoding::encode(old_p)
        ));
    }
    let mut body = serde_json::Map::new();
    if let Some(raw_name) = req.name {
        let Some(name) = sanitize_drive_name(&raw_name) else {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": "Invalid item name" })),
            )
                .into_response();
        };
        body.insert("name".to_string(), serde_json::Value::String(name));
    }
    let resp = match state
        .auth
        .http
        .patch(&url)
        .bearer_auth(&sess.access_token)
        .json(&serde_json::Value::Object(body))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            let st = r.status();
            let txt = read_error_body_bounded(r).await;
            return drive_err_response(&state, st, "Update item failed", &txt);
        }
        Err(e) => return drive_net_err_response(&state, "Failed to update Google Drive item", e),
    };
    match parse_json_bounded::<DriveFileObj>(
        resp,
        MAX_DRIVE_META_BYTES,
        "Failed to parse updated item",
    )
    .await
    {
        Ok(f) => Json(DriveItem {
            id: f.id,
            name: f.name,
            is_folder: f.mime_type == FOLDER_MIME,
            parent_id: f.parents.and_then(|p| p.into_iter().next()),
            modified_time: f.modified_time,
            size_bytes: None,
        })
        .into_response(),
        Err(msg) => {
            record_drive_error(&state, "error", msg.clone());
            (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": msg })),
            )
                .into_response()
        }
    }
}

pub async fn drive_delete_item(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let (_, sess) = match require_session(&state, &headers).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    if !is_valid_drive_id(&id) {
        return invalid_id_response();
    }
    let url = format!(
        "https://www.googleapis.com/drive/v3/files/{}",
        urlencoding::encode(&id)
    );
    match state
        .auth
        .http
        .patch(&url)
        .bearer_auth(&sess.access_token)
        .json(&serde_json::json!({ "trashed": true }))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => {
            (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response()
        }
        Ok(r) => {
            let st = r.status();
            let txt = read_error_body_bounded(r).await;
            drive_err_response(&state, st, "Delete item failed", &txt)
        }
        Err(e) => drive_net_err_response(&state, "Failed to delete Google Drive item", e),
    }
}
