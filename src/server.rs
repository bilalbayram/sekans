use crate::agent::{
    AgentDispatchRequest, ResolvedDispatch, TrustScope, approve_scope_trust, fingerprint_forgejo,
    format_agent_prompt, is_scope_trusted, redact_text, revoke_scope_trust, sanitize_url,
};
use crate::config::{ResolvedConfig, ScreenConfig, TargetKind, safe_join, slugify};
use crate::forgejo::create_issue_for_pin;
use crate::ios::{
    self, IosBridgeHub, IosInputAction, MJPEG_BOUNDARY, SekansKitSourceEntry,
};
use crate::mcp::mcp_http_handler;
use crate::proxy::bridge_js;
use crate::state::{AgentDispatchRecord, NewPinInput, Pin, ScreenReview, ScreenStatus, SekansState};
use crate::ui::studio_html;
use axum::Router;
use axum::body::Body;
use axum::extract::ws::{Message as WsMessage, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{delete, get, patch, post};
use chrono::Utc;
use futures_util::SinkExt;
use futures_util::stream::Stream;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::Arc;
use tokio::sync::{RwLock, broadcast, mpsc};
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StudioPushEvent {
    SyncState,
    Navigate {
        screen_id: Option<String>,
        viewport: Option<String>,
        reload: bool,
        skip_ios_action: bool,
    },
    TelemetryUpdated,
    IosRouteChanged {
        target: String,
        path: String,
        screen_id: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeErrorEntry {
    pub kind: String,
    pub message: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub screen_id: Option<String>,
    #[serde(default)]
    pub timestamp: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkEntry {
    pub kind: String,
    pub method: String,
    pub url: String,
    pub status: u16,
    pub ok: bool,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub error_body: Option<String>,
    #[serde(default, skip_serializing)]
    pub error_body_truncated: bool,
    #[serde(default)]
    pub page_url: Option<String>,
    #[serde(default)]
    pub screen_id: Option<String>,
    #[serde(default)]
    pub timestamp: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BreadcrumbEntry {
    pub kind: String,
    pub label: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub screen_id: Option<String>,
    #[serde(default)]
    pub timestamp: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpClientInfo {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol_version: Option<String>,
    #[serde(default)]
    pub initialized: bool,
    pub connected_at: String,
    pub last_seen_at: String,
    #[serde(skip)]
    pub last_broadcast_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_tool: Option<String>,
}

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<RwLock<ResolvedConfig>>,
    pub studio_port: u16,
    pub proxy_ports: HashMap<String, u16>,
    pub cli_trusted: bool,
    pub state: Arc<RwLock<SekansState>>,
    pub runtime_errors: Arc<RwLock<Vec<RuntimeErrorEntry>>>,
    pub network_log: Arc<RwLock<Vec<NetworkEntry>>>,
    pub breadcrumbs: Arc<RwLock<Vec<BreadcrumbEntry>>>,
    pub mcp_client: Arc<RwLock<Option<McpClientInfo>>>,
    pub events_tx: broadcast::Sender<StudioPushEvent>,
    pub http: reqwest::Client,
    pub ios_bridge: IosBridgeHub,
}

fn allowed_studio_origins(studio_port: u16) -> Vec<HeaderValue> {
    let mut origins = Vec::with_capacity(3);
    for host in ["127.0.0.1", "localhost", "[::1]"] {
        if let Ok(v) = HeaderValue::from_str(&format!("http://{host}:{studio_port}")) {
            origins.push(v);
        }
    }
    origins
}

fn is_allowed_loopback_host(host_header: &str, studio_port: u16) -> bool {
    let host = host_header.trim().to_ascii_lowercase();
    if studio_port == 0 {
        return host == "127.0.0.1"
            || host == "localhost"
            || host == "[::1]"
            || host.starts_with("127.0.0.1:")
            || host.starts_with("localhost:")
            || host.starts_with("[::1]:");
    }
    host == format!("127.0.0.1:{studio_port}")
        || host == format!("localhost:{studio_port}")
        || host == format!("[::1]:{studio_port}")
}

fn is_allowed_studio_origin(origin: &str, studio_port: u16) -> bool {
    let o = origin.trim().to_ascii_lowercase();
    if studio_port == 0 {
        return o.starts_with("http://127.0.0.1:")
            || o.starts_with("http://localhost:")
            || o.starts_with("http://[::1]:");
    }
    o == format!("http://127.0.0.1:{studio_port}")
        || o == format!("http://localhost:{studio_port}")
        || o == format!("http://[::1]:{studio_port}")
}

fn is_allowed_proxy_origin(origin: &str, proxy_ports: &HashMap<String, u16>) -> bool {
    let o = origin.trim().to_ascii_lowercase();
    proxy_ports.values().any(|&port| {
        o == format!("http://127.0.0.1:{port}")
            || o == format!("http://localhost:{port}")
            || o == format!("http://[::1]:{port}")
    })
}

async fn enforce_loopback_origin_and_host(
    State(st): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    if let Some(host_val) = req.headers().get(header::HOST) {
        let valid_host = host_val
            .to_str()
            .is_ok_and(|h| is_allowed_loopback_host(h, st.studio_port));
        if !valid_host {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "Forbidden Host header" })),
            )
                .into_response();
        }
    }

    if let Some(origin_val) = req.headers().get(header::ORIGIN) {
        let path = req.uri().path();
        let allowed = origin_val.to_str().is_ok_and(|origin| {
            if is_allowed_studio_origin(origin, st.studio_port) {
                true
            } else if path == "/__sekans/bridge.js" {
                is_allowed_proxy_origin(origin, &st.proxy_ports)
            } else {
                false
            }
        });
        if !allowed {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "Forbidden Origin header" })),
            )
                .into_response();
        }
    }

    next.run(req).await
}

pub fn build_router(app_state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_studio_origins(
            app_state.studio_port,
        )))
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/", get(index_handler))
        .route("/__sekans/bridge.js", get(bridge_handler))
        .route("/mcp", post(mcp_http_handler))
        .route("/api/events", get(studio_events_handler))
        .route("/api/bootstrap", get(bootstrap_handler))
        .route("/api/thumb/{screen_id}", get(thumb_handler))
        .route("/api/errors", post(record_error_handler))
        .route("/api/network", post(record_network_handler))
        .route("/api/breadcrumbs", post(record_breadcrumb_handler))
        .route("/api/telemetry", delete(clear_telemetry_handler))
        .route("/api/screens", post(add_screen_handler))
        .route("/api/screens/{screen_id}", delete(delete_screen_handler))
        .route("/api/config/save", post(save_config_handler))
        .route("/api/screens/{screen_id}/review", patch(update_review_handler))
        .route("/api/pins", post(create_pin_handler))
        .route("/api/pins/{id}", patch(update_pin_handler))
        .route("/api/pins/{id}", delete(delete_pin_handler))
        .route("/api/pins/{id}/forgejo", post(export_pin_forgejo_handler))
        .route("/api/agent/dispatch", post(dispatch_agent_handler))
        .route("/api/agent/prompt", post(format_screen_prompt_handler))
        .route("/api/trust", post(update_trust_handler))
        // Native iOS / Simulator + SekansKit bridge routes
        .route("/api/ios/devices", get(ios_devices_handler))
        .route("/api/ios/bridge", get(ios_bridge_ws_handler))
        .route("/api/ios/{target}/stream", get(ios_stream_handler))
        .route("/api/ios/{target}/display", get(ios_display_handler))
        .route("/api/ios/{target}/device", post(ios_set_device_handler))
        .route("/api/ios/{target}/tree", get(ios_tree_handler))
        .route("/api/ios/{target}/input", post(ios_input_handler))
        .route("/api/ios/{target}/navigate", post(ios_navigate_handler))
        .route(
            "/api/ios/{target}/settings",
            get(ios_get_settings_handler).post(ios_post_settings_handler),
        )
        .route("/api/ios/{target}/screenshot", post(ios_screenshot_handler))
        .layer(middleware::from_fn_with_state(
            app_state.clone(),
            enforce_loopback_origin_and_host,
        ))
        .layer(cors)
        .with_state(app_state)
}

async fn index_handler() -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/html; charset=utf-8"),
        )
        .header(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("frame-ancestors 'none'"),
        )
        .header(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        )
        .header(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        )
        .body(Body::from(studio_html()))
        .unwrap()
}

async fn bridge_handler(State(st): State<AppState>) -> Response {
    let capture_body = st.config.read().await.raw.project.capture_response_body;
    Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/javascript; charset=utf-8"),
        )
        .header(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))
        .body(Body::from(bridge_js(st.studio_port, capture_body)))
        .unwrap()
}

fn build_screen_view(
    cfg: &ResolvedConfig,
    proxy_ports: &HashMap<String, u16>,
    s: &ScreenConfig,
) -> Value {
    let target_kind = cfg
        .raw
        .targets
        .get(&s.target)
        .map(|t| t.kind)
        .unwrap_or(TargetKind::Web);
    let proxy_url = if target_kind == TargetKind::Ios {
        format!("/api/ios/{}/stream", s.target)
    } else {
        proxy_ports
            .get(&s.target)
            .map(|p| format!("http://127.0.0.1:{p}{}", s.path))
            .unwrap_or_else(|| s.path.clone())
    };
    let default_vp = if target_kind == TargetKind::Ios {
        "mobile"
    } else {
        "desktop"
    };
    json!({
        "id": s.id,
        "group": s.group,
        "title": s.title,
        "target": s.target,
        "target_kind": target_kind,
        "path": s.path,
        "live_url": proxy_url,
        "description": s.description,
        "has_thumbnail": s.thumbnail.is_some(),
        "files": s.files,
        "checklist": s.checklist,
        "viewport": s.viewport.clone().unwrap_or_else(|| default_vp.to_string()),
        "launch_args": s.launch_args,
    })
}

#[derive(Serialize)]
struct TargetView {
    name: String,
    kind: TargetKind,
    label: String,
    upstream_url: String,
    proxy_url: String,
    udid: Option<String>,
    bundle_id: Option<String>,
    scheme: Option<String>,
    xcode_project: Option<String>,
    sekans_kit_connected: bool,
    axe_available: bool,
}

async fn bootstrap_handler(State(st): State<AppState>) -> impl IntoResponse {
    let cfg = st.config.read().await;
    let state_guard = st.state.read().await;
    let errors_guard = st.runtime_errors.read().await;
    let net_guard = st.network_log.read().await;
    let crumbs_guard = st.breadcrumbs.read().await;
    let axe_avail = ios::is_axe_available();
    let connected_clients = st.ios_bridge.connected_clients().await;

    let mut targets: Vec<TargetView> = Vec::with_capacity(cfg.raw.targets.len());
    for (name, t) in &cfg.raw.targets {
        let port = st.proxy_ports.get(name).copied().unwrap_or(st.studio_port);
        let runtime_udid = st
            .ios_bridge
            .get_active_udid(name)
            .await
            .or_else(|| t.udid.clone());
        let kit_connected = if t.kind == TargetKind::Ios {
            st.ios_bridge.is_connected_for(t.bundle_id.as_deref()).await
        } else {
            false
        };
        targets.push(TargetView {
            name: name.clone(),
            kind: t.kind,
            label: t.label.clone().unwrap_or_else(|| name.clone()),
            upstream_url: t.url.clone(),
            proxy_url: if t.kind == TargetKind::Web {
                format!("http://127.0.0.1:{port}")
            } else {
                format!("/api/ios/{name}/stream")
            },
            udid: runtime_udid,
            bundle_id: t.bundle_id.clone(),
            scheme: t.scheme.clone(),
            xcode_project: t.xcode_project.clone(),
            sekans_kit_connected: kit_connected,
            axe_available: axe_avail,
        });
    }
    targets.sort_by(|a, b| a.name.cmp(&b.name));

    let screens: Vec<serde_json::Value> = cfg
        .raw
        .screens
        .iter()
        .map(|s| build_screen_view(&cfg, &st.proxy_ports, s))
        .collect();

    let mcp_client = st.mcp_client.read().await.clone();
    let agent_bridge =
        ResolvedDispatch::resolve(cfg.raw.agent.as_ref(), &cfg.project_root, st.cli_trusted)
            .status();

    let forgejo_view = cfg.raw.forgejo.as_ref().map(|f| {
        let fp = fingerprint_forgejo(f);
        let trusted = st.cli_trusted || is_scope_trusted(&cfg.project_root, TrustScope::Forgejo, &fp);
        json!({
            "base_url": f.base_url,
            "repo": f.repo,
            "token_env": f.token_env,
            "has_token": cfg.forgejo_token().is_some(),
            "trusted": trusted,
            "fingerprint": fp,
        })
    });

    Json(json!({
        "project": {
            "name": cfg.raw.project.name,
            "root": cfg.project_root.display().to_string(),
            "config_path": cfg.config_path.display().to_string(),
            "is_ephemeral": cfg.is_ephemeral,
        },
        "forgejo": forgejo_view,
        "agent": {
            "mcp_url": format!("http://127.0.0.1:{}/mcp", st.studio_port),
            "mcp_client": mcp_client,
            "dispatch": agent_bridge,
        },
        "ios": {
            "axe_available": axe_avail,
            "xcrun_available": ios::is_xcrun_available(),
            "connected_clients": connected_clients,
        },
        "targets": targets,
        "screens": screens,
        "state": *state_guard,
        "telemetry": {
            "errors": *errors_guard,
            "network": *net_guard,
            "breadcrumbs": *crumbs_guard,
        },
    }))
}

async fn thumb_handler(State(st): State<AppState>, Path(screen_id): Path<String>) -> Response {
    let (project_root, thumb_rel) = {
        let cfg = st.config.read().await;
        let Some(screen) = cfg.raw.screens.iter().find(|s| s.id == screen_id) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        let Some(rel) = screen.thumbnail.clone() else {
            return StatusCode::NOT_FOUND.into_response();
        };
        (cfg.project_root.clone(), rel)
    };
    let Ok(abs) = safe_join(&project_root, &thumb_rel) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let Ok(bytes) = tokio::fs::read(&abs).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mime = match abs.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "png" => "image/png",
        "webp" => "image/webp",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, HeaderValue::from_static(mime))
        .header(header::CACHE_CONTROL, HeaderValue::from_static("max-age=30"))
        .body(Body::from(bytes))
        .unwrap()
}

#[derive(Deserialize)]
struct AddScreenBody {
    path: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    group: String,
    #[serde(default)]
    target: String,
    #[serde(default)]
    persist: bool,
    #[serde(default)]
    launch_args: Vec<String>,
}

async fn add_screen_handler(
    State(st): State<AppState>,
    Json(body): Json<AddScreenBody>,
) -> impl IntoResponse {
    if body.path.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Route path cannot be empty" })),
        );
    }
    let mut cfg = st.config.write().await;
    let screen = ScreenConfig {
        id: String::new(),
        group: body.group.trim().to_string(),
        title: body.title.trim().to_string(),
        target: body.target.trim().to_string(),
        path: body.path.trim().to_string(),
        description: None,
        thumbnail: None,
        files: Vec::new(),
        checklist: Vec::new(),
        viewport: None,
        launch_args: body.launch_args,
    };
    match cfg.add_screen(screen, body.persist) {
        Ok(added) => {
            let screen_view = build_screen_view(&cfg, &st.proxy_ports, &added);
            let _ = st.events_tx.send(StudioPushEvent::SyncState);
            (
                StatusCode::CREATED,
                Json(json!({
                    "screen": screen_view,
                    "is_ephemeral": cfg.is_ephemeral,
                })),
            )
        }
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        ),
    }
}

async fn delete_screen_handler(
    State(st): State<AppState>,
    Path(screen_id): Path<String>,
) -> impl IntoResponse {
    let mut cfg = st.config.write().await;
    match cfg.remove_screen(&screen_id, false) {
        Ok(true) => {
            let _ = st.events_tx.send(StudioPushEvent::SyncState);
            (StatusCode::OK, Json(json!({ "deleted": true })))
        }
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Screen not found" })),
        ),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        ),
    }
}

async fn save_config_handler(State(st): State<AppState>) -> impl IntoResponse {
    let mut cfg = st.config.write().await;
    match cfg.save_all_toml() {
        Ok(()) => {
            let _ = st.events_tx.send(StudioPushEvent::SyncState);
            (
                StatusCode::OK,
                Json(json!({
                    "saved": true,
                    "config_path": cfg.config_path.display().to_string(),
                })),
            )
        }
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        ),
    }
}

#[derive(Deserialize)]
struct ReviewPatch {
    status: Option<ScreenStatus>,
    check_index: Option<usize>,
    checked: Option<bool>,
}

pub async fn update_review_durable(
    st: &AppState,
    screen_id: &str,
    status: Option<ScreenStatus>,
    check_index: Option<usize>,
    checked: Option<bool>,
) -> Result<ScreenReview, (StatusCode, String)> {
    let (state_path, checklist_len) = {
        let cfg = st.config.read().await;
        let Some(screen) = cfg.raw.screens.iter().find(|s| s.id == screen_id) else {
            return Err((
                StatusCode::NOT_FOUND,
                format!("Screen not found: {screen_id}"),
            ));
        };
        (cfg.state_path.clone(), screen.checklist.len())
    };
    if let Some(idx) = check_index
        && idx >= checklist_len
    {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("Checklist index {idx} out of range (screen has {checklist_len} items)"),
        ));
    }

    let mut guard = st.state.write().await;
    let prev = guard.reviews.get(screen_id).cloned();
    let entry = guard.reviews.entry(screen_id.to_string()).or_default();
    if let Some(s) = status {
        entry.status = s;
    }
    if let (Some(idx), Some(val)) = (check_index, checked) {
        entry.checks.insert(idx, val);
    }
    entry.updated_at = Some(Utc::now());
    let cloned = entry.clone();
    if let Err(err) = guard.save(&state_path) {
        if let Some(old) = prev {
            guard.reviews.insert(screen_id.to_string(), old);
        } else {
            guard.reviews.remove(screen_id);
        }
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to persist review update: {err}"),
        ));
    }
    Ok(cloned)
}

async fn update_review_handler(
    State(st): State<AppState>,
    Path(screen_id): Path<String>,
    Json(body): Json<ReviewPatch>,
) -> impl IntoResponse {
    match update_review_durable(&st, &screen_id, body.status, body.check_index, body.checked).await {
        Ok(cloned) => (StatusCode::OK, Json(json!({ "review": cloned }))),
        Err((status, msg)) => (status, Json(json!({ "error": msg }))),
    }
}

#[derive(Deserialize)]
struct CreatePinBody {
    screen_id: String,
    note: String,
    x: Option<f64>,
    y: Option<f64>,
    selector: Option<String>,
    element_tag: Option<String>,
    element_text: Option<String>,
    component_stack: Option<String>,
    component_props: Option<String>,
    source_location: Option<String>,
    html_snippet: Option<String>,
    page_url: Option<String>,
    viewport: Option<String>,
    #[serde(default)]
    breadcrumbs: Vec<String>,
    #[serde(default)]
    failed_requests: Vec<String>,
}

async fn create_pin_handler(
    State(st): State<AppState>,
    Json(body): Json<CreatePinBody>,
) -> impl IntoResponse {
    if body.note.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Note cannot be empty" })),
        );
    }
    let state_path = {
        let cfg = st.config.read().await;
        if !cfg.raw.screens.iter().any(|s| s.id == body.screen_id) {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": format!("Screen not found: {}", body.screen_id) })),
            );
        }
        cfg.state_path.clone()
    };
    let pin = SekansState::new_pin(NewPinInput {
        screen_id: body.screen_id.clone(),
        note: body.note,
        x: body.x,
        y: body.y,
        selector: body.selector,
        element_tag: body.element_tag,
        element_text: body.element_text,
        component_stack: body.component_stack,
        component_props: body.component_props,
        source_location: body.source_location,
        html_snippet: body.html_snippet,
        page_url: body.page_url,
        viewport: body.viewport,
        breadcrumbs: body.breadcrumbs,
        failed_requests: body.failed_requests,
    });
    let mut guard = st.state.write().await;
    let prev_review = guard.reviews.get(&body.screen_id).cloned();
    guard.pins.push(pin.clone());
    let review = guard.reviews.entry(body.screen_id.clone()).or_default();
    if review.status == ScreenStatus::Pending {
        review.status = ScreenStatus::Flagged;
        review.updated_at = Some(Utc::now());
    }
    if let Err(err) = guard.save(&state_path) {
        guard.pins.pop();
        if let Some(old) = prev_review {
            guard.reviews.insert(body.screen_id, old);
        } else {
            guard.reviews.remove(&body.screen_id);
        }
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        );
    }
    (StatusCode::CREATED, Json(json!({ "pin": pin })))
}

#[derive(Deserialize)]
struct UpdatePinBody {
    note: Option<String>,
    resolved: Option<bool>,
}

pub async fn update_pin_durable(
    st: &AppState,
    id: &str,
    note: Option<String>,
    resolved: Option<bool>,
) -> Result<Pin, (StatusCode, String)> {
    let state_path = st.config.read().await.state_path.clone();
    let mut guard = st.state.write().await;
    let Some(idx) = guard.pins.iter().position(|p| p.id == id) else {
        return Err((StatusCode::NOT_FOUND, format!("Pin not found: {id}")));
    };
    let prev = guard.pins[idx].clone();
    if let Some(note) = note {
        guard.pins[idx].note = redact_text(note.trim());
    }
    if let Some(resolved) = resolved {
        guard.pins[idx].resolved = resolved;
    }
    let updated = guard.pins[idx].clone();
    if let Err(err) = guard.save(&state_path) {
        guard.pins[idx] = prev;
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to persist pin update: {err}"),
        ));
    }
    Ok(updated)
}

async fn update_pin_handler(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdatePinBody>,
) -> impl IntoResponse {
    match update_pin_durable(&st, &id, body.note, body.resolved).await {
        Ok(updated) => (StatusCode::OK, Json(json!({ "pin": updated }))),
        Err((status, msg)) => (status, Json(json!({ "error": msg }))),
    }
}

async fn delete_pin_handler(
    State(st): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let state_path = st.config.read().await.state_path.clone();
    let mut guard = st.state.write().await;
    let Some(idx) = guard.pins.iter().position(|p| p.id == id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Pin not found" })),
        );
    };
    let removed = guard.pins.remove(idx);
    if let Err(err) = guard.save(&state_path) {
        guard.pins.insert(idx, removed);
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("Failed to persist pin deletion: {err}") })),
        );
    }
    (StatusCode::OK, Json(json!({ "deleted": true })))
}

async fn export_pin_forgejo_handler(
    State(st): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let cfg_snapshot = st.config.read().await.clone();
    let Some(fg) = cfg_snapshot.raw.forgejo.clone() else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "[forgejo] is not configured in sekans.toml." })),
        );
    };
    let fp = fingerprint_forgejo(&fg);
    let trusted =
        st.cli_trusted || is_scope_trusted(&cfg_snapshot.project_root, TrustScope::Forgejo, &fp);
    if !trusted {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": format!(
                    "Forgejo export to `{}` ({}) is not locally trusted yet. Approve it in Studio (Agent tab) or launch Sekans with --trust.",
                    fg.base_url, fg.repo
                )
            })),
        );
    }
    let Some(token) = cfg_snapshot.forgejo_token() else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": format!("Missing `{}` environment variable.", fg.token_env) })),
        );
    };
    let (pin, screen) = {
        let guard = st.state.read().await;
        let Some(p) = guard.pins.iter().find(|p| p.id == id).cloned() else {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": "Pin not found" })),
            );
        };
        let Some(s) = cfg_snapshot
            .raw
            .screens
            .iter()
            .find(|s| s.id == p.screen_id)
            .cloned()
        else {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": "Screen not found" })),
            );
        };
        (p, s)
    };

    match create_issue_for_pin(&st.http, &fg, &token, &screen, &pin).await {
        Ok(created) => {
            let clean_issue_url = sanitize_url(&created.html_url);
            let mut guard = st.state.write().await;
            if let Some(p) = guard.pins.iter_mut().find(|p| p.id == id) {
                p.forgejo_issue_number = Some(created.number);
                p.forgejo_issue_url = (!clean_issue_url.is_empty()).then(|| clean_issue_url.clone());
            }
            let warning = guard
                .save(&cfg_snapshot.state_path)
                .err()
                .map(|e| format!("Issue created, but failed to persist local state: {e}"));
            let _ = st.events_tx.send(StudioPushEvent::SyncState);
            (
                StatusCode::CREATED,
                Json(json!({
                    "number": created.number,
                    "url": clean_issue_url,
                    "warning": warning,
                })),
            )
        }
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": err.to_string() })),
        ),
    }
}

async fn studio_events_handler(
    State(st): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = st.events_tx.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(ev) => {
            let data = serde_json::to_string(&ev).unwrap_or_else(|_| "{}".to_string());
            Some(Ok::<Event, Infallible>(Event::default().data(data)))
        }
        Err(_) => None,
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

pub fn normalize_runtime_error(mut entry: RuntimeErrorEntry) -> RuntimeErrorEntry {
    entry.kind = truncate_chars(&entry.kind, 32);
    entry.message = redact_text(&entry.message).chars().take(600).collect();
    entry.source = entry
        .source
        .map(|s| sanitize_url(&s).chars().take(260).collect());
    entry.screen_id = entry.screen_id.map(|s| truncate_chars(&s, 128));
    if entry.timestamp.is_none() {
        entry.timestamp = Some(Utc::now().to_rfc3339());
    }
    entry
}

async fn ingest_error(st: &AppState, entry: RuntimeErrorEntry) {
    let entry = normalize_runtime_error(entry);
    let mut errs = st.runtime_errors.write().await;
    errs.push(entry);
    if errs.len() > 100 {
        let drop_n = errs.len() - 100;
        errs.drain(0..drop_n);
    }
}

async fn ingest_network(st: &AppState, mut entry: NetworkEntry) {
    let allow_body = st.config.read().await.raw.project.capture_response_body;
    entry.kind = truncate_chars(&entry.kind, 24);
    entry.method = truncate_chars(&entry.method, 16);
    entry.url = sanitize_url(&entry.url).chars().take(512).collect();
    entry.page_url = entry
        .page_url
        .map(|u| sanitize_url(&u).chars().take(260).collect());
    entry.screen_id = entry.screen_id.map(|s| truncate_chars(&s, 128));
    entry.error_body = if allow_body {
        entry
            .error_body
            .map(|b| {
                let was_truncated = entry.error_body_truncated || b.len() >= 512;
                crate::agent::redact_text_truncated(&b, was_truncated)
                    .chars()
                    .take(400)
                    .collect()
            })
            .filter(|s: &String| !s.is_empty())
    } else {
        None
    };
    if entry.timestamp.is_none() {
        entry.timestamp = Some(Utc::now().to_rfc3339());
    }
    let mut net = st.network_log.write().await;
    net.push(entry);
    if net.len() > 150 {
        let drop_n = net.len() - 150;
        net.drain(0..drop_n);
    }
}

async fn ingest_breadcrumb(st: &AppState, mut entry: BreadcrumbEntry) {
    entry.kind = truncate_chars(&entry.kind, 32);
    entry.label = redact_text(&entry.label).chars().take(240).collect();
    entry.url = entry
        .url
        .map(|u| sanitize_url(&u).chars().take(260).collect());
    entry.screen_id = entry.screen_id.map(|s| truncate_chars(&s, 128));
    if entry.timestamp.is_none() {
        entry.timestamp = Some(Utc::now().to_rfc3339());
    }
    let mut crumbs = st.breadcrumbs.write().await;
    crumbs.push(entry);
    if crumbs.len() > 60 {
        let drop_n = crumbs.len() - 60;
        crumbs.drain(0..drop_n);
    }
}

async fn record_error_handler(
    State(st): State<AppState>,
    Json(body): Json<RuntimeErrorEntry>,
) -> impl IntoResponse {
    ingest_error(&st, body).await;
    StatusCode::NO_CONTENT
}

async fn record_network_handler(
    State(st): State<AppState>,
    Json(body): Json<NetworkEntry>,
) -> impl IntoResponse {
    ingest_network(&st, body).await;
    StatusCode::NO_CONTENT
}

async fn record_breadcrumb_handler(
    State(st): State<AppState>,
    Json(body): Json<BreadcrumbEntry>,
) -> impl IntoResponse {
    ingest_breadcrumb(&st, body).await;
    StatusCode::NO_CONTENT
}

#[derive(Deserialize, Default)]
struct ClearTelemetryQuery {
    screen_id: Option<String>,
}

async fn clear_telemetry_handler(
    State(st): State<AppState>,
    Query(q): Query<ClearTelemetryQuery>,
) -> impl IntoResponse {
    if let Some(sid) = q.screen_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        st.runtime_errors
            .write()
            .await
            .retain(|e| e.screen_id.as_deref() != Some(sid));
        st.network_log
            .write()
            .await
            .retain(|n| n.screen_id.as_deref() != Some(sid));
        st.breadcrumbs
            .write()
            .await
            .retain(|b| b.screen_id.as_deref() != Some(sid));
    } else {
        st.runtime_errors.write().await.clear();
        st.network_log.write().await.clear();
        st.breadcrumbs.write().await.clear();
    }
    StatusCode::NO_CONTENT
}

#[derive(Deserialize)]
struct ScreenAgentBody {
    screen_id: String,
    #[serde(default)]
    prompt: String,
    #[serde(default)]
    pin_ids: Vec<String>,
    #[serde(default)]
    include_open_pins: bool,
    #[serde(default)]
    console_errors: Vec<String>,
}

struct PreparedAgentTask {
    cfg: ResolvedConfig,
    screen: ScreenConfig,
    pins: Vec<Pin>,
    formatted_prompt: String,
    user_prompt: String,
    title: String,
    mcp_url: String,
}

async fn prepare_agent_task(
    st: &AppState,
    body: &ScreenAgentBody,
) -> Result<PreparedAgentTask, (StatusCode, Json<Value>)> {
    let cfg = st.config.read().await.clone();
    let Some(screen) = cfg
        .raw
        .screens
        .iter()
        .find(|s| s.id == body.screen_id)
        .cloned()
    else {
        return Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "Screen not found" })),
        ));
    };

    let pins: Vec<Pin> = {
        let guard = st.state.read().await;
        if !body.pin_ids.is_empty() {
            let mut matched = Vec::with_capacity(body.pin_ids.len());
            for pid in &body.pin_ids {
                let Some(pin) = guard.pins.iter().find(|p| &p.id == pid) else {
                    return Err((
                        StatusCode::BAD_REQUEST,
                        Json(json!({ "error": format!("Pin not found: {pid}") })),
                    ));
                };
                if pin.screen_id != screen.id {
                    return Err((
                        StatusCode::BAD_REQUEST,
                        Json(json!({
                            "error": format!(
                                "Pin `{pid}` belongs to screen `{}`, not `{}`",
                                pin.screen_id, screen.id
                            )
                        })),
                    ));
                }
                matched.push(pin.clone());
            }
            matched
        } else if body.include_open_pins {
            guard
                .pins
                .iter()
                .filter(|p| p.screen_id == screen.id && !p.resolved)
                .cloned()
                .collect()
        } else {
            Vec::new()
        }
    };

    let target_kind = cfg
        .raw
        .targets
        .get(&screen.target)
        .map(|t| t.kind)
        .unwrap_or(TargetKind::Web);
    let mcp_url = format!("http://127.0.0.1:{}/mcp", st.studio_port);
    let recent_errors: Vec<String> = body
        .console_errors
        .iter()
        .rev()
        .take(10)
        .rev()
        .cloned()
        .collect();
    let pin_refs: Vec<&Pin> = pins.iter().collect();
    let user_prompt = body.prompt.trim().to_string();
    let formatted_prompt = format_agent_prompt(
        &cfg.raw.project.name,
        &screen,
        target_kind,
        &mcp_url,
        &user_prompt,
        &pin_refs,
        &recent_errors,
    );
    let title = format!("Sekans · {}", screen.title);

    Ok(PreparedAgentTask {
        cfg,
        screen,
        pins,
        formatted_prompt,
        user_prompt,
        title,
        mcp_url,
    })
}

async fn format_screen_prompt_handler(
    State(st): State<AppState>,
    Json(body): Json<ScreenAgentBody>,
) -> impl IntoResponse {
    let task = match prepare_agent_task(&st, &body).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    (
        StatusCode::OK,
        Json(json!({
            "prompt": task.formatted_prompt,
            "pin_count": task.pins.len(),
        })),
    )
}

async fn dispatch_agent_handler(
    State(st): State<AppState>,
    Json(body): Json<ScreenAgentBody>,
) -> impl IntoResponse {
    let task = match prepare_agent_task(&st, &body).await {
        Ok(v) => v,
        Err(resp) => return resp,
    };

    let resolved = ResolvedDispatch::resolve(
        task.cfg.raw.agent.as_ref(),
        &task.cfg.project_root,
        st.cli_trusted,
    );
    let dispatch_req = AgentDispatchRequest {
        title: task.title.clone(),
        prompt: task.formatted_prompt.clone(),
        project_root: task.cfg.project_root.clone(),
        mcp_url: task.mcp_url.clone(),
        screen_id: task.screen.id.clone(),
        screen_path: task.screen.path.clone(),
    };

    match resolved.dispatch(&dispatch_req).await {
        Ok(mut dispatched) => {
            let clean_link = dispatched
                .link
                .as_deref()
                .map(sanitize_url)
                .filter(|u| !u.is_empty());
            dispatched.link = clean_link.clone();
            let mut guard = st.state.write().await;
            for p in guard.pins.iter_mut() {
                if task.pins.iter().any(|x| x.id == p.id) {
                    p.agent_task_id = Some(dispatched.task_id.clone());
                    p.agent_task_link = clean_link.clone();
                }
            }
            let summary_prompt = if !task.user_prompt.is_empty() {
                redact_text(&task.user_prompt)
            } else if let Some(first) = task.pins.first() {
                first.note.clone()
            } else {
                task.title.clone()
            };
            guard.agent_dispatches.push(AgentDispatchRecord {
                id: Uuid::new_v4().to_string(),
                screen_id: task.screen.id.clone(),
                task_id: dispatched.task_id.clone(),
                link: clean_link.clone(),
                title: task.title.clone(),
                prompt: summary_prompt,
                pin_count: task.pins.len(),
                adapter: Some(dispatched.adapter.clone()),
                created_at: Utc::now(),
            });
            let warning = guard
                .save(&task.cfg.state_path)
                .err()
                .map(|e| format!("Task dispatched, but failed to persist local history: {e}"));
            let _ = st.events_tx.send(StudioPushEvent::SyncState);
            (
                StatusCode::CREATED,
                Json(json!({ "task": dispatched, "warning": warning })),
            )
        }
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": err.to_string(), "prompt": task.formatted_prompt })),
        ),
    }
}

#[derive(Deserialize)]
struct TrustUpdateBody {
    scope: String,
    approve: bool,
    #[serde(default)]
    fingerprint: Option<String>,
}

async fn update_trust_handler(
    State(st): State<AppState>,
    Json(body): Json<TrustUpdateBody>,
) -> impl IntoResponse {
    let cfg = st.config.read().await.clone();
    let (scope, fingerprint, summary) = match body.scope.as_str() {
        "agent_command" => {
            let Some(agent_cfg) = cfg.raw.agent.as_ref().filter(|a| !a.command.is_empty()) else {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "No [agent] command configured in sekans.toml" })),
                );
            };
            (
                TrustScope::AgentCommand,
                crate::agent::fingerprint_agent_command(&agent_cfg.command),
                agent_cfg.command.join(" "),
            )
        }
        "forgejo" => {
            let Some(fg) = cfg.raw.forgejo.as_ref() else {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "No [forgejo] integration configured in sekans.toml" })),
                );
            };
            (
                TrustScope::Forgejo,
                fingerprint_forgejo(fg),
                format!("{} ({})", fg.base_url, fg.repo),
            )
        }
        other => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": format!("Unknown trust scope: {other}") })),
            );
        }
    };

    if body.approve {
        let Some(ref provided) = body.fingerprint else {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "Missing fingerprint for trust approval" })),
            );
        };
        if provided != &fingerprint {
            return (
                StatusCode::CONFLICT,
                Json(json!({
                    "error": "Configuration fingerprint changed since Studio loaded. Refresh and review the updated command/destination before approving."
                })),
            );
        }
    }

    let res = if body.approve {
        approve_scope_trust(&cfg.project_root, scope, &fingerprint, &summary)
    } else {
        revoke_scope_trust(&cfg.project_root, scope)
    };
    match res {
        Ok(()) => {
            let _ = st.events_tx.send(StudioPushEvent::SyncState);
            (
                StatusCode::OK,
                Json(json!({ "ok": true, "scope": body.scope, "trusted": body.approve })),
            )
        }
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        ),
    }
}

// ============================= NATIVE iOS HTTP & WS ROUTES =============================

pub async fn resolve_target_udid(
    st: &AppState,
    target_name: &str,
    query_udid: Option<&str>,
) -> Option<String> {
    if let Some(u) = query_udid.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(u.to_string());
    }
    if let Some(active) = st.ios_bridge.get_active_udid(target_name).await {
        return Some(active);
    }
    let configured = {
        let cfg = st.config.read().await;
        cfg.raw
            .targets
            .get(target_name)
            .and_then(|t| t.udid.clone())
    };
    ios::resolve_udid(configured.as_deref(), None).await
}

async fn ios_devices_handler(State(st): State<AppState>) -> impl IntoResponse {
    let devices = ios::list_devices().await;
    let connected_clients = st.ios_bridge.connected_clients().await;
    Json(json!({
        "devices": devices,
        "axe_available": ios::is_axe_available(),
        "xcrun_available": ios::is_xcrun_available(),
        "connected_clients": connected_clients,
    }))
}

fn truncate_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

fn sanitize_source_entry(mut entry: SekansKitSourceEntry) -> SekansKitSourceEntry {
    entry.view_name = truncate_chars(&redact_text(&entry.view_name), 128);
    entry.file = truncate_chars(&redact_text(&entry.file), 256);
    let mut pairs: Vec<(String, String)> = entry.props.into_iter().collect();
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = HashMap::with_capacity(pairs.len().min(16));
    let mut next_suffix: HashMap<String, usize> = HashMap::new();
    for (k, v) in pairs.into_iter().take(16) {
        let base_key = truncate_chars(&redact_text(&k), 64);
        let safe_key = if out.contains_key(&base_key) {
            let counter = next_suffix.entry(base_key.clone()).or_insert(2);
            loop {
                let suffix = format!(" [{}]", *counter);
                let max_base = 64usize.saturating_sub(suffix.chars().count());
                let cand = format!("{}{}", truncate_chars(&base_key, max_base), suffix);
                *counter += 1;
                if !out.contains_key(&cand) {
                    break cand;
                }
            }
        } else {
            base_key
        };
        let safe_val = if crate::agent::is_sensitive_field_key(&k) {
            "[REDACTED]".to_string()
        } else {
            truncate_chars(&redact_text(&v), 128)
        };
        out.insert(safe_key, safe_val);
    }
    entry.props = out;
    entry
}

async fn ios_bridge_ws_handler(
    headers: HeaderMap,
    ws: WebSocketUpgrade,
    State(st): State<AppState>,
) -> Response {
    // Native SekansKit connects without a browser Origin header. If an Origin header is present,
    // reject anything other than Studio itself to prevent cross-origin WebSocket hijacking.
    if let Some(origin) = headers.get(header::ORIGIN) {
        let allowed = origin
            .to_str()
            .is_ok_and(|o| is_allowed_studio_origin(o, st.studio_port));
        if !allowed {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "Forbidden WebSocket Origin" })),
            )
                .into_response();
        }
    }
    ws.max_message_size(256 * 1024)
        .on_upgrade(move |socket| handle_sekans_kit_ws(socket, st))
}

async fn handle_sekans_kit_ws(socket: WebSocket, st: AppState) {
    let client_id = Uuid::new_v4().to_string();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    st.ios_bridge.register_client(client_id.clone(), tx.clone()).await;
    let _ = st.events_tx.send(StudioPushEvent::SyncState);

    let (mut ws_tx, mut ws_rx) = futures_util::StreamExt::split(socket);

    let send_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if ws_tx.send(WsMessage::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    let mut client_bundle_id: Option<String> = None;

    while let Some(Ok(frame)) = ws_rx.next().await {
        match frame {
            WsMessage::Text(text) => {
                let Ok(val) = serde_json::from_str::<Value>(&text) else {
                    continue;
                };
                let msg_type = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
                match msg_type {
                    "hello" => {
                        let bundle_id = val
                            .get("bundle_id")
                            .and_then(|v| v.as_str())
                            .map(|s| truncate_chars(s, 255));
                        let device_name = val
                            .get("device_name")
                            .and_then(|v| v.as_str())
                            .map(|s| truncate_chars(s, 128));
                        let routes: Vec<String> = val
                            .get("routes")
                            .and_then(|v| v.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .take(200)
                                    .filter_map(|v| {
                                        v.as_str().map(|s| truncate_chars(&sanitize_url(s), 256))
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        client_bundle_id = bundle_id.clone();
                        st.ios_bridge
                            .update_hello(&client_id, bundle_id, device_name, routes)
                            .await;
                        let _ = st.events_tx.send(StudioPushEvent::SyncState);
                    }
                    "route_changed" => {
                        let path = truncate_chars(
                            &sanitize_url(val.get("path").and_then(|v| v.as_str()).unwrap_or("/")),
                            512,
                        );
                        let screen_id = val
                            .get("screen_id")
                            .and_then(|v| v.as_str())
                            .map(|s| truncate_chars(s, 128));
                        let target_name = {
                            let cfg = st.config.read().await;
                            cfg.raw
                                .targets
                                .iter()
                                .find(|(_, t)| {
                                    t.kind == TargetKind::Ios
                                        && client_bundle_id.is_some()
                                        && t.bundle_id == client_bundle_id
                                })
                                .or_else(|| {
                                    cfg.raw
                                        .targets
                                        .iter()
                                        .find(|(_, t)| t.kind == TargetKind::Ios)
                                })
                                .map(|(k, _)| k.clone())
                                .unwrap_or_else(|| "ios".to_string())
                        };
                        let _ = st.events_tx.send(StudioPushEvent::IosRouteChanged {
                            target: target_name,
                            path,
                            screen_id,
                        });
                    }
                    "source_map" => {
                        let mut entries: HashMap<String, SekansKitSourceEntry> = HashMap::new();
                        if let Some(map_val) = val.get("entries")
                            && let Ok(parsed) = serde_json::from_value::<
                                HashMap<String, SekansKitSourceEntry>,
                            >(map_val.clone())
                        {
                            for (k, v) in parsed.into_iter().take(256) {
                                entries.insert(truncate_chars(&k, 160), sanitize_source_entry(v));
                            }
                        } else if let Some(id) = val.get("id").and_then(|v| v.as_str())
                            && let Ok(entry) =
                                serde_json::from_value::<SekansKitSourceEntry>(val.clone())
                        {
                            entries.insert(truncate_chars(id, 160), sanitize_source_entry(entry));
                        }
                        if !entries.is_empty() {
                            st.ios_bridge.upsert_source_entries(entries).await;
                        }
                    }
                    "network" => {
                        let status = val.get("status").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
                        let ok = val
                            .get("ok")
                            .and_then(|v| v.as_bool())
                            .unwrap_or((200..400).contains(&status));
                        let entry = NetworkEntry {
                            kind: "urlsession".to_string(),
                            method: val
                                .get("method")
                                .and_then(|v| v.as_str())
                                .unwrap_or("GET")
                                .to_string(),
                            url: val
                                .get("url")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string(),
                            status,
                            ok,
                            duration_ms: val
                                .get("duration_ms")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0),
                            error_body: val
                                .get("error_body")
                                .and_then(|v| v.as_str())
                                .map(ToString::to_string),
                            error_body_truncated: val
                                .get("error_body_truncated")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false),
                            page_url: val
                                .get("page_url")
                                .and_then(|v| v.as_str())
                                .map(ToString::to_string),
                            screen_id: val
                                .get("screen_id")
                                .and_then(|v| v.as_str())
                                .map(ToString::to_string),
                            timestamp: None,
                        };
                        ingest_network(&st, entry).await;
                        let _ = st.events_tx.send(StudioPushEvent::TelemetryUpdated);
                    }
                    "error" => {
                        let message = val
                            .get("message")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim();
                        if !message.is_empty() {
                            let entry = RuntimeErrorEntry {
                                kind: val
                                    .get("kind")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("ios_error")
                                    .to_string(),
                                message: message.to_string(),
                                source: val
                                    .get("source")
                                    .and_then(|v| v.as_str())
                                    .map(ToString::to_string),
                                screen_id: val
                                    .get("screen_id")
                                    .and_then(|v| v.as_str())
                                    .map(ToString::to_string),
                                timestamp: None,
                            };
                            ingest_error(&st, entry).await;
                            let _ = st.events_tx.send(StudioPushEvent::TelemetryUpdated);
                        }
                    }
                    "breadcrumb" => {
                        let label = val
                            .get("label")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim();
                        if !label.is_empty() {
                            let entry = BreadcrumbEntry {
                                kind: val
                                    .get("kind")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("ios")
                                    .to_string(),
                                label: label.to_string(),
                                url: val
                                    .get("url")
                                    .and_then(|v| v.as_str())
                                    .map(ToString::to_string),
                                screen_id: val
                                    .get("screen_id")
                                    .and_then(|v| v.as_str())
                                    .map(ToString::to_string),
                                timestamp: None,
                            };
                            ingest_breadcrumb(&st, entry).await;
                            let _ = st.events_tx.send(StudioPushEvent::TelemetryUpdated);
                        }
                    }
                    "ping" => {
                        let _ = tx.send(r#"{"type":"pong"}"#.to_string());
                    }
                    _ => {}
                }
            }
            WsMessage::Close(_) => break,
            _ => {}
        }
    }

    send_task.abort();
    st.ios_bridge.unregister_client(&client_id).await;
    let _ = st.events_tx.send(StudioPushEvent::SyncState);
}

#[derive(Deserialize)]
struct IosStreamQuery {
    #[serde(default = "default_stream_fps")]
    fps: u8,
    #[serde(default = "default_stream_quality")]
    quality: u8,
    #[serde(default = "default_stream_scale")]
    scale: f32,
    udid: Option<String>,
}

fn default_stream_fps() -> u8 {
    20
}
fn default_stream_quality() -> u8 {
    75
}
fn default_stream_scale() -> f32 {
    0.5
}

async fn ios_stream_handler(
    State(st): State<AppState>,
    Path(target): Path<String>,
    Query(q): Query<IosStreamQuery>,
) -> Response {
    let Some(udid) = resolve_target_udid(&st, &target, q.udid.as_deref()).await else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "No booted iOS Simulator or device found." })),
        )
            .into_response();
    };

    match ios::spawn_mjpeg_stream(&udid, q.fps, q.quality, q.scale).await {
        Ok(stream) => {
            let content_type =
                format!("multipart/x-mixed-replace; boundary={MJPEG_BOUNDARY}");
            Response::builder()
                .status(StatusCode::OK)
                .header(
                    header::CONTENT_TYPE,
                    HeaderValue::from_str(&content_type).unwrap(),
                )
                .header(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))
                .body(Body::from_stream(stream))
                .unwrap()
        }
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn ios_display_handler(
    State(st): State<AppState>,
    Path(target): Path<String>,
) -> impl IntoResponse {
    let target_cfg = {
        let cfg = st.config.read().await;
        cfg.raw.targets.get(&target).cloned()
    };
    let udid = resolve_target_udid(&st, &target, None).await;
    let display = match udid.as_deref() {
        Some(u) => ios::get_display_info(u).await,
        None => ios::DisplayInfo::default(),
    };
    let kit_connected = st
        .ios_bridge
        .is_connected_for(target_cfg.as_ref().and_then(|t| t.bundle_id.as_deref()))
        .await;
    Json(json!({
        "target": target,
        "udid": udid,
        "width": display.width,
        "height": display.height,
        "sekans_kit_connected": kit_connected,
        "axe_available": ios::is_axe_available(),
    }))
}

#[derive(Deserialize)]
struct SetDeviceBody {
    udid: String,
}

async fn ios_set_device_handler(
    State(st): State<AppState>,
    Path(target): Path<String>,
    Json(body): Json<SetDeviceBody>,
) -> impl IntoResponse {
    let udid = match ios::validate_udid(&body.udid) {
        Ok(u) => u.to_string(),
        Err(err) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": err.to_string() })),
            );
        }
    };
    st.ios_bridge.set_active_udid(&target, udid.clone()).await;

    // Restart per-target simctl log watcher on the newly selected simulator
    let bundle_id = {
        let cfg = st.config.read().await;
        cfg.raw
            .targets
            .get(&target)
            .and_then(|t| t.bundle_id.clone())
    };
    if let Some(bid) = bundle_id {
        st.ios_bridge
            .restart_log_watcher(
                &target,
                udid.clone(),
                bid,
                Arc::clone(&st.runtime_errors),
                st.events_tx.clone(),
            )
            .await;
    }

    let _ = st.events_tx.send(StudioPushEvent::SyncState);
    (StatusCode::OK, Json(json!({ "ok": true, "udid": udid })))
}

#[derive(Deserialize)]
struct IosTreeQuery {
    x: Option<f64>,
    y: Option<f64>,
    udid: Option<String>,
}

async fn ios_tree_handler(
    State(st): State<AppState>,
    Path(target): Path<String>,
    Query(q): Query<IosTreeQuery>,
) -> impl IntoResponse {
    let Some(udid) = resolve_target_udid(&st, &target, q.udid.as_deref()).await else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "No active iOS Simulator or device found." })),
        );
    };
    let point = match (q.x, q.y) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    };
    let source_map = st.ios_bridge.source_map_snapshot().await;
    match ios::describe_ui(&udid, point, &source_map).await {
        Ok(nodes) => {
            let hit = point.and_then(|(x, y)| {
                ios::hit_test(&nodes, x, y)
                    .cloned()
                    .or_else(|| nodes.last().cloned())
            });
            (
                StatusCode::OK,
                Json(json!({
                    "udid": udid,
                    "nodes": nodes,
                    "hit": hit,
                })),
            )
        }
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": err.to_string() })),
        ),
    }
}

#[derive(Deserialize, Default)]
struct IosInputQuery {
    screen_id: Option<String>,
}

async fn ios_input_handler(
    State(st): State<AppState>,
    Path(target): Path<String>,
    Query(q): Query<IosInputQuery>,
    Json(action): Json<IosInputAction>,
) -> impl IntoResponse {
    let Some(udid) = resolve_target_udid(&st, &target, None).await else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "No active iOS Simulator or device found." })),
        );
    };
    match ios::send_input(&udid, &action).await {
        Ok(crumb_label) => {
            ingest_breadcrumb(
                &st,
                BreadcrumbEntry {
                    kind: "ios_input".to_string(),
                    label: crumb_label.clone(),
                    url: Some(target.clone()),
                    screen_id: q.screen_id,
                    timestamp: None,
                },
            )
            .await;
            let _ = st.events_tx.send(StudioPushEvent::TelemetryUpdated);
            (
                StatusCode::OK,
                Json(json!({ "ok": true, "breadcrumb": crumb_label })),
            )
        }
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": err.to_string() })),
        ),
    }
}

#[derive(Deserialize)]
struct IosNavigateBody {
    screen_id: Option<String>,
    path: Option<String>,
    #[serde(default)]
    relaunch: bool,
}

async fn ios_navigate_handler(
    State(st): State<AppState>,
    Path(target): Path<String>,
    Json(body): Json<IosNavigateBody>,
) -> impl IntoResponse {
    let (target_cfg, matched_screen) = {
        let cfg = st.config.read().await;
        let Some(t) = cfg.raw.targets.get(&target).cloned() else {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": format!("Target not found: {target}") })),
            );
        };
        let sc = body
            .screen_id
            .as_deref()
            .and_then(|sid| cfg.raw.screens.iter().find(|s| s.id == sid).cloned());
        (t, sc)
    };

    let udid = resolve_target_udid(&st, &target, None).await;

    if body.relaunch {
        if st
            .ios_bridge
            .send_to_client(target_cfg.bundle_id.as_deref(), &json!({ "type": "reload" }))
            .await
        {
            return (
                StatusCode::OK,
                Json(json!({ "ok": true, "via": "sekans_kit_reload" })),
            );
        }
        let Some(u) = udid.as_deref() else {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "error": "No active iOS Simulator or device found." })),
            );
        };
        let Some(bid) = target_cfg.bundle_id.as_deref() else {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "bundle_id must be configured to relaunch the app." })),
            );
        };
        let args = matched_screen
            .as_ref()
            .map(|s| s.launch_args.clone())
            .unwrap_or_default();
        return match ios::relaunch_app(u, bid, &args).await {
            Ok(()) => (
                StatusCode::OK,
                Json(json!({ "ok": true, "via": "simctl_relaunch" })),
            ),
            Err(err) => (
                StatusCode::BAD_GATEWAY,
                Json(json!({ "error": err.to_string() })),
            ),
        };
    }

    let screen = matched_screen.unwrap_or_else(|| ScreenConfig {
        id: body.screen_id.clone().unwrap_or_else(|| "custom".to_string()),
        group: "General".to_string(),
        title: "Screen".to_string(),
        target: target.clone(),
        path: body.path.clone().unwrap_or_else(|| "/".to_string()),
        description: None,
        thumbnail: None,
        files: Vec::new(),
        checklist: Vec::new(),
        viewport: Some("mobile".to_string()),
        launch_args: Vec::new(),
    });

    match ios::navigate_screen(&target_cfg, udid.as_deref(), &screen, &st.ios_bridge).await {
        Ok(via) => (StatusCode::OK, Json(json!({ "ok": true, "via": via }))),
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": err.to_string() })),
        ),
    }
}

async fn ios_get_settings_handler(
    State(st): State<AppState>,
    Path(target): Path<String>,
) -> impl IntoResponse {
    let Some(udid) = resolve_target_udid(&st, &target, None).await else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "No active iOS Simulator or device found." })),
        );
    };
    match ios::get_settings(&udid).await {
        Ok(val) => (StatusCode::OK, Json(json!({ "udid": udid, "settings": val }))),
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": err.to_string() })),
        ),
    }
}

#[derive(Deserialize)]
struct IosSettingsBody {
    appearance: Option<String>,
    text_size: Option<String>,
    status_bar_preset: Option<String>,
}

async fn ios_post_settings_handler(
    State(st): State<AppState>,
    Path(target): Path<String>,
    Json(body): Json<IosSettingsBody>,
) -> impl IntoResponse {
    let Some(udid) = resolve_target_udid(&st, &target, None).await else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "No active iOS Simulator or device found." })),
        );
    };
    match ios::apply_settings(
        &udid,
        body.appearance.as_deref(),
        body.text_size.as_deref(),
        body.status_bar_preset.as_deref(),
    )
    .await
    {
        Ok(val) => (StatusCode::OK, Json(val)),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": err.to_string() })),
        ),
    }
}

#[derive(Deserialize)]
struct IosScreenshotBody {
    screen_id: Option<String>,
}

async fn ios_screenshot_handler(
    State(st): State<AppState>,
    Path(target): Path<String>,
    Json(body): Json<IosScreenshotBody>,
) -> impl IntoResponse {
    let Some(udid) = resolve_target_udid(&st, &target, None).await else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "No active iOS Simulator or device found." })),
        );
    };
    let screen_id = body
        .screen_id
        .as_deref()
        .map(slugify)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("ios-{}", Utc::now().timestamp()));
    let rel_path = format!(".sekans/thumbs/{screen_id}.png");

    let abs_path = {
        let cfg = st.config.read().await;
        match safe_join(&cfg.project_root, &rel_path) {
            Ok(p) => p,
            Err(err) => {
                return (
                    StatusCode::FORBIDDEN,
                    Json(json!({ "error": err.to_string() })),
                );
            }
        }
    };

    if let Err(err) = ios::capture_screenshot(&udid, &abs_path).await {
        return (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": err.to_string() })),
        );
    }

    let mut warning: Option<String> = None;
    if let Some(ref sid) = body.screen_id {
        let mut cfg = st.config.write().await;
        if let Some(sc) = cfg.raw.screens.iter_mut().find(|s| &s.id == sid) {
            sc.thumbnail = Some(rel_path.clone());
            if !cfg.is_ephemeral
                && let Err(err) = cfg.save_toml()
            {
                warning = Some(format!(
                    "Screenshot saved, but failed to update sekans.toml: {err}"
                ));
            }
        }
    }
    let _ = st.events_tx.send(StudioPushEvent::SyncState);

    (
        StatusCode::CREATED,
        Json(json!({
            "ok": true,
            "path": rel_path,
            "thumb_url": body.screen_id.as_deref().map(|sid| format!("/api/thumb/{sid}")),
            "warning": warning,
        })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{IosOverrides, discover_project};
    use futures_util::{SinkExt, StreamExt};
    use tokio::net::TcpListener;
    use tokio_tungstenite::tungstenite::Message as TungMsg;

    #[tokio::test]
    async fn ios_bootstrap_and_sekans_kit_ws_bridge_roundtrip() {
        let dir = std::env::temp_dir().join(format!("sekans-ios-srv-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let overrides = IosOverrides {
            enabled: true,
            udid: Some("SIM-1234-ABCD".into()),
            bundle_id: Some("com.acme.demo".into()),
            scheme: Some("acme".into()),
        };
        let cfg = discover_project(&dir, None, false, Some(&overrides)).unwrap();

        let (events_tx, mut events_rx) = broadcast::channel(32);
        let app_state = AppState {
            config: Arc::new(RwLock::new(cfg)),
            studio_port: 0,
            proxy_ports: HashMap::new(),
            cli_trusted: false,
            state: Arc::new(RwLock::new(SekansState::default())),
            runtime_errors: Arc::new(RwLock::new(Vec::new())),
            network_log: Arc::new(RwLock::new(Vec::new())),
            breadcrumbs: Arc::new(RwLock::new(Vec::new())),
            mcp_client: Arc::new(RwLock::new(None)),
            events_tx,
            http: reqwest::Client::new(),
            ios_bridge: IosBridgeHub::new(),
        };

        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let state_for_check = app_state.clone();
        tokio::spawn(async move {
            let _ = axum::serve(listener, build_router(app_state)).await;
        });

        let client = reqwest::Client::new();

        // 1. Bootstrap reports iOS target metadata
        let boot: Value = client
            .get(format!("http://127.0.0.1:{port}/api/bootstrap"))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(boot["targets"][0]["kind"], "ios");
        assert_eq!(boot["targets"][0]["udid"], "SIM-1234-ABCD");
        assert_eq!(boot["targets"][0]["bundle_id"], "com.acme.demo");
        assert_eq!(boot["targets"][0]["scheme"], "acme");
        assert_eq!(boot["targets"][0]["sekans_kit_connected"], false);

        // 2. Connect SekansKit WebSocket client to /api/ios/bridge
        let (mut ws, _) =
            tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}/api/ios/bridge"))
                .await
                .unwrap();

        // Send hello
        ws.send(TungMsg::Text(
            json!({
                "type": "hello",
                "bundle_id": "com.acme.demo",
                "device_name": "iPhone 16 Pro",
                "routes": ["/", "/checkout"]
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

        // Send source_map
        ws.send(TungMsg::Text(
            json!({
                "type": "source_map",
                "entries": {
                    "pay.btn": {
                        "view_name": "CheckoutButton",
                        "file": "Checkout/CheckoutButton.swift",
                        "line": 28,
                        "props": { "variant": "primary" }
                    }
                }
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

        // Send network + error + route_changed
        ws.send(TungMsg::Text(
            json!({
                "type": "network",
                "method": "POST",
                "url": "https://api.acme.test/pay",
                "status": 502,
                "ok": false,
                "duration_ms": 115,
                "error_body": "Bad Gateway"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

        ws.send(TungMsg::Text(
            json!({
                "type": "error",
                "kind": "ios_error",
                "message": "Decoding failed",
                "source": "OrderService.swift:88"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

        ws.send(TungMsg::Text(
            json!({
                "type": "route_changed",
                "path": "/checkout",
                "screen_id": "checkout"
            })
            .to_string()
            .into(),
        ))
        .await
        .unwrap();

        // Wait briefly for WS processing
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;

        assert!(
            state_for_check
                .ios_bridge
                .is_connected_for(Some("com.acme.demo"))
                .await
        );
        let smap = state_for_check.ios_bridge.source_map_snapshot().await;
        assert_eq!(smap["pay.btn"].view_name, "CheckoutButton");
        assert_eq!(state_for_check.network_log.read().await.len(), 1);
        assert_eq!(state_for_check.runtime_errors.read().await.len(), 1);

        // Drain SSE events to confirm IosRouteChanged was broadcast
        let mut saw_route_change = false;
        while let Ok(ev) = events_rx.try_recv() {
            if let StudioPushEvent::IosRouteChanged { path, .. } = ev
                && path == "/checkout"
            {
                saw_route_change = true;
            }
        }
        assert!(saw_route_change);

        // 3. Server -> SekansKit navigate push via POST /api/ios/ios/navigate
        let nav_res: Value = client
            .post(format!("http://127.0.0.1:{port}/api/ios/ios/navigate"))
            .json(&json!({ "path": "/profile" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(nav_res["via"], "sekans_kit");

        let pushed = ws.next().await.unwrap().unwrap();
        let pushed_json: Value = serde_json::from_str(&pushed.into_text().unwrap()).unwrap();
        assert_eq!(pushed_json["type"], "navigate");
        assert_eq!(pushed_json["path"], "/profile");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cors_and_origin_guards_restrict_privileged_routes_to_studio_only() {
        let mut proxy_ports = HashMap::new();
        proxy_ports.insert("web".to_string(), 7778);
        proxy_ports.insert("admin".to_string(), 7779);

        let origins = allowed_studio_origins(7777);
        let strs: Vec<&str> = origins.iter().map(|h| h.to_str().unwrap()).collect();

        assert!(strs.contains(&"http://127.0.0.1:7777"));
        assert!(strs.contains(&"http://localhost:7777"));
        // Proxy origins MUST NOT receive Studio CORS access
        assert!(!strs.contains(&"http://127.0.0.1:7778"));
        assert!(!strs.contains(&"http://localhost:7778"));
        assert!(!strs.contains(&"*"));
        assert!(!strs.contains(&"https://evil.example"));

        assert!(is_allowed_loopback_host("127.0.0.1:7777", 7777));
        assert!(is_allowed_loopback_host("localhost:7777", 7777));
        assert!(!is_allowed_loopback_host("evil.example:7777", 7777));
        assert!(!is_allowed_loopback_host("127.0.0.1:7778", 7777));

        assert!(is_allowed_studio_origin("http://127.0.0.1:7777", 7777));
        assert!(!is_allowed_studio_origin("http://127.0.0.1:7778", 7777));
        assert!(is_allowed_proxy_origin("http://127.0.0.1:7778", &proxy_ports));
        assert!(!is_allowed_proxy_origin("https://evil.example", &proxy_ports));

        // Studio HTML must disallow third-party framing for privileged controls (e.g. trust approval)
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let resp = rt.block_on(index_handler());
        assert_eq!(
            resp.headers()
                .get(header::X_FRAME_OPTIONS)
                .and_then(|v| v.to_str().ok()),
            Some("DENY")
        );
        assert_eq!(
            resp.headers()
                .get(header::CONTENT_SECURITY_POLICY)
                .and_then(|v| v.to_str().ok()),
            Some("frame-ancestors 'none'")
        );
    }

    #[tokio::test]
    async fn prepare_agent_task_rejects_cross_screen_and_unknown_pins() {
        let dir = std::env::temp_dir().join(format!("sekans-pin-scope-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut cfg = discover_project(&dir, Some("http://127.0.0.1:3000"), false, None).unwrap();
        cfg.add_screen(
            ScreenConfig {
                id: "settings".into(),
                group: "App".into(),
                title: "Settings".into(),
                target: "app".into(),
                path: "/settings".into(),
                description: None,
                thumbnail: None,
                files: vec![],
                checklist: vec!["Check 1".into()],
                viewport: None,
                launch_args: vec![],
            },
            false,
        )
        .unwrap();
        let home_id = cfg.raw.screens[0].id.clone();

        let mut st_data = SekansState::default();
        let pin_settings = SekansState::new_pin(NewPinInput {
            screen_id: "settings".into(),
            note: "Settings typo".into(),
            ..Default::default()
        });
        let settings_pin_id = pin_settings.id.clone();
        st_data.pins.push(pin_settings);

        let (events_tx, _) = broadcast::channel(8);
        let app_state = AppState {
            config: Arc::new(RwLock::new(cfg)),
            studio_port: 7777,
            proxy_ports: HashMap::new(),
            cli_trusted: false,
            state: Arc::new(RwLock::new(st_data)),
            runtime_errors: Arc::new(RwLock::new(Vec::new())),
            network_log: Arc::new(RwLock::new(Vec::new())),
            breadcrumbs: Arc::new(RwLock::new(Vec::new())),
            mcp_client: Arc::new(RwLock::new(None)),
            events_tx,
            http: reqwest::Client::new(),
            ios_bridge: IosBridgeHub::new(),
        };

        // Cross-screen pin ID rejected with 400
        let err = prepare_agent_task(
            &app_state,
            &ScreenAgentBody {
                screen_id: home_id.clone(),
                prompt: String::new(),
                pin_ids: vec![settings_pin_id.clone()],
                include_open_pins: false,
                console_errors: vec![],
            },
        )
        .await;
        assert!(matches!(err, Err((StatusCode::BAD_REQUEST, _))));

        // Matching screen pin ID accepted
        let ok = prepare_agent_task(
            &app_state,
            &ScreenAgentBody {
                screen_id: "settings".into(),
                prompt: "Fix it".into(),
                pin_ids: vec![settings_pin_id],
                include_open_pins: false,
                console_errors: vec![],
            },
        )
        .await;
        assert!(ok.is_ok());

        // Review rejects nonexistent screen and out-of-bounds checklist index
        let bad_screen = update_review_durable(&app_state, "missing", Some(ScreenStatus::Approved), None, None).await;
        assert!(matches!(bad_screen, Err((StatusCode::NOT_FOUND, _))));
        let bad_idx = update_review_durable(&app_state, "settings", None, Some(5), Some(true)).await;
        assert!(matches!(bad_idx, Err((StatusCode::BAD_REQUEST, _))));
        let ok_idx = update_review_durable(&app_state, "settings", Some(ScreenStatus::Approved), Some(0), Some(true)).await;
        assert!(ok_idx.is_ok());

        // Telemetry ingestion strips query/fragment and suppresses error_body unless opt-in
        ingest_network(
            &app_state,
            NetworkEntry {
                kind: "urlsession".into(),
                method: "POST".into(),
                url: "https://user:pass@api.example.com/pay?token=abc#frag".into(),
                status: 500,
                ok: false,
                duration_ms: 42,
                error_body: Some("secret stack trace".into()),
                error_body_truncated: false,
                page_url: Some("/checkout?coupon=vip".into()),
                screen_id: Some("settings".into()),
                timestamp: None,
            },
        )
        .await;
        let logged = app_state.network_log.read().await.clone();
        assert_eq!(logged.len(), 1);
        assert_eq!(logged[0].url, "https://api.example.com/pay");
        assert_eq!(logged[0].page_url.as_deref(), Some("/checkout"));
        assert_eq!(logged[0].error_body, None);

        // When opt-in capture_response_body is enabled, truncated bodies still conceal incomplete URL credentials
        app_state.config.write().await.raw.project.capture_response_body = true;
        ingest_network(
            &app_state,
            NetworkEntry {
                kind: "urlsession".into(),
                method: "POST".into(),
                url: "https://api.example.com/pay".into(),
                status: 500,
                ok: false,
                duration_ms: 50,
                error_body: Some("failed upstream https://bob:PRIVATE".into()),
                error_body_truncated: true,
                page_url: Some("/checkout".into()),
                screen_id: Some("settings".into()),
                timestamp: None,
            },
        )
        .await;
        let logged = app_state.network_log.read().await.clone();
        assert_eq!(logged.len(), 2);
        assert_eq!(
            logged[1].error_body.as_deref(),
            Some("failed upstream https://[REDACTED]")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitize_source_entry_preserves_colliding_sanitized_keys_deterministically() {
        let mut props = HashMap::new();
        props.insert("https://h/p?code=PRIVATE".to_string(), "first".to_string());
        props.insert("https://h/p".to_string(), "second".to_string());
        props.insert("api key".to_string(), "PRIVATE".to_string());
        let entry = SekansKitSourceEntry {
            view_name: "DemoView".into(),
            file: "DemoView.swift".into(),
            line: 10,
            props,
        };
        let sanitized = sanitize_source_entry(entry);
        assert_eq!(sanitized.props.len(), 3);
        assert_eq!(sanitized.props.get("https://h/p").map(String::as_str), Some("second"));
        assert_eq!(sanitized.props.get("https://h/p [2]").map(String::as_str), Some("first"));
        assert_eq!(sanitized.props.get("api key").map(String::as_str), Some("[REDACTED]"));
    }
}
