use crate::agent::sanitize_url;
use crate::config::{TargetKind, safe_join, slugify};
use crate::ios;
use crate::server::{
    AppState, McpClientInfo, StudioPushEvent, resolve_target_udid, update_pin_durable,
    update_review_durable,
};
use crate::state::ScreenStatus;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{Value, json};

pub const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &[
    "2025-11-25",
    "2025-06-18",
    "2025-03-26",
    "2024-11-05",
];
pub const DEFAULT_PROTOCOL_VERSION: &str = "2025-06-18";

#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: Option<String>,
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

fn sanitize_client_meta(raw: Option<&str>, max_chars: usize) -> Option<String> {
    raw.map(|s| {
        s.chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .trim()
            .chars()
            .take(max_chars)
            .collect::<String>()
    })
    .filter(|s| !s.is_empty())
}

pub async fn mcp_http_handler(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<JsonRpcRequest>,
) -> Response {
    if let Some(proto_hdr) = headers.get("mcp-protocol-version") {
        let Ok(proto_str) = proto_hdr.to_str() else {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "Invalid MCP-Protocol-Version header" })),
            )
                .into_response();
        };
        if !SUPPORTED_PROTOCOL_VERSIONS.contains(&proto_str.trim()) {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "error": format!("Unsupported MCP-Protocol-Version: {}", proto_str.trim()),
                    "supported": SUPPORTED_PROTOCOL_VERSIONS,
                })),
            )
                .into_response();
        }
    }

    if req.jsonrpc.as_deref() != Some("2.0") {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "jsonrpc": "2.0",
                "id": req.id.unwrap_or(Value::Null),
                "error": { "code": -32600, "message": "Invalid Request: jsonrpc must be \"2.0\"" }
            })),
        )
            .into_response();
    }

    // Notifications (no id) must return an empty 202 Accepted response per MCP Streamable HTTP spec
    let Some(id) = req.id.clone() else {
        if req.method == "notifications/initialized" {
            record_mcp_activity(&st, None).await;
        }
        return Response::builder()
            .status(StatusCode::ACCEPTED)
            .body(Body::empty())
            .unwrap();
    };

    let response = match req.method.as_str() {
        "initialize" => {
            let requested_version = req
                .params
                .get("protocolVersion")
                .and_then(|v| v.as_str())
                .map(str::trim);
            let negotiated_version = requested_version
                .filter(|v| SUPPORTED_PROTOCOL_VERSIONS.contains(v))
                .unwrap_or(DEFAULT_PROTOCOL_VERSION);

            let client_name = sanitize_client_meta(
                req.params.pointer("/clientInfo/name").and_then(|v| v.as_str()),
                64,
            )
            .unwrap_or_else(|| "MCP Client".to_string());
            let client_version = sanitize_client_meta(
                req.params
                    .pointer("/clientInfo/version")
                    .and_then(|v| v.as_str()),
                32,
            );
            record_mcp_initialize(&st, client_name, client_version, negotiated_version).await;
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": negotiated_version,
                    "capabilities": {
                        "tools": { "listChanged": false }
                    },
                    "serverInfo": {
                        "name": "sekans",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            })
        }
        "ping" => {
            record_mcp_activity(&st, None).await;
            json!({ "jsonrpc": "2.0", "id": id, "result": {} })
        }
        "tools/list" => {
            record_mcp_activity(&st, None).await;
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "tools": mcp_tool_list() }
            })
        }
        "tools/call" => {
            let name = req
                .params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let args = req
                .params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            record_mcp_activity(&st, Some(name.to_string())).await;
            match call_mcp_tool(&st, name, &args).await {
                Ok(val) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{
                            "type": "text",
                            "text": serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".to_string())
                        }],
                        "isError": false
                    }
                }),
                Err(msg) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": msg }],
                        "isError": true
                    }
                }),
            }
        }
        other => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Method not found: {other}") }
        }),
    };

    (StatusCode::OK, Json(response)).into_response()
}

async fn record_mcp_initialize(
    st: &AppState,
    name: String,
    version: Option<String>,
    protocol_version: &str,
) {
    let now = Utc::now().to_rfc3339();
    {
        let mut guard = st.mcp_client.write().await;
        *guard = Some(McpClientInfo {
            name,
            version,
            protocol_version: Some(protocol_version.to_string()),
            initialized: true,
            connected_at: now.clone(),
            last_seen_at: now.clone(),
            last_broadcast_at: Some(now),
            last_tool: None,
        });
    }
    let _ = st.events_tx.send(StudioPushEvent::SyncState);
}

async fn record_mcp_activity(st: &AppState, last_tool: Option<String>) {
    let now_dt = Utc::now();
    let now = now_dt.to_rfc3339();
    let should_notify = {
        let mut guard = st.mcp_client.write().await;
        match &mut *guard {
            Some(existing) => {
                let tool_changed = last_tool.is_some() && existing.last_tool != last_tool;
                let elapsed_since_broadcast = existing
                    .last_broadcast_at
                    .as_deref()
                    .and_then(|ts| chrono::DateTime::parse_from_rfc3339(ts).ok())
                    .map(|prev| (now_dt - prev.with_timezone(&Utc)).num_seconds() >= 30)
                    .unwrap_or(true);
                existing.last_seen_at = now.clone();
                if let Some(t) = last_tool {
                    existing.last_tool = Some(t);
                }
                let notify = tool_changed || elapsed_since_broadcast;
                if notify {
                    existing.last_broadcast_at = Some(now);
                }
                notify
            }
            None => {
                *guard = Some(McpClientInfo {
                    name: "MCP Client".to_string(),
                    version: None,
                    protocol_version: None,
                    initialized: false,
                    connected_at: now.clone(),
                    last_seen_at: now.clone(),
                    last_broadcast_at: Some(now),
                    last_tool,
                });
                true
            }
        }
    };
    if should_notify {
        let _ = st.events_tx.send(StudioPushEvent::SyncState);
    }
}

fn mcp_tool_list() -> Vec<Value> {
    vec![
        json!({
            "name": "sekans_list_screens",
            "description": "List all configured or auto-discovered screens in Sekans Studio with review status, checklist progress, open pin count, and source files.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "status": {
                        "type": "string",
                        "enum": ["all", "pending", "flagged", "approved"],
                        "description": "Optional status filter (default: all)"
                    }
                }
            }
        }),
        json!({
            "name": "sekans_list_pins",
            "description": "List user-dropped visual pins and React-Grab feedback notes from Sekans Studio (includes selector, HTML snippet, React component stack & props, source location, recent breadcrumbs, failed HTTP requests, URL, and note).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "screen_id": { "type": "string", "description": "Optional filter by screen ID" },
                    "only_open": { "type": "boolean", "description": "If true (default), return only unresolved pins" }
                }
            }
        }),
        json!({
            "name": "sekans_resolve_pin",
            "description": "Mark a Sekans pin as resolved (or reopen it) and immediately update the live Sekans Studio UI.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "pin_id": { "type": "string", "description": "Pin UUID" },
                    "resolved": { "type": "boolean", "description": "Default true" }
                },
                "required": ["pin_id"]
            }
        }),
        json!({
            "name": "sekans_navigate",
            "description": "Remotely steer the open Sekans Studio browser to a specific screen, change viewport (desktop/tablet/mobile), or reload the live app iframe.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "screen_id": { "type": "string", "description": "Optional screen ID to open in Sekans Studio" },
                    "viewport": { "type": "string", "enum": ["desktop", "tablet", "mobile"], "description": "Optional viewport mode" },
                    "reload": { "type": "boolean", "description": "If true, reload the live app iframe" }
                }
            }
        }),
        json!({
            "name": "sekans_update_review",
            "description": "Update a screen's review status (pending/flagged/approved) or toggle a functional test checklist item in Sekans Studio.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "screen_id": { "type": "string" },
                    "status": { "type": "string", "enum": ["pending", "flagged", "approved"] },
                    "check_index": { "type": "integer" },
                    "checked": { "type": "boolean" }
                },
                "required": ["screen_id"]
            }
        }),
        json!({
            "name": "sekans_get_errors",
            "description": "Return recent runtime JS, Promise, console.error, broken asset, and HTTP >= 400 errors captured live from the running app inside Sekans Studio.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "description": "Max errors to return (default 25)" }
                }
            }
        }),
        json!({
            "name": "sekans_get_network",
            "description": "Return recent fetch and XMLHttpRequest calls captured live from the running app (method, URL, status, latency ms, and error body snippets).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "only_errors": { "type": "boolean", "description": "If true, return only failed/4xx/5xx requests (default false)" },
                    "screen_id": { "type": "string", "description": "Optional filter by screen ID" },
                    "limit": { "type": "integer", "description": "Max entries to return (default 30)" }
                }
            }
        }),
        json!({
            "name": "sekans_get_breadcrumbs",
            "description": "Return recent user action breadcrumbs (clicks, form inputs, submits, SPA navigations, iOS touch inputs) captured live from the running app.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "description": "Max breadcrumbs to return (default 25)" }
                }
            }
        }),
        json!({
            "name": "sekans_ios_devices",
            "description": "List available and booted iOS Simulators and connected physical iOS devices, plus AXe and SekansKit bridge status.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        }),
        json!({
            "name": "sekans_ios_inspect",
            "description": "Inspect a running iOS target: returns logical display size, accessibility tree (enriched with SekansKit Swift file:line if connected), optional hit-test at (x, y), SekansKit status, and optional screenshot capture path.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target": { "type": "string", "description": "Optional iOS target name (defaults to first iOS target)" },
                    "x": { "type": "number", "description": "Optional logical X point coordinate for hit-testing" },
                    "y": { "type": "number", "description": "Optional logical Y point coordinate for hit-testing" },
                    "capture_screenshot": { "type": "boolean", "description": "If true, capture a PNG screenshot into .sekans/thumbs/" },
                    "screen_id": { "type": "string", "description": "Optional screen ID to associate with captured screenshot" }
                }
            }
        }),
    ]
}

async fn call_mcp_tool(st: &AppState, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "sekans_list_screens" => {
            let filter = args.get("status").and_then(|v| v.as_str()).unwrap_or("all");
            let cfg = st.config.read().await;
            let guard = st.state.read().await;
            let items: Vec<Value> = cfg
                .raw
                .screens
                .iter()
                .filter_map(|s| {
                    let rev = guard.reviews.get(&s.id).cloned().unwrap_or_default();
                    let status_str = match rev.status {
                        ScreenStatus::Pending => "pending",
                        ScreenStatus::Flagged => "flagged",
                        ScreenStatus::Approved => "approved",
                    };
                    if filter != "all" && filter != status_str {
                        return None;
                    }
                    let open_pins = guard
                        .pins
                        .iter()
                        .filter(|p| p.screen_id == s.id && !p.resolved)
                        .count();
                    Some(json!({
                        "id": s.id,
                        "group": s.group,
                        "title": s.title,
                        "target": s.target,
                        "path": sanitize_url(&s.path),
                        "status": status_str,
                        "open_pins": open_pins,
                        "files": s.files,
                        "checklist_total": s.checklist.len(),
                        "checklist_done": rev.checks.values().filter(|&&v| v).count(),
                    }))
                })
                .collect();
            Ok(json!({
                "project": cfg.raw.project.name,
                "project_root": cfg.project_root.display().to_string(),
                "total": items.len(),
                "screens": items,
            }))
        }
        "sekans_list_pins" => {
            let screen_id = args.get("screen_id").and_then(|v| v.as_str());
            let only_open = args.get("only_open").and_then(|v| v.as_bool()).unwrap_or(true);
            let cfg = st.config.read().await;
            let guard = st.state.read().await;
            let pins: Vec<Value> = guard
                .pins
                .iter()
                .filter(|p| {
                    if only_open && p.resolved {
                        return false;
                    }
                    if let Some(sid) = screen_id
                        && p.screen_id != sid
                    {
                        return false;
                    }
                    true
                })
                .map(|p| {
                    let sc = cfg.raw.screens.iter().find(|s| s.id == p.screen_id);
                    json!({
                        "id": p.id,
                        "screen_id": p.screen_id,
                        "screen_title": sc.map(|s| s.title.as_str()),
                        "screen_files": sc.map(|s| &s.files),
                        "note": p.note,
                        "selector": p.selector,
                        "element_tag": p.element_tag,
                        "element_text": p.element_text,
                        "component_stack": p.component_stack,
                        "component_props": p.component_props,
                        "source_location": p.source_location,
                        "html_snippet": p.html_snippet,
                        "page_url": p.page_url,
                        "viewport": p.viewport,
                        "breadcrumbs": p.breadcrumbs,
                        "failed_requests": p.failed_requests,
                        "resolved": p.resolved,
                        "forgejo_issue_url": p.forgejo_issue_url,
                        "agent_task_id": p.agent_task_id,
                        "created_at": p.created_at,
                    })
                })
                .collect();
            Ok(json!({ "count": pins.len(), "pins": pins }))
        }
        "sekans_resolve_pin" => {
            let pin_id = args
                .get("pin_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| "pin_id is required".to_string())?;
            let resolved = args.get("resolved").and_then(|v| v.as_bool()).unwrap_or(true);
            let updated = update_pin_durable(st, pin_id, None, Some(resolved))
                .await
                .map_err(|(_, msg)| msg)?;
            let _ = st.events_tx.send(StudioPushEvent::SyncState);
            Ok(json!({ "ok": true, "pin": updated }))
        }
        "sekans_navigate" => {
            let screen_id = args
                .get("screen_id")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let viewport = args
                .get("viewport")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let reload = args.get("reload").and_then(|v| v.as_bool()).unwrap_or(false);

            let (matched_screen, matched_ios_target, implicit_mixed_project) = {
                let cfg = st.config.read().await;
                if let Some(ref sid) = screen_id {
                    let Some(sc) = cfg.raw.screens.iter().find(|s| &s.id == sid).cloned() else {
                        return Err(format!("Screen not found: {sid}"));
                    };
                    let ios_t = cfg
                        .raw
                        .targets
                        .get(&sc.target)
                        .filter(|t| t.kind == TargetKind::Ios)
                        .map(|t| (sc.target.clone(), t.clone()));
                    (Some(sc), ios_t, false)
                } else {
                    // Only implicitly target iOS when there is no web target (pure iOS project)
                    // to prevent web reloads from accidentally relaunching an iOS Simulator app.
                    let has_web = cfg.raw.targets.values().any(|t| t.kind == TargetKind::Web);
                    let ios_targets: Vec<_> = cfg
                        .raw
                        .targets
                        .iter()
                        .filter(|(_, t)| t.kind == TargetKind::Ios)
                        .map(|(k, t)| (k.clone(), t.clone()))
                        .collect();
                    let mixed = has_web && !ios_targets.is_empty();
                    let ios_t = if !has_web && ios_targets.len() == 1 {
                        ios_targets.into_iter().next()
                    } else {
                        None
                    };
                    (None, ios_t, mixed)
                }
            };

            let mut ios_result: Option<Value> = None;
            let mut skip_ios_action = implicit_mixed_project;
            if let Some((target_name, target_cfg)) = matched_ios_target {
                let udid = resolve_target_udid(st, &target_name, None).await;
                let kit_connected = st
                    .ios_bridge
                    .is_connected_for(target_cfg.bundle_id.as_deref())
                    .await;

                if reload {
                    skip_ios_action = true;
                    if kit_connected {
                        if let Some(ref sc) = matched_screen {
                            let _ = st
                                .ios_bridge
                                .send_to_client(
                                    target_cfg.bundle_id.as_deref(),
                                    &json!({
                                        "type": "navigate",
                                        "screen_id": sc.id,
                                        "path": sc.path,
                                    }),
                                )
                                .await;
                        }
                        let _ = st
                            .ios_bridge
                            .send_to_client(
                                target_cfg.bundle_id.as_deref(),
                                &json!({ "type": "reload" }),
                            )
                            .await;
                        ios_result = Some(json!({
                            "ok": true,
                            "via": if matched_screen.is_some() {
                                "sekans_kit_navigate_and_reload"
                            } else {
                                "sekans_kit_reload"
                            }
                        }));
                    } else if let (Some(u), Some(bid)) =
                        (udid.as_deref(), target_cfg.bundle_id.as_deref())
                    {
                        let mut launch_args = matched_screen
                            .as_ref()
                            .map(|s| s.launch_args.clone())
                            .unwrap_or_default();
                        if let Some(ref sc) = matched_screen
                            && sc.path.starts_with('-')
                            && launch_args.is_empty()
                        {
                            launch_args.extend(sc.path.split_whitespace().map(|s| s.to_string()));
                        }
                        match ios::relaunch_app(u, bid, &launch_args).await {
                            Ok(()) => {
                                let deep_link = matched_screen.as_ref().and_then(|sc| {
                                    if sc.path.contains("://") {
                                        Some(sc.path.clone())
                                    } else if let Some(ref scheme) = target_cfg.scheme
                                        && !scheme.trim().is_empty()
                                        && sc.path.starts_with('/')
                                    {
                                        Some(format!(
                                            "{}://{}",
                                            scheme.trim(),
                                            sc.path.trim_start_matches('/')
                                        ))
                                    } else {
                                        None
                                    }
                                });
                                if let Some(url) = deep_link {
                                    match ios::open_deep_link(u, &url).await {
                                        Ok(()) => {
                                            ios_result = Some(json!({
                                                "ok": true,
                                                "via": "simctl_relaunch_and_openurl"
                                            }))
                                        }
                                        Err(err) => {
                                            ios_result = Some(json!({
                                                "ok": false,
                                                "via": "simctl_relaunch",
                                                "error": err.to_string()
                                            }))
                                        }
                                    }
                                } else {
                                    ios_result =
                                        Some(json!({ "ok": true, "via": "simctl_relaunch" }));
                                }
                            }
                            Err(err) => {
                                ios_result =
                                    Some(json!({ "ok": false, "error": err.to_string() }));
                            }
                        }
                    } else if let Some(ref sc) = matched_screen {
                        match ios::navigate_screen(&target_cfg, udid.as_deref(), sc, &st.ios_bridge)
                            .await
                        {
                            Ok(via) => ios_result = Some(json!({ "ok": true, "via": via })),
                            Err(err) => {
                                ios_result = Some(json!({ "ok": false, "error": err.to_string() }))
                            }
                        }
                    }
                } else if let Some(ref sc) = matched_screen {
                    skip_ios_action = true;
                    match ios::navigate_screen(&target_cfg, udid.as_deref(), sc, &st.ios_bridge)
                        .await
                    {
                        Ok(via) => ios_result = Some(json!({ "ok": true, "via": via })),
                        Err(err) => {
                            ios_result = Some(json!({ "ok": false, "error": err.to_string() }))
                        }
                    }
                }
            }

            let _ = st.events_tx.send(StudioPushEvent::Navigate {
                screen_id: screen_id.clone(),
                viewport: viewport.clone(),
                reload,
                skip_ios_action,
            });
            Ok(json!({
                "ok": true,
                "screen_id": screen_id,
                "viewport": viewport,
                "reload": reload,
                "ios": ios_result,
            }))
        }
        "sekans_update_review" => {
            let screen_id = args
                .get("screen_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| "screen_id is required".to_string())?;
            let status = if let Some(st_str) = args.get("status").and_then(|v| v.as_str()) {
                Some(match st_str {
                    "pending" => ScreenStatus::Pending,
                    "flagged" => ScreenStatus::Flagged,
                    "approved" => ScreenStatus::Approved,
                    other => return Err(format!("Invalid status: {other}")),
                })
            } else {
                None
            };
            let check_index = args.get("check_index").and_then(|v| v.as_u64()).map(|v| v as usize);
            let checked = args.get("checked").and_then(|v| v.as_bool());
            let cloned = update_review_durable(st, screen_id, status, check_index, checked)
                .await
                .map_err(|(_, msg)| msg)?;
            let _ = st.events_tx.send(StudioPushEvent::SyncState);
            Ok(json!({ "ok": true, "screen_id": screen_id, "review": cloned }))
        }
        "sekans_get_errors" => {
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(25) as usize;
            let errs = st.runtime_errors.read().await;
            let tail: Vec<_> = errs.iter().rev().take(limit).cloned().collect();
            Ok(json!({ "count": tail.len(), "errors": tail }))
        }
        "sekans_get_network" => {
            let only_errors = args
                .get("only_errors")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let screen_id = args.get("screen_id").and_then(|v| v.as_str());
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(30) as usize;
            let net = st.network_log.read().await;
            let items: Vec<_> = net
                .iter()
                .rev()
                .filter(|n| {
                    if only_errors && n.ok {
                        return false;
                    }
                    if let Some(sid) = screen_id
                        && n.screen_id.as_deref() != Some(sid)
                    {
                        return false;
                    }
                    true
                })
                .take(limit)
                .cloned()
                .collect();
            Ok(json!({ "count": items.len(), "requests": items }))
        }
        "sekans_get_breadcrumbs" => {
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(25) as usize;
            let crumbs = st.breadcrumbs.read().await;
            let tail: Vec<_> = crumbs.iter().rev().take(limit).cloned().collect();
            Ok(json!({ "count": tail.len(), "breadcrumbs": tail }))
        }
        "sekans_ios_devices" => {
            let devices = ios::list_devices().await;
            let clients = st.ios_bridge.connected_clients().await;
            Ok(json!({
                "count": devices.len(),
                "devices": devices,
                "axe_available": ios::is_axe_available(),
                "xcrun_available": ios::is_xcrun_available(),
                "sekans_kit_clients": clients,
            }))
        }
        "sekans_ios_inspect" => {
            let requested_target = args.get("target").and_then(|v| v.as_str());
            let (target_name, target_cfg, project_root) = {
                let cfg = st.config.read().await;
                let found = if let Some(name) = requested_target {
                    cfg.raw
                        .targets
                        .get(name)
                        .map(|t| (name.to_string(), t.clone()))
                } else {
                    cfg.raw
                        .targets
                        .iter()
                        .find(|(_, t)| t.kind == TargetKind::Ios)
                        .map(|(k, t)| (k.clone(), t.clone()))
                };
                let Some((k, t)) = found else {
                    return Err("No iOS target configured.".to_string());
                };
                (k, t, cfg.project_root.clone())
            };

            let udid = resolve_target_udid(st, &target_name, None).await;
            let kit_connected = st
                .ios_bridge
                .is_connected_for(target_cfg.bundle_id.as_deref())
                .await;
            let Some(ref active_udid) = udid else {
                return Ok(json!({
                    "target": target_name,
                    "udid": null,
                    "sekans_kit_connected": kit_connected,
                    "axe_available": ios::is_axe_available(),
                    "error": "No booted iOS Simulator or connected device found."
                }));
            };

            let display = ios::get_display_info(active_udid).await;
            let point = match (
                args.get("x").and_then(|v| v.as_f64()),
                args.get("y").and_then(|v| v.as_f64()),
            ) {
                (Some(x), Some(y)) => Some((x, y)),
                _ => None,
            };
            let source_map = st.ios_bridge.source_map_snapshot().await;
            let tree_res = ios::describe_ui(active_udid, point, &source_map).await;

            let (nodes, hit, tree_error) = match tree_res {
                Ok(nodes) => {
                    let hit = point.and_then(|(x, y)| {
                        ios::hit_test(&nodes, x, y)
                            .cloned()
                            .or_else(|| nodes.last().cloned())
                    });
                    (nodes, hit, None)
                }
                Err(err) => (Vec::new(), None, Some(err.to_string())),
            };

            let capture = args
                .get("capture_screenshot")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let mut screenshot_path: Option<String> = None;
            let mut screenshot_error: Option<String> = None;
            if capture {
                let sid = args
                    .get("screen_id")
                    .and_then(|v| v.as_str())
                    .map(slugify)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("inspect-{}", Utc::now().timestamp()));
                let rel = format!(".sekans/thumbs/{sid}.png");
                match safe_join(&project_root, &rel) {
                    Ok(abs) => match ios::capture_screenshot(active_udid, &abs).await {
                        Ok(()) => screenshot_path = Some(rel),
                        Err(err) => screenshot_error = Some(err.to_string()),
                    },
                    Err(err) => screenshot_error = Some(err.to_string()),
                }
            }

            Ok(json!({
                "target": target_name,
                "udid": active_udid,
                "display": { "width": display.width, "height": display.height },
                "sekans_kit_connected": kit_connected,
                "axe_available": ios::is_axe_available(),
                "node_count": nodes.len(),
                "nodes": nodes.into_iter().take(120).collect::<Vec<_>>(),
                "hit": hit,
                "tree_error": tree_error,
                "screenshot_path": screenshot_path,
                "screenshot_error": screenshot_error,
            }))
        }
        other => Err(format!("Unknown MCP tool: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::discover_project;
    use crate::server::{BreadcrumbEntry, NetworkEntry, build_router};
    use crate::state::SekansState;
    use std::collections::HashMap;
    use std::sync::Arc;
    use tokio::net::TcpListener;
    use tokio::sync::{RwLock, broadcast};
    use uuid::Uuid;

    #[tokio::test]
    async fn mcp_tools_roundtrip_and_broadcast_navigation() {
        let dir = std::env::temp_dir().join(format!("sekans-mcp-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = discover_project(&dir, Some("http://127.0.0.1:5173"), false, None).unwrap();
        let screen_id = cfg.raw.screens[0].id.clone();

        let (events_tx, mut events_rx) = broadcast::channel(16);
        let mut init_state = SekansState::default();
        let pin = SekansState::new_pin(crate::state::NewPinInput {
            screen_id: screen_id.clone(),
            note: "Button overflows on mobile".into(),
            x: Some(0.4),
            y: Some(0.6),
            selector: Some("[data-testid=\"cta\"]".into()),
            element_tag: Some("button".into()),
            element_text: Some("Start".into()),
            component_stack: Some("<Hero> › <CtaButton>".into()),
            component_props: Some("size=\"lg\"".into()),
            source_location: Some("src/Hero.tsx:24".into()),
            html_snippet: Some("<button>Start</button>".into()),
            page_url: Some("/".into()),
            viewport: Some("mobile".into()),
            breadcrumbs: vec!["[click] <CtaButton> \"Start\"".into()],
            failed_requests: vec!["HTTP 500 POST /api/start".into()],
        });
        let pin_id = pin.id.clone();
        init_state.pins.push(pin);

        let app_state = AppState {
            config: Arc::new(RwLock::new(cfg)),
            studio_port: 0,
            proxy_ports: HashMap::from([("app".into(), 7778)]),
            cli_trusted: false,
            state: Arc::new(RwLock::new(init_state)),
            runtime_errors: Arc::new(RwLock::new(Vec::new())),
            network_log: Arc::new(RwLock::new(vec![
                NetworkEntry {
                    kind: "fetch".into(),
                    method: "POST".into(),
                    url: "/api/start".into(),
                    status: 500,
                    ok: false,
                    duration_ms: 42,
                    error_body: Some("Internal Server Error".into()),
                    error_body_truncated: false,
                    page_url: Some("/".into()),
                    screen_id: Some(screen_id.clone()),
                    timestamp: None,
                },
                NetworkEntry {
                    kind: "fetch".into(),
                    method: "GET".into(),
                    url: "/api/ok".into(),
                    status: 200,
                    ok: true,
                    duration_ms: 9,
                    error_body: None,
                    error_body_truncated: false,
                    page_url: Some("/".into()),
                    screen_id: Some(screen_id.clone()),
                    timestamp: None,
                },
            ])),
            breadcrumbs: Arc::new(RwLock::new(vec![BreadcrumbEntry {
                kind: "click".into(),
                label: "<CtaButton> \"Başla\"".into(),
                url: Some("/".into()),
                screen_id: Some(screen_id.clone()),
                timestamp: None,
            }])),
            mcp_client: Arc::new(RwLock::new(None)),
            events_tx,
            http: reqwest::Client::new(),
            ios_bridge: ios::IosBridgeHub::new(),
        };

        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let _ = axum::serve(listener, build_router(app_state)).await;
        });

        let client = reqwest::Client::new();
        let mcp_url = format!("http://127.0.0.1:{port}/mcp");

        // tools/list includes network, breadcrumbs, and iOS tools
        let list_res: Value = client
            .post(&mcp_url)
            .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let tool_names: Vec<&str> = list_res["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert!(tool_names.contains(&"sekans_get_network"));
        assert!(tool_names.contains(&"sekans_get_breadcrumbs"));
        assert!(tool_names.contains(&"sekans_ios_devices"));
        assert!(tool_names.contains(&"sekans_ios_inspect"));

        // sekans_get_network with only_errors = true
        let net_res: Value = client
            .post(&mcp_url)
            .json(&json!({
                "jsonrpc": "2.0", "id": 2, "method": "tools/call",
                "params": { "name": "sekans_get_network", "arguments": { "only_errors": true } }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let net_json: Value =
            serde_json::from_str(net_res["result"]["content"][0]["text"].as_str().unwrap())
                .unwrap();
        assert_eq!(net_json["count"], 1);
        assert_eq!(net_json["requests"][0]["status"], 500);

        // sekans_resolve_pin updates state and pushes SyncState
        let res_pin: Value = client
            .post(&mcp_url)
            .json(&json!({
                "jsonrpc": "2.0", "id": 3, "method": "tools/call",
                "params": { "name": "sekans_resolve_pin", "arguments": { "pin_id": pin_id } }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(res_pin["result"]["isError"], false);
        assert!(matches!(
            events_rx.recv().await.unwrap(),
            StudioPushEvent::SyncState
        ));

        // sekans_navigate pushes Navigate event
        let nav_res: Value = client
            .post(&mcp_url)
            .json(&json!({
                "jsonrpc": "2.0", "id": 4, "method": "tools/call",
                "params": {
                    "name": "sekans_navigate",
                    "arguments": { "screen_id": screen_id, "viewport": "mobile", "reload": true }
                }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(nav_res["result"]["isError"], false);
        let nav_event = tokio::time::timeout(std::time::Duration::from_secs(2), async {
            loop {
                match events_rx.recv().await.unwrap() {
                    StudioPushEvent::SyncState => continue,
                    other => break other,
                }
            }
        })
        .await
        .expect("timed out waiting for Navigate broadcast event");
        match nav_event {
            StudioPushEvent::Navigate {
                viewport,
                reload,
                skip_ios_action,
                ..
            } => {
                assert_eq!(viewport.as_deref(), Some("mobile"));
                assert!(reload);
                assert!(!skip_ios_action);
            }
            other => panic!("unexpected event: {other:?}"),
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn mcp_ios_navigate_sets_skip_ios_action_and_drives_sekans_kit_once() {
        let dir = std::env::temp_dir().join(format!("sekans-mcp-ios-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let overrides = crate::config::IosOverrides {
            enabled: true,
            udid: Some("SIM-999".into()),
            bundle_id: Some("com.acme.ios".into()),
            scheme: Some("acme".into()),
        };
        let cfg = discover_project(&dir, None, false, Some(&overrides)).unwrap();
        let screen_id = cfg.raw.screens[0].id.clone();

        let (events_tx, mut events_rx) = broadcast::channel(16);
        let ios_bridge = ios::IosBridgeHub::new();
        let (ws_tx, mut ws_rx) = tokio::sync::mpsc::unbounded_channel();
        ios_bridge.register_client("kit-1".into(), ws_tx).await;
        ios_bridge
            .update_hello("kit-1", Some("com.acme.ios".into()), None, vec![])
            .await;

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
            ios_bridge,
        };

        let out = call_mcp_tool(
            &app_state,
            "sekans_navigate",
            &json!({ "screen_id": screen_id, "reload": true }),
        )
        .await
        .unwrap();
        assert_eq!(out["ios"]["via"], "sekans_kit_navigate_and_reload");

        // Broadcast event sets skip_ios_action = true so Studio browser won't re-post /navigate or /relaunch
        match events_rx.recv().await.unwrap() {
            StudioPushEvent::Navigate {
                skip_ios_action,
                reload,
                ..
            } => {
                assert!(skip_ios_action);
                assert!(reload);
            }
            other => panic!("unexpected event: {other:?}"),
        }

        // Exactly 1 navigate + 1 reload sent to SekansKit (no duplicate relaunches)
        let m1: Value = serde_json::from_str(&ws_rx.try_recv().unwrap()).unwrap();
        let m2: Value = serde_json::from_str(&ws_rx.try_recv().unwrap()).unwrap();
        assert_eq!(m1["type"], "navigate");
        assert_eq!(m2["type"], "reload");
        assert!(ws_rx.try_recv().is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn mcp_protocol_compliance_notifications_version_and_client_reset() {
        let dir = std::env::temp_dir().join(format!("sekans-mcp-init-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = discover_project(&dir, Some("http://127.0.0.1:5173"), false, None).unwrap();
        let (events_tx, mut events_rx) = broadcast::channel(16);
        let app_state = AppState {
            config: Arc::new(RwLock::new(cfg)),
            studio_port: 7777,
            proxy_ports: HashMap::new(),
            cli_trusted: false,
            state: Arc::new(RwLock::new(SekansState::default())),
            runtime_errors: Arc::new(RwLock::new(Vec::new())),
            network_log: Arc::new(RwLock::new(Vec::new())),
            breadcrumbs: Arc::new(RwLock::new(Vec::new())),
            mcp_client: Arc::new(RwLock::new(None)),
            events_tx,
            http: reqwest::Client::new(),
            ios_bridge: ios::IosBridgeHub::new(),
        };

        // 1. Unsupported MCP-Protocol-Version returns HTTP 400
        let mut bad_headers = HeaderMap::new();
        bad_headers.insert("mcp-protocol-version", "1999-01-01".parse().unwrap());
        let bad_resp = mcp_http_handler(
            State(app_state.clone()),
            bad_headers,
            Json(JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(1)),
                method: "ping".into(),
                params: json!({}),
            }),
        )
        .await;
        assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);

        // 2. Missing jsonrpc:"2.0" returns HTTP 400
        let bad_rpc = mcp_http_handler(
            State(app_state.clone()),
            HeaderMap::new(),
            Json(JsonRpcRequest {
                jsonrpc: None,
                id: Some(json!(2)),
                method: "ping".into(),
                params: json!({}),
            }),
        )
        .await;
        assert_eq!(bad_rpc.status(), StatusCode::BAD_REQUEST);

        // 3. Notification returns 202 Accepted with empty body
        let notif = mcp_http_handler(
            State(app_state.clone()),
            HeaderMap::new(),
            Json(JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: None,
                method: "notifications/initialized".into(),
                params: json!({}),
            }),
        )
        .await;
        assert_eq!(notif.status(), StatusCode::ACCEPTED);
        let notif_bytes = axum::body::to_bytes(notif.into_body(), 1024).await.unwrap();
        assert!(notif_bytes.is_empty());

        // 4. Initialize negotiates 2025-11-25 and resets metadata cleanly on client switch
        let init1 = mcp_http_handler(
            State(app_state.clone()),
            HeaderMap::new(),
            Json(JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(3)),
                method: "initialize".into(),
                params: json!({
                    "protocolVersion": "2025-11-25",
                    "clientInfo": { "name": "Codex", "version": "1.2.0" }
                }),
            }),
        )
        .await;
        assert_eq!(init1.status(), StatusCode::OK);
        let init1_json: Value =
            serde_json::from_slice(&axum::body::to_bytes(init1.into_body(), 4096).await.unwrap())
                .unwrap();
        assert_eq!(init1_json["result"]["protocolVersion"], "2025-11-25");

        let client1 = app_state.mcp_client.read().await.clone().unwrap();
        assert_eq!(client1.name, "Codex");
        assert!(client1.initialized);
        assert!(matches!(
            events_rx.try_recv().unwrap(),
            StudioPushEvent::SyncState
        ));

        // Client switch replaces old metadata completely (clears last_tool and version)
        let _ = mcp_http_handler(
            State(app_state.clone()),
            HeaderMap::new(),
            Json(JsonRpcRequest {
                jsonrpc: Some("2.0".into()),
                id: Some(json!(4)),
                method: "initialize".into(),
                params: json!({ "clientInfo": { "name": "Cursor" } }),
            }),
        )
        .await;
        let client2 = app_state.mcp_client.read().await.clone().unwrap();
        assert_eq!(client2.name, "Cursor");
        assert_eq!(client2.version, None);
        assert_eq!(client2.last_tool, None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn mcp_navigate_without_screen_id_does_not_relaunch_ios_in_mixed_project() {
        let dir = std::env::temp_dir().join(format!("sekans-mcp-mixed-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut cfg = discover_project(&dir, Some("http://127.0.0.1:5173"), false, None).unwrap();
        cfg.raw.targets.insert(
            "ios".into(),
            crate::config::TargetConfig {
                kind: TargetKind::Ios,
                url: String::new(),
                label: Some("iOS".into()),
                proxy_port: None,
                udid: Some("SIM-MIXED".into()),
                bundle_id: Some("com.acme.mixed".into()),
                scheme: None,
                xcode_project: None,
            },
        );
        let (events_tx, mut events_rx) = broadcast::channel(8);
        let ios_bridge = ios::IosBridgeHub::new();
        let (ws_tx, mut ws_rx) = tokio::sync::mpsc::unbounded_channel();
        ios_bridge.register_client("kit-mixed".into(), ws_tx).await;
        ios_bridge
            .update_hello("kit-mixed", Some("com.acme.mixed".into()), None, vec![])
            .await;

        let app_state = AppState {
            config: Arc::new(RwLock::new(cfg)),
            studio_port: 7777,
            proxy_ports: HashMap::new(),
            cli_trusted: false,
            state: Arc::new(RwLock::new(SekansState::default())),
            runtime_errors: Arc::new(RwLock::new(Vec::new())),
            network_log: Arc::new(RwLock::new(Vec::new())),
            breadcrumbs: Arc::new(RwLock::new(Vec::new())),
            mcp_client: Arc::new(RwLock::new(None)),
            events_tx,
            http: reqwest::Client::new(),
            ios_bridge,
        };

        let res = call_mcp_tool(&app_state, "sekans_navigate", &json!({ "reload": true }))
            .await
            .unwrap();
        assert!(res["ios"].is_null(), "should not trigger implicit iOS action in mixed project");
        assert!(ws_rx.try_recv().is_err(), "no SekansKit reload should be sent");
        match events_rx.try_recv().unwrap() {
            StudioPushEvent::Navigate { skip_ios_action, .. } => assert!(skip_ios_action),
            other => panic!("unexpected event: {other:?}"),
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
