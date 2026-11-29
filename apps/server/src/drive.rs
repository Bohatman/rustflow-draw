//! Google Drive integration over pure `std` and `rustflow-stdx`.

use crate::{
    auth::{extract_session_token, StoredSession},
    AppState,
};
use rustflow_collab_protocol::{
    DriveCreateFolderReq, DriveFolderBrowseResponse, DriveItem, DriveListResponse,
    DriveLoadDiagramResp, DriveSaveDiagramReq, DriveSaveDiagramResp, DriveSetRootReq,
    DriveUpdateItemReq,
};
use rustflow_stdx::{
    encoding::url_encode,
    http_ws::HttpResponse,
    https_client::https_request,
    json::{parse_json, to_json_string, JsonValue},
};

const FOLDER_MIME: &str = "application/vnd.google-apps.folder";
const DIAGRAM_MIME: &str = "application/json";
const ROOT_FOLDER_NAME: &str = "Bohat Draw.io";

pub fn drive_err_response(status: u16, context: &str, body: &str) -> HttpResponse {
    if status == 401 || status == 403 {
        let mut obj = JsonValue::obj();
        obj.insert("error", JsonValue::Str("Google Drive permission required — please Sign Out and Sign in with Google again.".into()));
        return HttpResponse::json(403, to_json_string(&obj));
    }
    let clean: String = body.chars().take(240).collect();
    let mut obj = JsonValue::obj();
    obj.insert("error", JsonValue::Str(format!("{context} ({status}): {clean}")));
    HttpResponse::json(400, to_json_string(&obj))
}

pub fn drive_net_err_response(msg: String) -> HttpResponse {
    let mut obj = JsonValue::obj();
    obj.insert("error", JsonValue::Str(msg));
    HttpResponse::json(400, to_json_string(&obj))
}

pub fn require_session(
    state: &AppState,
    headers: &[(String, String)],
) -> Result<(String, StoredSession), HttpResponse> {
    let Some(tok) = extract_session_token(headers) else {
        let mut obj = JsonValue::obj();
        obj.insert("error", JsonValue::Str("Not signed in".into()));
        return Err(HttpResponse::json(401, to_json_string(&obj)));
    };
    let Some(sess) = state.auth.get_valid_session(&tok) else {
        let mut obj = JsonValue::obj();
        obj.insert("error", JsonValue::Str("Session expired, please sign in again".into()));
        return Err(HttpResponse::json(401, to_json_string(&obj)));
    };
    Ok((tok, sess))
}

#[derive(Debug, Clone)]
pub struct DriveFileObj {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    pub parents: Option<Vec<String>>,
    pub modified_time: Option<String>,
    pub size: Option<String>,
}

impl DriveFileObj {
    pub fn from_json_value(v: &JsonValue) -> Result<Self, String> {
        let id = v.get_str("id").ok_or("DriveFileObj missing id")?.to_string();
        let name = v.get_str("name").unwrap_or("").to_string();
        let mime_type = v.get_str("mimeType").unwrap_or("").to_string();
        let parents = if let Some(JsonValue::Array(arr)) = v.get("parents") {
            Some(arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
        } else {
            None
        };
        let modified_time = v.get_str("modifiedTime").map(|s| s.to_string());
        let size = v.get_str("size").map(|s| s.to_string());
        Ok(Self {
            id,
            name,
            mime_type,
            parents,
            modified_time,
            size,
        })
    }
}

pub fn ensure_root_folder(
    state: &AppState,
    token: &str,
    sess: &StoredSession,
) -> Result<String, String> {
    if let Some(fid) = &sess.root_folder_id {
        return Ok(fid.clone());
    }
    let q = format!(
        "name = '{}' and mimeType = '{}' and trashed = false",
        ROOT_FOLDER_NAME, FOLDER_MIME
    );
    let url = format!(
        "https://www.googleapis.com/drive/v3/files?q={}&fields=files(id,name)&pageSize=5",
        url_encode(&q)
    );
    let resp = https_request(
        "GET",
        &url,
        &[("authorization", &format!("Bearer {}", sess.access_token))],
        None,
    ).map_err(|e| format!("Drive query error: {e}"))?;

    if resp.status != 200 {
        return Err(format!("Drive list root failed ({}): {}", resp.status, resp.text()));
    }

    let json_val = parse_json(&resp.text()).map_err(|e| format!("Drive parse error: {e}"))?;
    if let Some(JsonValue::Array(files)) = json_val.get("files") {
        if let Some(first) = files.first() {
            if let Ok(file_obj) = DriveFileObj::from_json_value(first) {
                state.auth.set_root_folder(
                    token,
                    Some(file_obj.id.clone()),
                    Some(ROOT_FOLDER_NAME.to_string()),
                );
                return Ok(file_obj.id);
            }
        }
    }

    let mut create_obj = JsonValue::obj();
    create_obj.insert("name", JsonValue::Str(ROOT_FOLDER_NAME.to_string()));
    create_obj.insert("mimeType", JsonValue::Str(FOLDER_MIME.to_string()));
    let create_body = to_json_string(&create_obj);

    let create_resp = https_request(
        "POST",
        "https://www.googleapis.com/drive/v3/files?fields=id,name",
        &[
            ("authorization", &format!("Bearer {}", sess.access_token)),
            ("content-type", "application/json"),
        ],
        Some(create_body.as_bytes()),
    ).map_err(|e| format!("Drive create root error: {e}"))?;

    if create_resp.status != 200 && create_resp.status != 201 {
        return Err(format!("Drive create root failed ({}): {}", create_resp.status, create_resp.text()));
    }

    let created_json = parse_json(&create_resp.text()).map_err(|e| format!("Drive root parse error: {e}"))?;
    let created_id = created_json.get_str("id").ok_or("Missing created folder id")?.to_string();

    state.auth.set_root_folder(
        token,
        Some(created_id.clone()),
        Some(ROOT_FOLDER_NAME.to_string()),
    );
    Ok(created_id)
}

// 1. GET /api/drive/list
pub fn handle_drive_list(req: &rustflow_stdx::http_ws::HttpRequest, state: &AppState) -> HttpResponse {
    let (token, sess) = match require_session(state, &req.headers) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let root_id = match ensure_root_folder(state, &token, &sess) {
        Ok(id) => id,
        Err(e) => return drive_net_err_response(e),
    };

    let folder_id = req.query_param("folder_id").filter(|s| !s.trim().is_empty()).unwrap_or(root_id.clone());
    let safe_id = folder_id.replace('\'', "");

    let q = format!(
        "'{}' in parents and trashed = false",
        safe_id
    );
    let url = format!(
        "https://www.googleapis.com/drive/v3/files?q={}&orderBy=folder,name&fields=files(id,name,mimeType,parents,modifiedTime,size)&pageSize=200",
        url_encode(&q)
    );
    let resp = match https_request(
        "GET",
        &url,
        &[("authorization", &format!("Bearer {}", sess.access_token))],
        None,
    ) {
        Ok(r) => r,
        Err(e) => return drive_net_err_response(e),
    };

    if resp.status != 200 {
        return drive_err_response(resp.status, "Drive list files failed", &resp.text());
    }

    let json_val = match parse_json(&resp.text()) {
        Ok(v) => v,
        Err(e) => return drive_net_err_response(format!("Parse error: {e}")),
    };

    let mut items = Vec::new();
    if let Some(JsonValue::Array(files)) = json_val.get("files") {
        for f in files {
            if let Ok(fo) = DriveFileObj::from_json_value(f) {
                let size_bytes = fo.size.and_then(|s| s.parse::<u64>().ok());
                items.push(DriveItem {
                    id: fo.id,
                    name: fo.name,
                    is_folder: fo.mime_type == FOLDER_MIME,
                    parent_id: Some(folder_id.clone()),
                    modified_time: fo.modified_time,
                    size_bytes,
                });
            }
        }
    }

    let list_resp = DriveListResponse {
        root_folder_id: root_id,
        root_folder_name: sess.root_folder_name.clone().unwrap_or(ROOT_FOLDER_NAME.to_string()),
        current_folder_id: folder_id,
        items,
    };
    HttpResponse::json(200, to_json_string(&list_resp.to_json_value()))
}

// 2. GET /api/drive/browse-folders
pub fn handle_drive_browse_folders(req: &rustflow_stdx::http_ws::HttpRequest, state: &AppState) -> HttpResponse {
    let (_, sess) = match require_session(state, &req.headers) {
        Ok(v) => v,
        Err(resp) => return resp,
    };

    let parent_id = req.query_param("parent_id").unwrap_or_default();
    let q = if parent_id.is_empty() {
        format!("mimeType = '{}' and trashed = false", FOLDER_MIME)
    } else {
        format!("'{}' in parents and mimeType = '{}' and trashed = false", parent_id, FOLDER_MIME)
    };

    let url = format!(
        "https://www.googleapis.com/drive/v3/files?q={}&fields=files(id,name,parents,modifiedTime)&pageSize=100",
        url_encode(&q)
    );
    let resp = match https_request(
        "GET",
        &url,
        &[("authorization", &format!("Bearer {}", sess.access_token))],
        None,
    ) {
        Ok(r) => r,
        Err(e) => return drive_net_err_response(e),
    };

    if resp.status != 200 {
        return drive_err_response(resp.status, "Browse folders failed", &resp.text());
    }

    let json_val = match parse_json(&resp.text()) {
        Ok(v) => v,
        Err(e) => return drive_net_err_response(format!("Parse error: {e}")),
    };

    let mut folders = Vec::new();
    if let Some(JsonValue::Array(files)) = json_val.get("files") {
        for f in files {
            if let Ok(fo) = DriveFileObj::from_json_value(f) {
                folders.push(DriveItem {
                    id: fo.id,
                    name: fo.name,
                    is_folder: true,
                    parent_id: fo.parents.and_then(|p| p.into_iter().next()),
                    modified_time: fo.modified_time,
                    size_bytes: None,
                });
            }
        }
    }

    let browse_resp = DriveFolderBrowseResponse {
        current_folder_id: parent_id,
        folders,
    };
    HttpResponse::json(200, to_json_string(&browse_resp.to_json_value()))
}

// 3. POST /api/drive/root
pub fn handle_drive_root(req: &rustflow_stdx::http_ws::HttpRequest, state: &AppState) -> HttpResponse {
    let (token, _sess) = match require_session(state, &req.headers) {
        Ok(v) => v,
        Err(resp) => return resp,
    };

    let set_root_req = match parse_json(&String::from_utf8_lossy(&req.body))
        .ok()
        .and_then(|v| DriveSetRootReq::from_json_value(&v).ok())
    {
        Some(r) => r,
        None => {
            let mut obj = JsonValue::obj();
            obj.insert("error", JsonValue::Str("Invalid request body".into()));
            return HttpResponse::json(400, to_json_string(&obj));
        }
    };

    if let Some(fid) = set_root_req.folder_id {
        state.auth.set_root_folder(&token, Some(fid), set_root_req.folder_name);
    }
    let mut obj = JsonValue::obj();
    obj.insert("ok", JsonValue::Bool(true));
    HttpResponse::json(200, to_json_string(&obj))
}

// 4. POST /api/drive/folders
pub fn handle_drive_create_folder(req: &rustflow_stdx::http_ws::HttpRequest, state: &AppState) -> HttpResponse {
    let (token, sess) = match require_session(state, &req.headers) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let root_id = match ensure_root_folder(state, &token, &sess) {
        Ok(id) => id,
        Err(e) => return drive_net_err_response(e),
    };

    let create_req = match parse_json(&String::from_utf8_lossy(&req.body))
        .ok()
        .and_then(|v| DriveCreateFolderReq::from_json_value(&v).ok())
    {
        Some(r) => r,
        None => {
            let mut obj = JsonValue::obj();
            obj.insert("error", JsonValue::Str("Invalid request body".into()));
            return HttpResponse::json(400, to_json_string(&obj));
        }
    };

    let parent = create_req.parent_id.unwrap_or(root_id);
    let mut folder_obj = JsonValue::obj();
    folder_obj.insert("name", JsonValue::Str(create_req.name));
    folder_obj.insert("mimeType", JsonValue::Str(FOLDER_MIME.into()));
    let mut parents_arr = Vec::new();
    parents_arr.push(JsonValue::Str(parent));
    folder_obj.insert("parents", JsonValue::Array(parents_arr));

    let body_str = to_json_string(&folder_obj);
    let resp = match https_request(
        "POST",
        "https://www.googleapis.com/drive/v3/files?fields=id,name,mimeType,parents,modifiedTime",
        &[
            ("authorization", &format!("Bearer {}", sess.access_token)),
            ("content-type", "application/json"),
        ],
        Some(body_str.as_bytes()),
    ) {
        Ok(r) => r,
        Err(e) => return drive_net_err_response(e),
    };

    if resp.status != 200 && resp.status != 201 {
        return drive_err_response(resp.status, "Create folder failed", &resp.text());
    }

    let json_val = match parse_json(&resp.text()) {
        Ok(v) => v,
        Err(e) => return drive_net_err_response(format!("Parse error: {e}")),
    };

    if let Ok(fo) = DriveFileObj::from_json_value(&json_val) {
        let item = DriveItem {
            id: fo.id,
            name: fo.name,
            is_folder: true,
            parent_id: fo.parents.and_then(|p| p.into_iter().next()),
            modified_time: fo.modified_time,
            size_bytes: None,
        };
        return HttpResponse::json(200, to_json_string(&item.to_json_value()));
    }

    drive_net_err_response("Failed to parse created folder response".into())
}

// 5. POST /api/drive/diagrams
pub fn handle_drive_save_diagram(req: &rustflow_stdx::http_ws::HttpRequest, state: &AppState) -> HttpResponse {
    let (token, sess) = match require_session(state, &req.headers) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let root_id = match ensure_root_folder(state, &token, &sess) {
        Ok(id) => id,
        Err(e) => return drive_net_err_response(e),
    };

    let save_req = match parse_json(&String::from_utf8_lossy(&req.body))
        .ok()
        .and_then(|v| DriveSaveDiagramReq::from_json_value(&v).ok())
    {
        Some(r) => r,
        None => {
            let mut obj = JsonValue::obj();
            obj.insert("error", JsonValue::Str("Invalid request body".into()));
            return HttpResponse::json(400, to_json_string(&obj));
        }
    };

    let parent = save_req.parent_folder_id.clone().unwrap_or(root_id);

    if let Some(file_id) = &save_req.file_id {
        let meta_url = format!(
            "https://www.googleapis.com/drive/v3/files/{}?fields=id,name,parents,modifiedTime",
            url_encode(file_id)
        );
        let mut meta_obj = JsonValue::obj();
        meta_obj.insert("name", JsonValue::Str(save_req.name.clone()));
        let _ = https_request(
            "PATCH",
            &meta_url,
            &[
                ("authorization", &format!("Bearer {}", sess.access_token)),
                ("content-type", "application/json"),
            ],
            Some(to_json_string(&meta_obj).as_bytes()),
        );

        let upload_url = format!(
            "https://www.googleapis.com/upload/drive/v3/files/{}?uploadType=media",
            url_encode(file_id)
        );
        let upload_resp = match https_request(
            "PATCH",
            &upload_url,
            &[
                ("authorization", &format!("Bearer {}", sess.access_token)),
                ("content-type", DIAGRAM_MIME),
            ],
            Some(save_req.scene_json.as_bytes()),
        ) {
            Ok(r) => r,
            Err(e) => return drive_net_err_response(e),
        };

        if upload_resp.status != 200 {
            return drive_err_response(upload_resp.status, "Update diagram media failed", &upload_resp.text());
        }

        let resp = DriveSaveDiagramResp {
            id: file_id.clone(),
            name: save_req.name,
            parent_folder_id: parent,
        };
        return HttpResponse::json(200, to_json_string(&resp.to_json_value()));
    } else {
        let boundary = "-------314159265358979323846";
        let mut meta_obj = JsonValue::obj();
        meta_obj.insert("name", JsonValue::Str(save_req.name.clone()));
        meta_obj.insert("mimeType", JsonValue::Str(DIAGRAM_MIME.into()));
        let mut parents = Vec::new();
        parents.push(JsonValue::Str(parent.clone()));
        meta_obj.insert("parents", JsonValue::Array(parents));

        let meta_str = to_json_string(&meta_obj);
        let mut full_bytes = format!(
            "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta_str}\r\n--{boundary}\r\nContent-Type: {DIAGRAM_MIME}\r\n\r\n",
        ).into_bytes();
        full_bytes.extend_from_slice(save_req.scene_json.as_bytes());
        full_bytes.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        let upload_url = "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id,name,parents,modifiedTime";
        let resp = match https_request(
            "POST",
            upload_url,
            &[
                ("authorization", &format!("Bearer {}", sess.access_token)),
                ("content-type", &format!("multipart/related; boundary={boundary}")),
            ],
            Some(&full_bytes),
        ) {
            Ok(r) => r,
            Err(e) => return drive_net_err_response(e),
        };

        if resp.status != 200 && resp.status != 201 {
            return drive_err_response(resp.status, "Create diagram failed", &resp.text());
        }

        let resp_json = match parse_json(&resp.text()) {
            Ok(v) => v,
            Err(e) => return drive_net_err_response(format!("Parse error: {e}")),
        };

        let created_id = resp_json.get_str("id").unwrap_or("").to_string();

        let resp = DriveSaveDiagramResp {
            id: created_id,
            name: save_req.name,
            parent_folder_id: parent,
        };
        HttpResponse::json(200, to_json_string(&resp.to_json_value()))
    }
}

// 6. GET /api/drive/diagrams/{id}
pub fn handle_drive_load_diagram(id: &str, req: &rustflow_stdx::http_ws::HttpRequest, state: &AppState) -> HttpResponse {
    let (_, sess) = match require_session(state, &req.headers) {
        Ok(v) => v,
        Err(resp) => return resp,
    };

    let meta_url = format!(
        "https://www.googleapis.com/drive/v3/files/{}?fields=id,name,parents,modifiedTime",
        url_encode(id)
    );
    let meta_resp = match https_request(
        "GET",
        &meta_url,
        &[("authorization", &format!("Bearer {}", sess.access_token))],
        None,
    ) {
        Ok(r) => r,
        Err(e) => return drive_net_err_response(e),
    };

    if meta_resp.status != 200 {
        return drive_err_response(meta_resp.status, "Load diagram metadata failed", &meta_resp.text());
    }

    let meta_json = match parse_json(&meta_resp.text()) {
        Ok(v) => v,
        Err(e) => return drive_net_err_response(format!("Parse metadata error: {e}")),
    };

    let file_name = meta_json.get_str("name").unwrap_or("").to_string();
    let parents = if let Some(JsonValue::Array(arr)) = meta_json.get("parents") {
        arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).next()
    } else {
        None
    };

    let media_url = format!(
        "https://www.googleapis.com/drive/v3/files/{}?alt=media",
        url_encode(id)
    );
    let media_resp = match https_request(
        "GET",
        &media_url,
        &[("authorization", &format!("Bearer {}", sess.access_token))],
        None,
    ) {
        Ok(r) => r,
        Err(e) => return drive_net_err_response(e),
    };

    if media_resp.status != 200 {
        return drive_err_response(media_resp.status, "Download diagram media failed", &media_resp.text());
    }

    let scene_json = media_resp.text();
    let load_resp = DriveLoadDiagramResp {
        id: id.to_string(),
        name: file_name,
        parent_folder_id: parents,
        scene_json,
    };
    HttpResponse::json(200, to_json_string(&load_resp.to_json_value()))
}

// 7. PATCH /api/drive/items/{id}
pub fn handle_drive_update_item(id: &str, req: &rustflow_stdx::http_ws::HttpRequest, state: &AppState) -> HttpResponse {
    let (_, sess) = match require_session(state, &req.headers) {
        Ok(v) => v,
        Err(resp) => return resp,
    };

    let update_req = match parse_json(&String::from_utf8_lossy(&req.body))
        .ok()
        .and_then(|v| DriveUpdateItemReq::from_json_value(&v).ok())
    {
        Some(r) => r,
        None => {
            let mut obj = JsonValue::obj();
            obj.insert("error", JsonValue::Str("Invalid request body".into()));
            return HttpResponse::json(400, to_json_string(&obj));
        }
    };

    let mut url = format!(
        "https://www.googleapis.com/drive/v3/files/{}?fields=id,name,mimeType,parents,modifiedTime",
        url_encode(id)
    );
    if let (Some(new_p), Some(old_p)) = (&update_req.new_parent_id, &update_req.old_parent_id) {
        url.push_str(&format!(
            "&addParents={}&removeParents={}",
            url_encode(new_p),
            url_encode(old_p)
        ));
    }

    let mut body_obj = JsonValue::obj();
    if let Some(name) = update_req.name.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        body_obj.insert("name", JsonValue::Str(name));
    }
    let body_str = to_json_string(&body_obj);

    let resp = match https_request(
        "PATCH",
        &url,
        &[
            ("authorization", &format!("Bearer {}", sess.access_token)),
            ("content-type", "application/json"),
        ],
        Some(body_str.as_bytes()),
    ) {
        Ok(r) => r,
        Err(e) => return drive_net_err_response(e),
    };

    if resp.status != 200 {
        return drive_err_response(resp.status, "Update item failed", &resp.text());
    }

    let json_val = match parse_json(&resp.text()) {
        Ok(v) => v,
        Err(e) => return drive_net_err_response(format!("Parse error: {e}")),
    };

    if let Ok(fo) = DriveFileObj::from_json_value(&json_val) {
        let item = DriveItem {
            id: fo.id,
            name: fo.name,
            is_folder: fo.mime_type == FOLDER_MIME,
            parent_id: fo.parents.and_then(|p| p.into_iter().next()),
            modified_time: fo.modified_time,
            size_bytes: None,
        };
        return HttpResponse::json(200, to_json_string(&item.to_json_value()));
    }

    drive_net_err_response("Failed to parse updated item response".into())
}

// 8. DELETE /api/drive/items/{id}
pub fn handle_drive_delete_item(id: &str, req: &rustflow_stdx::http_ws::HttpRequest, state: &AppState) -> HttpResponse {
    let (_, sess) = match require_session(state, &req.headers) {
        Ok(v) => v,
        Err(resp) => return resp,
    };

    let url = format!(
        "https://www.googleapis.com/drive/v3/files/{}",
        url_encode(id)
    );
    let mut trash_obj = JsonValue::obj();
    trash_obj.insert("trashed", JsonValue::Bool(true));
    let body_str = to_json_string(&trash_obj);

    let resp = match https_request(
        "PATCH",
        &url,
        &[
            ("authorization", &format!("Bearer {}", sess.access_token)),
            ("content-type", "application/json"),
        ],
        Some(body_str.as_bytes()),
    ) {
        Ok(r) => r,
        Err(e) => return drive_net_err_response(e),
    };

    if resp.status != 200 {
        return drive_err_response(resp.status, "Delete item failed", &resp.text());
    }

    let mut obj = JsonValue::obj();
    obj.insert("ok", JsonValue::Bool(true));
    HttpResponse::json(200, to_json_string(&obj))
}
