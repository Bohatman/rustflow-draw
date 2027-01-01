use crate::{
    auth::{extract_session_token, unix_now, StoredSession},
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    Json,
};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::Arc,
};
use tokio::sync::{Mutex, RwLock};

const DEFAULT_KM_STORE_PATH: &str = "data/km_posts.json";
const MAX_KM_POSTS: usize = 2_000;
const MAX_BODY_CHARS: usize = 200_000;
const KM_HTML: &str = include_str!("../assets/km.html");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KmPost {
    pub id: String,
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub cover_image_url: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub body_markdown: String,
    /// `"published"` or `"draft"`
    #[serde(default = "default_published")]
    pub status: String,
    pub author_id: String,
    pub author_email: String,
    pub author_name: String,
    #[serde(default)]
    pub author_handle: String,
    #[serde(default)]
    pub author_avatar: Option<String>,
    #[serde(default)]
    pub drive_file_id: Option<String>,
    #[serde(default)]
    pub claps: u64,
    #[serde(default = "default_read_min")]
    pub read_minutes: u32,
    pub created_at: u64,
    pub updated_at: u64,
}

fn default_published() -> String {
    "published".to_string()
}

fn default_read_min() -> u32 {
    1
}

/// Public view of a post (omits private author_email).
#[derive(Debug, Clone, Serialize)]
pub struct KmPostView {
    pub id: String,
    pub slug: String,
    pub title: String,
    pub subtitle: String,
    pub cover_image_url: String,
    pub tags: Vec<String>,
    pub body_markdown: String,
    pub status: String,
    pub author_id: String,
    pub author_name: String,
    pub author_handle: String,
    pub author_avatar: Option<String>,
    pub drive_file_id: Option<String>,
    pub claps: u64,
    pub read_minutes: u32,
    pub created_at: u64,
    pub updated_at: u64,
    pub can_edit: bool,
}

impl KmPost {
    fn to_view(&self, viewer: Option<&StoredSession>, is_admin: bool) -> KmPostView {
        let is_owner = viewer.is_some_and(|s| {
            (!self.author_id.is_empty() && s.user.id == self.author_id)
                || (!self.author_email.is_empty()
                    && s.user.email.eq_ignore_ascii_case(&self.author_email))
        });
        let handle = if !self.author_handle.trim().is_empty() {
            self.author_handle.clone()
        } else {
            derive_author_handle(&self.author_name, &self.author_email, &self.author_id)
        };
        KmPostView {
            id: self.id.clone(),
            slug: self.slug.clone(),
            title: self.title.clone(),
            subtitle: self.subtitle.clone(),
            cover_image_url: self.cover_image_url.clone(),
            tags: self.tags.clone(),
            body_markdown: self.body_markdown.clone(),
            status: self.status.clone(),
            author_id: self.author_id.clone(),
            author_name: self.author_name.clone(),
            author_handle: handle,
            author_avatar: self.author_avatar.clone(),
            drive_file_id: self.drive_file_id.clone(),
            claps: self.claps,
            read_minutes: self.read_minutes,
            created_at: self.created_at,
            updated_at: self.updated_at,
            can_edit: is_owner || is_admin,
        }
    }
}

pub struct KmStore {
    posts: RwLock<Vec<KmPost>>,
    store_path: Option<PathBuf>,
    persist_lock: Mutex<()>,
    clap_rate: std::sync::Mutex<std::collections::HashMap<std::net::IpAddr, (u64, u32)>>,
    last_clap_persist: std::sync::atomic::AtomicU64,
}

impl KmStore {
    pub fn for_port(port: u16) -> Self {
        if port == 0 {
            Self::in_memory()
        } else {
            Self::with_path(PathBuf::from(DEFAULT_KM_STORE_PATH))
        }
    }

    pub fn in_memory() -> Self {
        Self {
            posts: RwLock::new(Vec::new()),
            store_path: None,
            persist_lock: Mutex::new(()),
            clap_rate: std::sync::Mutex::new(std::collections::HashMap::new()),
            last_clap_persist: std::sync::atomic::AtomicU64::new(0),
        }
    }

    pub fn with_path(path: PathBuf) -> Self {
        let mut loaded = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<KmPost>>(&raw).ok())
            .unwrap_or_default();
        if loaded.is_empty() {
            loaded = default_seed_posts();
        }
        Self {
            posts: RwLock::new(loaded),
            store_path: Some(path),
            persist_lock: Mutex::new(()),
            clap_rate: std::sync::Mutex::new(std::collections::HashMap::new()),
            last_clap_persist: std::sync::atomic::AtomicU64::new(0),
        }
    }

    fn allow_clap_from_ip(&self, ip: std::net::IpAddr) -> bool {
        let now = unix_now();
        let Ok(mut map) = self.clap_rate.lock() else {
            return true;
        };
        if map.len() > 4096 {
            map.retain(|_, (window_start, _)| now.saturating_sub(*window_start) < 60);
        }
        let entry = map.entry(ip).or_insert((now, 0));
        if now.saturating_sub(entry.0) >= 60 {
            *entry = (now, 1);
            true
        } else if entry.1 < 30 {
            entry.1 += 1;
            true
        } else {
            false
        }
    }

    fn should_persist_clap(&self) -> bool {
        use std::sync::atomic::Ordering;
        let now = unix_now();
        let prev = self.last_clap_persist.load(Ordering::Relaxed);
        if now.saturating_sub(prev) >= 5 {
            self.last_clap_persist
                .compare_exchange(prev, now, Ordering::SeqCst, Ordering::Relaxed)
                .is_ok()
        } else {
            false
        }
    }

    pub(crate) async fn admin_list_all(&self) -> Vec<KmPost> {
        let mut list = self.posts.read().await.clone();
        list.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        list
    }

    pub(crate) async fn admin_moderate(
        &self,
        id: &str,
        action: &str,
    ) -> Result<(String, String), &'static str> {
        let outcome = {
            let mut posts = self.posts.write().await;
            let Some(pos) = posts.iter().position(|p| p.id == id || p.slug == id) else {
                return Err("Story not found");
            };
            match action {
                "delete" => {
                    let removed = posts.remove(pos);
                    (removed.slug, "deleted".to_string())
                }
                "unpublish" => {
                    posts[pos].status = "draft".to_string();
                    posts[pos].updated_at = unix_now();
                    (posts[pos].slug.clone(), "unpublished".to_string())
                }
                "publish" => {
                    posts[pos].status = "published".to_string();
                    posts[pos].updated_at = unix_now();
                    (posts[pos].slug.clone(), "published".to_string())
                }
                _ => return Err("Unsupported moderation action"),
            }
        };
        self.persist().await;
        Ok(outcome)
    }

    async fn persist(&self) {
        let Some(path) = self.store_path.as_ref() else {
            return;
        };
        let _guard = self.persist_lock.lock().await;
        let snapshot = self.posts.read().await.clone();
        let Ok(json) = serde_json::to_string_pretty(&snapshot) else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json.as_bytes()).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
            }
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

fn default_seed_posts() -> Vec<KmPost> {
    let now = unix_now();
    vec![
        KmPost {
            id: "seed01kafka".to_string(),
            slug: "designing-high-throughput-kafka-kraft-pipelines-seed01".to_string(),
            title: "Designing High-Throughput Apache Kafka KRaft Pipelines with Live Backpressure".to_string(),
            subtitle: "How to model broker capacity, partition fan-out, and consumer lag visually before your next production incident.".to_string(),
            cover_image_url: String::new(),
            tags: vec!["Architecture".into(), "Kafka".into(), "System Design".into()],
            body_markdown: "## Why Static Architecture Diagrams Go Stale\n\nMost system design docs show boxes and arrows at rest—never what happens when ingestion jumps from **50k msg/s** to **180k msg/s**. With **Bohat Draw**, every diagram embedded in a KM story stays interactive in 2D and 3D.\n\n{{diagram:template=apache-kafka}}\n\n### Capacity & Backpressure Checklist\n\n- **Model real throughput units:** Set `Emit` and `Capacity` in `TPS`, `msg/s`, or `Gbps` directly on each broker or consumer group.\n- **Verify failover paths:** Connect sibling consumer pools so overflow traffic redirects automatically when a primary tier saturates.\n- **Spot congestion immediately:** Overloaded links visibly slow down and pulse amber/red during walkthroughs.\n\n```yaml\n# Example KRaft controller quorum sizing\nprocess.roles: broker,controller\nnum.network.threads: 8\nnum.io.threads: 16\n```\n\nOpen this topology in **Studio** to toggle 3D elevation, run Story Mode, or export an animated GIF for your next RFC.".to_string(),
            status: "published".to_string(),
            author_id: "bohat-editorial".to_string(),
            author_email: String::new(),
            author_name: "Bohat Draw Engineering".to_string(),
            author_handle: "bohat".to_string(),
            author_avatar: None,
            drive_file_id: None,
            claps: 42,
            read_minutes: 3,
            created_at: now.saturating_sub(86400 * 3),
            updated_at: now.saturating_sub(86400 * 3),
        },
        KmPost {
            id: "seed02aws3t".to_string(),
            slug: "production-aws-3-tier-web-architecture-walkthrough-seed02".to_string(),
            title: "Production AWS 3-Tier Web Architecture: Edge Caching, Auto-Scaling & Failover".to_string(),
            subtitle: "A practical reference blueprint combining CloudFront, ALB, ECS services, Redis cache, and multi-AZ Postgres.".to_string(),
            cover_image_url: String::new(),
            tags: vec!["Cloud".into(), "Architecture".into(), "Kubernetes".into()],
            body_markdown: "## Interactive Reference Blueprint\n\nExplore the live multi-tier topology below—drag to pan, zoom into any tier, or launch it in Studio to simulate traffic spikes across your application fleet.\n\n{{diagram:template=aws-3tier}}\n\n### Key Design Decisions\n\n1. **Edge absorption:** Terminate TLS and cache static/API responses at CloudFront to protect origin compute.\n2. **Stateless compute tier:** Run horizontally scaled ECS/Kubernetes replicas behind an Application Load Balancer.\n3. **Read-through caching:** Offload hot read queries to Redis before hitting primary RDS storage.\n\n> Tip: Sign in with Google at the top right to publish your own engineering notes and import `.bohat.json` diagrams directly from Google Drive.".to_string(),
            status: "published".to_string(),
            author_id: "bohat-editorial".to_string(),
            author_email: String::new(),
            author_name: "Bohat Draw Engineering".to_string(),
            author_handle: "bohat".to_string(),
            author_avatar: None,
            drive_file_id: None,
            claps: 29,
            read_minutes: 2,
            created_at: now.saturating_sub(86400 * 7),
            updated_at: now.saturating_sub(86400 * 7),
        },
    ]
}

pub fn derive_author_handle(name: &str, email: &str, author_id: &str) -> String {
    let raw = email
        .split('@')
        .next()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(name);
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if (ch == '.' || ch == '-' || ch == '_' || ch.is_whitespace())
            && !prev_dash
            && !out.is_empty()
        {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 32 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        let short: String = author_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(10)
            .collect();
        if short.is_empty() {
            "author".to_string()
        } else {
            format!("user-{short}")
        }
    } else {
        trimmed
    }
}

fn gen_short_id() -> String {
    let mut buf = [0u8; 6];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    let mut out = String::with_capacity(12);
    for b in buf {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn slugify(title: &str, id: &str) -> String {
    let mut s = String::new();
    let mut prev_dash = false;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            s.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if (ch.is_whitespace() || ch == '-' || ch == '_') && !prev_dash && !s.is_empty() {
            s.push('-');
            prev_dash = true;
        }
        if s.len() >= 60 {
            break;
        }
    }
    let trimmed = s.trim_matches('-');
    let short = &id[..id.len().min(6)];
    if trimmed.is_empty() {
        format!("story-{short}")
    } else {
        format!("{trimmed}-{short}")
    }
}

fn estimate_read_minutes(body: &str) -> u32 {
    let ascii_words = body.split_whitespace().count();
    let non_ascii_chars = body.chars().filter(|c| !c.is_ascii() && !c.is_whitespace()).count();
    // ~200 words/min for Latin scripts, ~450 chars/min for Thai/CJK
    let mins = (ascii_words as f32 / 200.0) + (non_ascii_chars as f32 / 450.0);
    (mins.ceil() as u32).max(1)
}

fn sanitize_cover_url(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() || t.len() > 1024 {
        return String::new();
    }
    if t.starts_with("https://") || t.starts_with("http://") || (t.starts_with('/') && !t.starts_with("//")) {
        t.to_string()
    } else {
        String::new()
    }
}

fn sanitize_tags(raw: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for t in raw {
        let clean: String = t
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(32)
            .collect();
        if !clean.is_empty() && !out.iter().any(|x: &String| x.eq_ignore_ascii_case(&clean)) {
            out.push(clean);
            if out.len() >= 5 {
                break;
            }
        }
    }
    out
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

async fn optional_session(state: &AppState, headers: &HeaderMap) -> Option<StoredSession> {
    let tok = extract_session_token(headers)?;
    state.auth.get_valid_session(&tok).await
}

async fn require_google_session(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<StoredSession, Response> {
    match optional_session(state, headers).await {
        Some(s) => Ok(s),
        None => Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "error": "Please sign in with Google to publish or manage KM stories."
            })),
        )
            .into_response()),
    }
}

/// `GET /km` — Medium-style Knowledge Management & Blog Home Page.
pub async fn km_index_page() -> impl IntoResponse {
    Html(KM_HTML)
}

/// `GET /km/{slug}` — Serves either an individual story or a personal author blog (`/km/@handle`).
pub async fn km_article_page(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
) -> impl IntoResponse {
    if let Some(handle_raw) = slug.strip_prefix('@') {
        let handle = handle_raw.trim().to_ascii_lowercase();
        let posts = state.km.posts.read().await;
        let author_name = posts
            .iter()
            .find(|p| {
                let h = if !p.author_handle.is_empty() {
                    p.author_handle.as_str()
                } else {
                    ""
                };
                h.eq_ignore_ascii_case(&handle)
                    || derive_author_handle(&p.author_name, &p.author_email, &p.author_id)
                        .eq_ignore_ascii_case(&handle)
            })
            .map(|p| p.author_name.clone())
            .unwrap_or_else(|| format!("@{handle}"));
        drop(posts);
        let safe_title = html_escape(&format!("{author_name} (@{handle}) — Bohat Draw Personal Blog"));
        let safe_desc = html_escape(&format!(
            "Personal architecture docs, engineering stories, and live interactive diagrams published by {author_name} on Bohat Draw."
        ));
        let html = KM_HTML
            .replace(
                "<title>Bohat Draw KM — Engineering Stories &amp; Architecture Notes</title>",
                &format!("<title>{safe_title}</title>"),
            )
            .replace(
                "content=\"Engineering stories, architecture guides, and live interactive 2D/3D diagrams by Bohat Draw creators.\"",
                &format!("content=\"{safe_desc}\""),
            );
        return Html(html);
    }

    let posts = state.km.posts.read().await;
    let found = posts
        .iter()
        .find(|p| p.status == "published" && (p.slug == slug || p.id == slug))
        .cloned();
    drop(posts);

    let Some(post) = found else {
        return Html(KM_HTML.to_string());
    };
    let safe_title = html_escape(&format!("{} — Bohat Draw KM", post.title));
    let desc_raw = if !post.subtitle.trim().is_empty() {
        post.subtitle.clone()
    } else {
        post.body_markdown.chars().take(180).collect()
    };
    let safe_desc = html_escape(&desc_raw);
    let html = KM_HTML
        .replace(
            "<title>Bohat Draw KM — Engineering Stories &amp; Architecture Notes</title>",
            &format!("<title>{safe_title}</title>"),
        )
        .replace(
            "content=\"Engineering stories, architecture guides, and live diagrams by Bohat Draw creators.\"",
            &format!("content=\"{safe_desc}\""),
        );
    Html(html)
}

#[derive(Deserialize)]
pub struct ListPostsQuery {
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub mine: Option<String>,
}

/// `GET /api/km/posts`
pub async fn list_posts(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<ListPostsQuery>,
) -> impl IntoResponse {
    let viewer = optional_session(&state, &headers).await;
    let is_admin = viewer
        .as_ref()
        .is_some_and(|s| state.is_admin_email(&s.user.email));
    let only_mine = matches!(query.mine.as_deref(), Some("1" | "true"));
    let tag_filter = query
        .tag
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"));
    let q_filter = query
        .q
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());

    let posts = state.km.posts.read().await;
    let mut items: Vec<KmPostView> = posts
        .iter()
        .filter(|p| {
            let is_owner = viewer.as_ref().is_some_and(|s| {
                (!p.author_id.is_empty() && s.user.id == p.author_id)
                    || (!p.author_email.is_empty()
                        && s.user.email.eq_ignore_ascii_case(&p.author_email))
            });
            if only_mine {
                return is_owner;
            }
            p.status == "published" || is_owner || is_admin
        })
        .filter(|p| {
            if let Some(tag) = tag_filter {
                p.tags.iter().any(|t| t.eq_ignore_ascii_case(tag))
            } else {
                true
            }
        })
        .filter(|p| {
            if let Some(ref q) = q_filter {
                p.title.to_lowercase().contains(q)
                    || p.subtitle.to_lowercase().contains(q)
                    || p.author_name.to_lowercase().contains(q)
                    || p.tags.iter().any(|t| t.to_lowercase().contains(q))
                    || p.body_markdown.to_lowercase().contains(q)
            } else {
                true
            }
        })
        .map(|p| p.to_view(viewer.as_ref(), is_admin))
        .collect();

    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));

    // Collect distinct tags across published posts for the topic ribbon
    let mut tags: Vec<String> = Vec::new();
    for p in posts.iter().filter(|p| p.status == "published") {
        for t in &p.tags {
            if !tags.iter().any(|x| x.eq_ignore_ascii_case(t)) {
                tags.push(t.clone());
            }
        }
    }

    Json(serde_json::json!({
        "posts": items,
        "tags": tags,
    }))
}

/// `GET /api/km/posts/{slug_or_id}`
pub async fn get_post(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(slug_or_id): Path<String>,
) -> Response {
    let viewer = optional_session(&state, &headers).await;
    let is_admin = viewer
        .as_ref()
        .is_some_and(|s| state.is_admin_email(&s.user.email));
    let posts = state.km.posts.read().await;
    let Some(post) = posts
        .iter()
        .find(|p| p.slug == slug_or_id || p.id == slug_or_id)
    else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "Story not found" })),
        )
            .into_response();
    };
    let view = post.to_view(viewer.as_ref(), is_admin);
    if post.status != "published" && !view.can_edit {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "Story not found" })),
        )
            .into_response();
    }
    Json(view).into_response()
}

#[derive(Deserialize)]
pub struct UpsertPostReq {
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub cover_image_url: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub body_markdown: String,
    #[serde(default = "default_published")]
    pub status: String,
    #[serde(default)]
    pub drive_file_id: Option<String>,
}

/// `POST /api/km/posts` — Create a new KM story (requires Google Sign-In).
pub async fn create_post(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<UpsertPostReq>,
) -> Response {
    let sess = match require_google_session(&state, &headers).await {
        Ok(s) => s,
        Err(resp) => return resp,
    };

    let title: String = req.title.trim().chars().take(180).collect();
    if title.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Title is required" })),
        )
            .into_response();
    }
    let body: String = req.body_markdown.chars().take(MAX_BODY_CHARS).collect();
    if body.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Story content cannot be empty" })),
        )
            .into_response();
    }

    let now = unix_now();
    let id = gen_short_id();
    let slug = slugify(&title, &id);
    let status = if req.status.eq_ignore_ascii_case("draft") {
        "draft".to_string()
    } else {
        "published".to_string()
    };
    let post = KmPost {
        id: id.clone(),
        slug,
        title,
        subtitle: req.subtitle.trim().chars().take(320).collect(),
        cover_image_url: sanitize_cover_url(&req.cover_image_url),
        tags: sanitize_tags(&req.tags),
        read_minutes: estimate_read_minutes(&body),
        body_markdown: body,
        status,
        author_id: sess.user.id.clone(),
        author_email: sess.user.email.clone(),
        author_name: sess.user.name.clone(),
        author_handle: derive_author_handle(&sess.user.name, &sess.user.email, &sess.user.id),
        author_avatar: sess.user.avatar_url.clone(),
        drive_file_id: req.drive_file_id.filter(|s| !s.trim().is_empty()),
        claps: 0,
        created_at: now,
        updated_at: now,
    };

    {
        let mut posts = state.km.posts.write().await;
        if posts.len() >= MAX_KM_POSTS {
            return (
                StatusCode::INSUFFICIENT_STORAGE,
                Json(serde_json::json!({ "error": "Maximum KM post limit reached" })),
            )
                .into_response();
        }
        posts.push(post.clone());
    }
    state.km.persist().await;
    state.log_event(
        "info",
        format!("KM post created by {}: {}", sess.user.email, post.slug),
    );
    let is_admin = state.is_admin_email(&sess.user.email);
    (StatusCode::CREATED, Json(post.to_view(Some(&sess), is_admin))).into_response()
}

/// `PUT /api/km/posts/{id}` — Update an existing KM story (owner or admin).
pub async fn update_post(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<UpsertPostReq>,
) -> Response {
    let sess = match require_google_session(&state, &headers).await {
        Ok(s) => s,
        Err(resp) => return resp,
    };
    let is_admin = state.is_admin_email(&sess.user.email);
    let title: String = req.title.trim().chars().take(180).collect();
    if title.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Title is required" })),
        )
            .into_response();
    }
    let body: String = req.body_markdown.chars().take(MAX_BODY_CHARS).collect();
    if body.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Story content cannot be empty" })),
        )
            .into_response();
    }

    let updated_view = {
        let mut posts = state.km.posts.write().await;
        let Some(post) = posts.iter_mut().find(|p| p.id == id || p.slug == id) else {
            return (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": "Story not found" })),
            )
                .into_response();
        };
        let is_owner = (!post.author_id.is_empty() && sess.user.id == post.author_id)
            || (!post.author_email.is_empty()
                && sess.user.email.eq_ignore_ascii_case(&post.author_email));
        if !is_owner && !is_admin {
            return (
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({ "error": "Only the author can edit this story" })),
            )
                .into_response();
        }
        post.title = title;
        post.subtitle = req.subtitle.trim().chars().take(320).collect();
        post.cover_image_url = sanitize_cover_url(&req.cover_image_url);
        post.tags = sanitize_tags(&req.tags);
        post.read_minutes = estimate_read_minutes(&body);
        post.body_markdown = body;
        post.status = if req.status.eq_ignore_ascii_case("draft") {
            "draft".to_string()
        } else {
            "published".to_string()
        };
        if req.drive_file_id.is_some() {
            post.drive_file_id = req.drive_file_id.filter(|s| !s.trim().is_empty());
        }
        post.updated_at = unix_now();
        post.to_view(Some(&sess), is_admin)
    };

    state.km.persist().await;
    Json(updated_view).into_response()
}

/// `DELETE /api/km/posts/{id}` — Delete a KM story (owner or admin).
pub async fn delete_post(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let sess = match require_google_session(&state, &headers).await {
        Ok(s) => s,
        Err(resp) => return resp,
    };
    let is_admin = state.is_admin_email(&sess.user.email);

    let removed_slug = {
        let mut posts = state.km.posts.write().await;
        let Some(pos) = posts.iter().position(|p| p.id == id || p.slug == id) else {
            return (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": "Story not found" })),
            )
                .into_response();
        };
        let post = &posts[pos];
        let is_owner = (!post.author_id.is_empty() && sess.user.id == post.author_id)
            || (!post.author_email.is_empty()
                && sess.user.email.eq_ignore_ascii_case(&post.author_email));
        if !is_owner && !is_admin {
            return (
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({ "error": "Only the author can delete this story" })),
            )
                .into_response();
        }
        posts.remove(pos).slug
    };

    state.km.persist().await;
    state.log_event(
        "info",
        format!("KM post deleted by {}: {}", sess.user.email, removed_slug),
    );
    Json(serde_json::json!({ "ok": true, "deleted": removed_slug })).into_response()
}

/// `POST /api/km/posts/{id}/clap` — Public Medium-style clap counter (rate-limited & disk-debounced).
pub async fn clap_post(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    extensions: axum::http::Extensions,
) -> Response {
    let peer = extensions
        .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
        .map(|c| c.0);
    let ip = crate::client_ip(peer, &headers);
    if !state.km.allow_clap_from_ip(ip) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({ "error": "Too many claps — please try again in a minute" })),
        )
            .into_response();
    }
    let new_claps = {
        let mut posts = state.km.posts.write().await;
        let Some(post) = posts
            .iter_mut()
            .find(|p| p.status == "published" && (p.id == id || p.slug == id))
        else {
            return (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": "Story not found" })),
            )
                .into_response();
        };
        post.claps = post.claps.saturating_add(1);
        post.claps
    };
    if state.km.should_persist_clap() {
        state.km.persist().await;
    }
    Json(serde_json::json!({ "claps": new_claps })).into_response()
}

/// `GET /api/km/authors/{handle}` — Personal blog profile & all published (or own) stories for an author.
pub async fn get_author_blog(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(handle_raw): Path<String>,
) -> impl IntoResponse {
    let handle = handle_raw
        .trim()
        .trim_start_matches('@')
        .to_ascii_lowercase();
    let viewer = optional_session(&state, &headers).await;
    let is_admin = viewer
        .as_ref()
        .is_some_and(|s| state.is_admin_email(&s.user.email));

    let posts = state.km.posts.read().await;
    let mut items: Vec<KmPostView> = posts
        .iter()
        .filter(|p| {
            let h = if !p.author_handle.is_empty() {
                p.author_handle.clone()
            } else {
                derive_author_handle(&p.author_name, &p.author_email, &p.author_id)
            };
            if !h.eq_ignore_ascii_case(&handle) {
                return false;
            }
            let is_owner = viewer.as_ref().is_some_and(|s| {
                (!p.author_id.is_empty() && s.user.id == p.author_id)
                    || (!p.author_email.is_empty()
                        && s.user.email.eq_ignore_ascii_case(&p.author_email))
            });
            p.status == "published" || is_owner || is_admin
        })
        .map(|p| p.to_view(viewer.as_ref(), is_admin))
        .collect();
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));

    let viewer_is_self = viewer.as_ref().is_some_and(|s| {
        derive_author_handle(&s.user.name, &s.user.email, &s.user.id)
            .eq_ignore_ascii_case(&handle)
    });
    let author_name = items
        .first()
        .map(|p| p.author_name.clone())
        .or_else(|| {
            if viewer_is_self {
                viewer.as_ref().map(|s| s.user.name.clone())
            } else {
                None
            }
        })
        .unwrap_or_else(|| format!("@{handle}"));
    let author_avatar = items
        .first()
        .and_then(|p| p.author_avatar.clone())
        .or_else(|| {
            if viewer_is_self {
                viewer.as_ref().and_then(|s| s.user.avatar_url.clone())
            } else {
                None
            }
        });
    let total_claps: u64 = items.iter().map(|p| p.claps).sum();

    Json(serde_json::json!({
        "handle": handle,
        "name": author_name,
        "avatar": author_avatar,
        "isSelf": viewer_is_self,
        "postCount": items.len(),
        "totalClaps": total_claps,
        "posts": items,
    }))
}
