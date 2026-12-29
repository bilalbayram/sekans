use anyhow::Result;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ws::{Message as AxumWsMsg, WebSocket, WebSocketUpgrade};
use axum::extract::{FromRequestParts, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Response, StatusCode};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message as TungMsg;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tracing::{error, info, warn};

#[derive(Clone)]
struct ProxyState {
    target_name: String,
    upstream_base: String,
    upstream_ws_base: String,
    upstream_host: String,
    proxy_origin: String,
    bound_port: u16,
    studio_port: u16,
    studio_origin: String,
    client: reqwest::Client,
}

fn append_csp_source(sources: &str, origin: &str) -> String {
    let mut parts: Vec<&str> = sources
        .split_whitespace()
        .filter(|tok| !tok.eq_ignore_ascii_case("'none'"))
        .collect();
    if !parts.contains(&origin) {
        parts.push(origin);
    }
    parts.join(" ")
}

/// Relaxes an upstream Content-Security-Policy just enough so Sekans Studio can
/// frame the proxied app and load the injected `<script src="<studio_origin>/__sekans/bridge.js">`.
/// Handles `script-src-elem`, `script-src`, and `default-src`-only fallback policies.
fn relax_csp_for_bridge(csp: &str, studio_origin: &str) -> String {
    let mut directives: Vec<String> = Vec::new();
    let mut has_script_src = false;
    let mut has_script_src_elem = false;
    let mut default_src_sources: Option<String> = None;

    for raw in csp.split(';') {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let name = parts.next().unwrap_or("");
        let rest = parts.next().unwrap_or("").trim();
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "frame-ancestors" => continue,
            "script-src-elem" => {
                has_script_src_elem = true;
                directives.push(format!(
                    "{name} {}",
                    append_csp_source(rest, studio_origin)
                ));
            }
            "script-src" => {
                has_script_src = true;
                directives.push(format!(
                    "{name} {}",
                    append_csp_source(rest, studio_origin)
                ));
            }
            "default-src" => {
                default_src_sources = Some(rest.to_string());
                directives.push(trimmed.to_string());
            }
            _ => directives.push(trimmed.to_string()),
        }
    }

    // When upstream only specifies `default-src` (no `script-src` or `script-src-elem`),
    // browsers fall back to `default-src` for external <script> tags. Add an explicit
    // `script-src-elem` derived from `default-src` + `studio_origin` so the bridge loads
    // without loosening non-script directives.
    if !has_script_src_elem && !has_script_src && let Some(default_sources) = default_src_sources {
        directives.push(format!(
            "script-src-elem {}",
            append_csp_source(&default_sources, studio_origin)
        ));
    }

    directives.push(format!("frame-ancestors 'self' {studio_origin}"));
    directives.join("; ")
}

fn build_forwarded_response_headers(
    resp_headers: &reqwest::header::HeaderMap,
    studio_origin: &str,
    upstream_base: &str,
    proxy_origin: &str,
) -> HeaderMap {
    let mut out_headers = HeaderMap::new();
    for (name, val) in resp_headers.iter() {
        let lower = name.as_str().to_ascii_lowercase();
        match lower.as_str() {
            "x-frame-options" | "content-encoding" | "content-length" | "transfer-encoding"
            | "connection" => continue,
            "content-security-policy" => {
                if let Ok(csp) = val.to_str() {
                    let relaxed = relax_csp_for_bridge(csp, studio_origin);
                    if let Ok(hv) = HeaderValue::from_str(&relaxed) {
                        out_headers.append(HeaderName::from_static("content-security-policy"), hv);
                    }
                }
                continue;
            }
            "location" => {
                if let Ok(loc) = val.to_str() {
                    let rewritten = loc.replace(upstream_base, proxy_origin);
                    if let Ok(hv) = HeaderValue::from_str(&rewritten) {
                        out_headers.insert(HeaderName::from_static("location"), hv);
                    }
                }
                continue;
            }
            "set-cookie" => {
                if let Ok(cookie) = val.to_str() {
                    let relaxed = cookie
                        .split(';')
                        .filter(|part| !part.trim().eq_ignore_ascii_case("secure"))
                        .collect::<Vec<_>>()
                        .join(";");
                    if let Ok(hv) = HeaderValue::from_str(&relaxed) {
                        out_headers.append(HeaderName::from_static("set-cookie"), hv);
                    }
                }
                continue;
            }
            _ => {
                if let (Ok(hn), Ok(hv)) = (
                    HeaderName::from_bytes(name.as_str().as_bytes()),
                    HeaderValue::from_bytes(val.as_bytes()),
                ) {
                    out_headers.append(hn, hv);
                }
            }
        }
    }
    out_headers
}

fn is_allowed_proxy_host(host_header: &str, bound_port: u16) -> bool {
    let h = host_header.trim().to_ascii_lowercase();
    h == format!("127.0.0.1:{bound_port}")
        || h == format!("localhost:{bound_port}")
        || h == format!("[::1]:{bound_port}")
}

fn is_allowed_proxy_request_origin(origin: &str, bound_port: u16, studio_port: u16) -> bool {
    let o = origin.trim().to_ascii_lowercase();
    for port in [bound_port, studio_port] {
        if port == 0 {
            continue;
        }
        if o == format!("http://127.0.0.1:{port}")
            || o == format!("http://localhost:{port}")
            || o == format!("http://[::1]:{port}")
        {
            return true;
        }
    }
    false
}

pub async fn spawn_target_proxy(
    target_name: String,
    upstream_url: String,
    proxy_port: u16,
    studio_port: u16,
    _capture_response_body: bool,
) -> Result<u16> {
    let upstream_base = upstream_url.trim_end_matches('/').to_string();
    let parsed: reqwest::Url = upstream_base.parse()?;
    let upstream_host = match parsed.port() {
        Some(p) => format!("{}:{}", parsed.host_str().unwrap_or("127.0.0.1"), p),
        None => parsed.host_str().unwrap_or("127.0.0.1").to_string(),
    };
    let upstream_ws_base = if let Some(rest) = upstream_base.strip_prefix("https://") {
        format!("wss://{rest}")
    } else if let Some(rest) = upstream_base.strip_prefix("http://") {
        format!("ws://{rest}")
    } else {
        upstream_base.clone()
    };

    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()?;

    let listener = TcpListener::bind(("127.0.0.1", proxy_port)).await?;
    let bound_port = listener.local_addr()?.port();

    let state = ProxyState {
        target_name: target_name.clone(),
        upstream_base: upstream_base.clone(),
        upstream_ws_base,
        upstream_host,
        proxy_origin: format!("http://127.0.0.1:{bound_port}"),
        bound_port,
        studio_port,
        studio_origin: format!("http://127.0.0.1:{studio_port}"),
        client,
    };

    let app = Router::new().fallback(proxy_handler).with_state(state);
    let safe_upstream = crate::agent::sanitize_url(&upstream_base);
    info!(
        target = %target_name,
        proxy = %format!("http://127.0.0.1:{bound_port}"),
        upstream = %safe_upstream,
        "Sekans target proxy ready (HTTP + WS/HMR + SSE)"
    );

    tokio::spawn(async move {
        if let Err(err) = axum::serve(listener, app).await {
            error!(target = %target_name, %err, "Target proxy server stopped");
        }
    });

    Ok(bound_port)
}

async fn proxy_handler(State(st): State<ProxyState>, req: Request<Body>) -> Response<Body> {
    let (mut parts, body) = req.into_parts();
    let uri = parts.uri.clone();
    let headers = parts.headers.clone();
    let method = parts.method.clone();

    if let Some(host_val) = headers.get("host") {
        let valid_host = host_val
            .to_str()
            .is_ok_and(|h| is_allowed_proxy_host(h, st.bound_port));
        if !valid_host {
            return Response::builder()
                .status(StatusCode::FORBIDDEN)
                .body(Body::from("Forbidden Host header"))
                .unwrap();
        }
    }
    if let Some(origin_val) = headers.get("origin") {
        let valid_origin = origin_val
            .to_str()
            .is_ok_and(|o| is_allowed_proxy_request_origin(o, st.bound_port, st.studio_port));
        if !valid_origin {
            return Response::builder()
                .status(StatusCode::FORBIDDEN)
                .body(Body::from("Forbidden Origin header"))
                .unwrap();
        }
    }
    let path_and_query = uri
        .path_and_query()
        .map(|pq| pq.as_str())
        .unwrap_or("/")
        .to_string();

    // Transparent WebSocket / HMR upgrade proxy (Vite, Next.js, TanStack, etc.)
    if let Ok(ws_upgrade) = WebSocketUpgrade::from_request_parts(&mut parts, &st).await {
        let protocols: Vec<String> = headers
            .get_all("sec-websocket-protocol")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|s| s.split(','))
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .collect();
        let cookie = headers
            .get("cookie")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        let st_clone = st.clone();
        let protocols_clone = protocols.clone();

        let ws_upgrade = if !protocols.is_empty() {
            ws_upgrade.protocols(protocols)
        } else {
            ws_upgrade
        };

        return ws_upgrade.on_upgrade(move |socket| async move {
            if let Err(err) =
                relay_websocket(socket, st_clone, path_and_query, protocols_clone, cookie).await
            {
                warn!(%err, "WebSocket proxy connection closed");
            }
        });
    }

    let dest_url = format!("{}{}", st.upstream_base, path_and_query);

    let body_bytes = match to_bytes(body, 16 * 1024 * 1024).await {
        Ok(b) => b,
        Err(err) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Body::from(format!("Failed to read request body: {err}")))
                .unwrap();
        }
    };

    let req_method = match reqwest::Method::from_bytes(method.as_str().as_bytes()) {
        Ok(m) => m,
        Err(_) => reqwest::Method::GET,
    };

    let mut builder = st.client.request(req_method, &dest_url);

    // Forward headers while normalizing Host/Origin/Referer/Sec-Fetch-* for strict upstream checks
    for (name, val) in headers.iter() {
        let lower = name.as_str().to_ascii_lowercase();
        match lower.as_str() {
            "host" | "connection" | "keep-alive" | "transfer-encoding" | "accept-encoding"
            | "content-length" | "sec-fetch-site" | "sec-fetch-dest" | "sec-fetch-mode" => {
                continue;
            }
            "origin" => {
                builder = builder.header("origin", &st.upstream_base);
                continue;
            }
            "referer" => {
                if let Ok(s) = val.to_str() {
                    let rewritten = s.replace(&st.proxy_origin, &st.upstream_base);
                    builder = builder.header("referer", rewritten);
                }
                continue;
            }
            _ => {
                if let Ok(v) = reqwest::header::HeaderValue::from_bytes(val.as_bytes()) {
                    builder = builder.header(name.as_str(), v);
                }
            }
        }
    }

    builder = builder
        .header("host", &st.upstream_host)
        .header("sec-fetch-site", "same-origin");

    if !body_bytes.is_empty() || matches!(method, Method::POST | Method::PUT | Method::PATCH) {
        builder = builder.body(body_bytes);
    }

    let upstream_resp = match builder.send().await {
        Ok(r) => r,
        Err(err) => {
            let safe_dest = crate::agent::sanitize_url(&dest_url);
            let safe_err_msg = err.without_url().to_string();
            warn!(target = %st.target_name, url = %safe_dest, error = %safe_err_msg, "Target app unreachable");
            let html = offline_html(&st.target_name, &st.upstream_base, &safe_err_msg);
            return Response::builder()
                .status(StatusCode::BAD_GATEWAY)
                .header("content-type", "text/html; charset=utf-8")
                .body(Body::from(html))
                .unwrap();
        }
    };

    let status = StatusCode::from_u16(upstream_resp.status().as_u16())
        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let resp_headers = upstream_resp.headers().clone();
    let content_type = resp_headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_html = content_type.contains("text/html");

    let out_headers = build_forwarded_response_headers(
        &resp_headers,
        &st.studio_origin,
        &st.upstream_base,
        &st.proxy_origin,
    );

    let mut resp = Response::builder().status(status);
    if let Some(hm) = resp.headers_mut() {
        *hm = out_headers;
    }

    if is_html {
        let raw_bytes = match upstream_resp.bytes().await {
            Ok(b) => b,
            Err(err) => {
                return Response::builder()
                    .status(StatusCode::BAD_GATEWAY)
                    .body(Body::from(format!("Failed to read upstream response: {err}")))
                    .unwrap();
            }
        };
        let mut html = String::from_utf8_lossy(&raw_bytes).into_owned();
        let script_tag = format!(
            r#"<script data-sekans-bridge="1" src="{}/__sekans/bridge.js" defer></script>"#,
            st.studio_origin
        );
        if let Some(idx) = html.to_ascii_lowercase().rfind("</body>") {
            html.insert_str(idx, &script_tag);
        } else {
            html.push_str(&script_tag);
        }
        resp.body(Body::from(html.into_bytes())).unwrap()
    } else {
        // Stream SSE (text/event-stream), JS/CSS chunks, and binary downloads without buffering
        let stream = upstream_resp.bytes_stream();
        resp.body(Body::from_stream(stream)).unwrap()
    }
}

async fn relay_websocket(
    client_ws: WebSocket,
    st: ProxyState,
    path_and_query: String,
    protocols: Vec<String>,
    cookie: Option<String>,
) -> Result<()> {
    let dest_ws_url = format!("{}{}", st.upstream_ws_base, path_and_query);
    let mut ws_req = dest_ws_url.into_client_request()?;
    {
        let headers = ws_req.headers_mut();
        headers.insert("host", st.upstream_host.parse()?);
        headers.insert("origin", st.upstream_base.parse()?);
        if !protocols.is_empty() {
            headers.insert("sec-websocket-protocol", protocols.join(", ").parse()?);
        }
        if let Some(c) = cookie
            && let Ok(hv) = c.parse()
        {
            headers.insert("cookie", hv);
        }
    }

    let (upstream_ws, _) = tokio_tungstenite::connect_async(ws_req).await?;
    let (mut client_tx, mut client_rx) = client_ws.split();
    let (mut upstream_tx, mut upstream_rx) = upstream_ws.split();

    let c_to_u = async {
        while let Some(Ok(msg)) = client_rx.next().await {
            let mapped = match msg {
                AxumWsMsg::Text(t) => Some(TungMsg::Text(t.to_string().into())),
                AxumWsMsg::Binary(b) => Some(TungMsg::Binary(b)),
                AxumWsMsg::Ping(p) => Some(TungMsg::Ping(p)),
                AxumWsMsg::Pong(p) => Some(TungMsg::Pong(p)),
                AxumWsMsg::Close(_) => {
                    let _ = upstream_tx.send(TungMsg::Close(None)).await;
                    break;
                }
            };
            if let Some(m) = mapped
                && upstream_tx.send(m).await.is_err()
            {
                break;
            }
        }
    };

    let u_to_c = async {
        while let Some(Ok(msg)) = upstream_rx.next().await {
            let mapped = match msg {
                TungMsg::Text(t) => Some(AxumWsMsg::Text(t.to_string().into())),
                TungMsg::Binary(b) => Some(AxumWsMsg::Binary(b)),
                TungMsg::Ping(p) => Some(AxumWsMsg::Ping(p)),
                TungMsg::Pong(p) => Some(AxumWsMsg::Pong(p)),
                TungMsg::Close(_) => {
                    let _ = client_tx.send(AxumWsMsg::Close(None)).await;
                    break;
                }
                TungMsg::Frame(_) => None,
            };
            if let Some(m) = mapped
                && client_tx.send(m).await.is_err()
            {
                break;
            }
        }
    };

    tokio::select! {
        _ = c_to_u => {},
        _ = u_to_c => {},
    }
    Ok(())
}

fn escape_html_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn offline_html(target: &str, upstream: &str, err: &str) -> String {
    let safe_target = escape_html_text(target);
    let safe_upstream = escape_html_text(&crate::agent::sanitize_url(upstream));
    let safe_err = escape_html_text(&crate::agent::redact_text(err));
    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Target offline · {safe_target}</title>
<style>body{{margin:0;min-height:100vh;display:grid;place-items:center;font-family:-apple-system,BlinkMacSystemFont,Inter,sans-serif;background:#09090b;color:#f4f4f5;padding:24px;-webkit-font-smoothing:antialiased}}
.card{{max-width:500px;width:100%;background:#141417;border:1px solid rgba(255,255,255,0.12);border-radius:11px;padding:22px;box-shadow:0 20px 52px rgba(0,0,0,0.55)}}
h1{{margin:0 0 8px;font-size:16px;font-weight:650;color:#fafafa}}p{{margin:0 0 12px;color:#a1a1aa;font-size:13.5px;line-height:1.5}}
code{{background:#09090b;border:1px solid rgba(255,255,255,0.08);padding:2px 6px;border-radius:5px;color:#60a5fa;font-size:12px;font-family:ui-monospace,SFMono-Regular,Menlo,monospace}}
.err{{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:11.5px;color:#fda4af;background:rgba(225,29,72,0.10);border:1px solid rgba(225,29,72,0.28);padding:10px 11px;border-radius:7px;overflow-wrap:anywhere;margin-bottom:14px}}
button{{appearance:none;background:#f4f4f5;color:#09090b;border:none;border-radius:6px;padding:7px 14px;font:inherit;font-size:12.5px;font-weight:600;cursor:pointer}}button:hover{{background:#e4e4e7}}</style></head>
<body><div class="card"><h1>Target app is currently offline: <code>{safe_target}</code></h1>
<p>Sekans proxy could not connect to <code>{safe_upstream}</code>. Start your local dev server and click <strong>Retry</strong>.</p>
<div class="err">{safe_err}</div>
<button type="button" onclick="location.reload()">Retry</button></div></body></html>"#
    )
}

pub fn bridge_js(studio_port: u16, capture_response_body: bool) -> String {
    let capture_body_js = if capture_response_body { "true" } else { "false" };
    let redact_js = crate::agent::JS_REDACT_TEXT_FN;
    format!(
        r##"(function () {{
  if (window.__SEKANS_BRIDGE__) return;
  window.__SEKANS_BRIDGE__ = true;
  const STUDIO_ORIGIN = "http://127.0.0.1:{studio_port}";
  const CAPTURE_RESPONSE_BODY = {capture_body_js};

  {redact_js}
  function sanitizeUrl(raw) {{
    return sekansSanitizeUrl(raw);
  }}

  let pickMode = false;
  let hovered = null;
  let hoveredLabel = "";
  let activePopover = null;
  let activePopoverKey = "";
  let activeCtxMenu = null;
  let dispatchActionLabel = "Save & Copy";
  let allScreenPins = [];
  let focusSeq = 0;
  let pinRaf = 0;
  let moveRaf = 0;
  let pendingMove = null;
  const recentBreadcrumbs = [];
  const recentFailedRequests = [];
  const draftNotes = new Map();
  const pinNodesById = new Map();
  const HL = {{ rect: null, snapRaf: 0 }};

  const bridgeStyle = document.createElement("style");
  bridgeStyle.id = "__sekans_style";
  bridgeStyle.textContent = `
    #__sekans_highlight {{
      position: fixed; left: 0; top: 0; width: 0; height: 0;
      z-index: 2147483644; pointer-events: none; opacity: 0;
      contain: layout style;
      transition: opacity 90ms linear, transform 120ms cubic-bezier(0.22, 1, 0.36, 1);
    }}
    #__sekans_highlight[data-on="1"] {{ opacity: 1; will-change: transform; }}
    #__sekans_highlight > i {{
      position: absolute; left: 0; top: 0; display: block; transform-origin: 0 0;
      transition: transform 120ms cubic-bezier(0.22, 1, 0.36, 1);
    }}
    #__sekans_highlight[data-on="1"] > i {{ will-change: transform; }}
    #__sekans_highlight.snap, #__sekans_highlight.snap > i {{ transition-duration: 0ms !important; }}
    #__sekans_highlight .h-fill {{ width: 100px; height: 100px; background: rgba(225, 29, 72, 0.08); }}
    #__sekans_highlight .h-x {{ width: 100px; height: 2px; background: #e11d48; }}
    #__sekans_highlight .h-y {{ width: 2px; height: 100px; background: #e11d48; }}
    #__sekans_tip {{
      position: fixed; left: 0; top: 0; pointer-events: none; z-index: 2147483645;
      background: rgba(22, 22, 26, 0.95); backdrop-filter: blur(8px);
      color: #f4f4f5; font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      font-size: 11px; padding: 4px 8px; border-radius: 6px;
      border: 1px solid rgba(255, 255, 255, 0.14);
      box-shadow: 0 10px 28px rgba(0, 0, 0, 0.48);
      max-width: 440px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
      opacity: 0; transition: opacity 85ms ease, transform 110ms cubic-bezier(0.22, 1, 0.36, 1);
    }}
    #__sekans_tip[data-on="1"] {{ opacity: 1; }}
    .__sk_pin_dot {{
      position: fixed; left: 0; top: 0; width: 22px; height: 22px; padding: 0;
      border-radius: 999px; background: #e11d48; color: #fff;
      border: 1.5px solid #fff;
      box-shadow: 0 0 0 1px rgba(0,0,0,0.45), 0 3px 10px rgba(0,0,0,0.35);
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      font-size: 10.5px; font-weight: 700; display: grid; place-items: center;
      pointer-events: auto; cursor: pointer;
      transition: background 220ms cubic-bezier(0.22, 1, 0.36, 1), opacity 180ms ease;
    }}
    .__sk_pin_dot.dim {{ opacity: 0.35; }}
    .__sk_pin_dot.resolved {{ background: #10b981; }}
    .__sk_pin_dot.exiting {{ opacity: 0; pointer-events: none; }}
    #__sekans_pulse {{
      position: fixed; left: 0; top: 0; pointer-events: none; z-index: 2147483646;
      border: 2px solid #e11d48; background: rgba(225, 29, 72, 0.10);
      box-shadow: 0 0 0 1px rgba(9, 9, 11, 0.45), 0 0 0 6px rgba(225, 29, 72, 0.18);
      border-radius: 6px; opacity: 0; display: none;
      transition: opacity 180ms ease-out;
    }}
    @keyframes __sk_sonar {{
      0% {{ opacity: 0.65; transform: scale(1); }}
      100% {{ opacity: 0; transform: scale(1.12); }}
    }}
    @media (prefers-reduced-motion: reduce) {{
      #__sekans_highlight, #__sekans_highlight > i, #__sekans_tip, .__sk_pin_dot, #__sekans_pulse {{
        transition-duration: 1ms !important; animation: none !important;
      }}
    }}
  `;

  const highlight = document.createElement("div");
  highlight.id = "__sekans_highlight";
  highlight.innerHTML = '<i class="h-fill"></i><i class="h-x"></i><i class="h-x"></i><i class="h-y"></i><i class="h-y"></i>';
  const [hlFill, hlTop, hlBot, hlLeft, hlRight] = highlight.children;

  const tip = document.createElement("div");
  tip.id = "__sekans_tip";

  const pinLayer = document.createElement("div");
  pinLayer.id = "__sekans_pins";
  Object.assign(pinLayer.style, {{
    position: "fixed",
    inset: "0",
    pointerEvents: "none",
    zIndex: "2147483643",
  }});

  const pulseRing = document.createElement("div");
  pulseRing.id = "__sekans_pulse";

  function ensureMounted() {{
    if (!document.body) return;
    if (!bridgeStyle.isConnected && document.head) document.head.appendChild(bridgeStyle);
    if (!highlight.isConnected) document.body.appendChild(highlight);
    if (!tip.isConnected) document.body.appendChild(tip);
    if (!pinLayer.isConnected) document.body.appendChild(pinLayer);
    if (!pulseRing.isConnected) document.body.appendChild(pulseRing);
  }}
  if (document.readyState === "loading") {{
    document.addEventListener("DOMContentLoaded", ensureMounted);
  }} else {{
    ensureMounted();
  }}

  function paintHighlight(r, immediate = false) {{
    ensureMounted();
    const prev = HL.rect;
    const far = !prev || Math.hypot(r.left - prev.left, r.top - prev.top) > Math.min(window.innerWidth, window.innerHeight) * 0.5;
    const snap = immediate || far || r.width <= 0 || r.height <= 0;
    highlight.classList.toggle("snap", snap);
    highlight.dataset.on = "1";
    const sx = Math.max(0.01, r.width / 100);
    const sy = Math.max(0.01, r.height / 100);
    highlight.style.transform = `translate3d(${{r.left}}px, ${{r.top}}px, 0)`;
    hlFill.style.transform = `scale(${{sx}}, ${{sy}})`;
    hlTop.style.transform = `scaleX(${{sx}})`;
    hlBot.style.transform = `translate3d(0, ${{Math.max(0, r.height - 2)}}px, 0) scaleX(${{sx}})`;
    hlLeft.style.transform = `scaleY(${{sy}})`;
    hlRight.style.transform = `translate3d(${{Math.max(0, r.width - 2)}}px, 0, 0) scaleY(${{sy}})`;
    HL.rect = {{ left: r.left, top: r.top, width: r.width, height: r.height }};
    if (snap) {{
      cancelAnimationFrame(HL.snapRaf);
      HL.snapRaf = requestAnimationFrame(() => requestAnimationFrame(() => highlight.classList.remove("snap")));
    }}
  }}

  function hideHighlight() {{
    delete highlight.dataset.on;
    delete tip.dataset.on;
    HL.rect = null;
    hovered = null;
    hoveredLabel = "";
    cancelAnimationFrame(HL.snapRaf);
    highlight.classList.remove("snap");
  }}

  function post(payload) {{
    try {{
      window.parent.postMessage(payload, STUDIO_ORIGIN);
    }} catch (_) {{}}
  }}

  function isEditableElement(el) {{
    if (!el || el.nodeType !== 1) return false;
    const tag = el.tagName;
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return true;
    if (el.isContentEditable) return true;
    return false;
  }}

  function redactAndCap(raw, maxLen, extraTruncated) {{
    const s = String(raw ?? "");
    const wasCapped = Boolean(extraTruncated) || s.length > 32768;
    const body = s.length > 32768 ? sekansSafeSlice(s, 32768) : s;
    return sekansSafeSlice(sekansRedactTruncated(body, wasCapped), maxLen);
  }}

  function pushBreadcrumb(kind, label) {{
    const entry = {{
      kind,
      label: redactAndCap(label || "", 180),
      url: sanitizeUrl(location.pathname),
      timestamp: new Date().toISOString(),
    }};
    recentBreadcrumbs.push(entry);
    if (recentBreadcrumbs.length > 20) recentBreadcrumbs.shift();
    post({{ type: "sekans:breadcrumb", ...entry }});
  }}

  const IGNORED_COMPONENTS = new Set([
    "Fragment", "Suspense", "StrictMode", "Provider", "Consumer", "ContextProvider",
    "Outlet", "Match", "Matches", "MatchInner", "CatchBoundary", "CatchBoundaryImpl",
    "RouterProvider", "RouterContextProvider", "QueryClientProvider", "InnerWrap",
    "InnerLayoutRouter", "OuterLayoutRouter", "RenderFromTemplateContext",
    "ScrollAndFocusHandler", "RedirectBoundary", "RedirectErrorBoundary",
    "NotFoundBoundary", "NotFoundErrorBoundary", "HotReload", "AppRouter",
    "LayoutRouter", "ErrorBoundary", "ErrorBoundaryHandler", "TemplateContext",
    "Slot", "SlotClone", "Primitive", "ForwardRef", "Memo", "Portal", "Presence"
  ]);

  function getFiber(el) {{
    let cur = el;
    while (cur && cur.nodeType === 1) {{
      const keys = Object.keys(cur);
      const fk = keys.find(k => k.startsWith("__reactFiber$") || k.startsWith("__reactInternalInstance$"));
      if (fk && cur[fk]) return cur[fk];
      cur = cur.parentElement;
    }}
    return null;
  }}

  function componentNameOf(fiber) {{
    if (!fiber) return null;
    const t = fiber.type || fiber.elementType;
    if (!t || typeof t === "string") return null;
    if (typeof t === "function") return t.displayName || t.name || null;
    if (typeof t === "object") {{
      if (t.displayName) return t.displayName;
      if (t.render && (t.render.displayName || t.render.name)) return t.render.displayName || t.render.name;
      if (t.type && (t.type.displayName || t.type.name)) return t.type.displayName || t.type.name;
    }}
    return null;
  }}

  function parseReact19DebugStack(stackObj) {{
    const text = typeof stackObj === "string" ? stackObj : (stackObj?.stack || "");
    if (!text) return "";
    const lines = text.split("\n");
    for (const line of lines) {{
      if (line.includes("node_modules") || line.includes("react-dom") || line.includes("__sekans")) continue;
      const m = line.match(/(?:https?:\/\/[^/\s]+)?(\/[^\s):]+:\d+(?::\d+)?)/);
      if (m && m[1]) return m[1];
    }}
    return "";
  }}

  const SAFE_PROP_KEYS = [
    "variant", "size", "color", "status", "type", "role", "href", "to",
    "disabled", "loading", "active", "open", "selected", "checked",
    "name", "id", "placeholder", "aria-label", "data-testid"
  ];

  function summarizeProps(fiber) {{
    const p = fiber?.memoizedProps;
    if (!p || typeof p !== "object") return "";
    const out = [];
    for (const k of SAFE_PROP_KEYS) {{
      const v = p[k];
      if (v === undefined || v === null || v === false || v === "") continue;
      if (typeof v === "string") {{
        const cleanVal = (k === "href" || k === "to") ? sanitizeUrl(v) : redactAndCap(v, 42);
        out.push(`${{k}}="${{cleanVal.slice(0, 42)}}"`);
      }}
      else if (typeof v === "number" || typeof v === "boolean") out.push(`${{k}}=${{v}}`);
      if (out.length >= 5) break;
    }}
    return out.join(" ");
  }}

  function inspectReact(el) {{
    let fiber = getFiber(el);
    const names = [];
    let sourceLocation = "";
    let componentProps = "";
    let steps = 0;
    while (fiber && steps < 60) {{
      const name = componentNameOf(fiber);
      if (name && !IGNORED_COMPONENTS.has(name) && !name.startsWith("_") && name.length > 1) {{
        if (!names.length || names[names.length - 1] !== name) {{
          names.push(name);
          if (!componentProps) componentProps = summarizeProps(fiber);
        }}
      }}
      if (!sourceLocation) {{
        const src = fiber._debugSource || fiber._debugOwner?._debugSource;
        if (src && src.fileName) {{
          sourceLocation = src.fileName + (src.lineNumber ? ":" + src.lineNumber : "");
        }} else if (fiber._debugStack || fiber._debugOwner?._debugStack) {{
          sourceLocation = parseReact19DebugStack(fiber._debugStack || fiber._debugOwner?._debugStack);
        }}
      }}
      fiber = fiber.return;
      steps++;
    }}
    const stack = names.slice(0, 5).reverse().map(n => `<${{n}}>`).join(" › ");
    return {{
      componentName: names[0] || "",
      componentStack: stack,
      componentProps,
      sourceLocation,
    }};
  }}

  function isEditableOrFormControl(el) {{
    if (!el) return false;
    const elem = el.nodeType === 1 ? el : el.parentElement;
    if (!elem || elem.nodeType !== 1) return false;
    const tag = elem.tagName.toLowerCase();
    if (tag === "input" || tag === "textarea" || tag === "select" || elem.isContentEditable) return true;
    const ce = elem.getAttribute?.("contenteditable");
    if (ce !== null && ce !== undefined && ce.toLowerCase() !== "false") return true;
    return Boolean(elem.closest?.('input, textarea, select, [contenteditable=""], [contenteditable="true"], [contenteditable="plaintext-only"]'));
  }}

  function hasEditableContent(el) {{
    if (!el || el.nodeType !== 1) return false;
    if (isEditableOrFormControl(el)) return true;
    return Boolean(el.querySelector?.('input, textarea, select, [contenteditable=""], [contenteditable="true"], [contenteditable="plaintext-only"]'));
  }}

  const SAFE_HTML_ATTRS = new Set([
    "id", "class", "role", "type", "name", "href", "src", "aria-label", "placeholder",
    "data-testid", "data-test", "title", "alt", "disabled", "checked", "selected",
    "aria-expanded", "aria-selected", "aria-current", "aria-checked", "aria-disabled"
  ]);

  function sanitizeCloneTree(root) {{
    const stripNode = (node) => {{
      if (!node || node.nodeType !== 1) return;
      const tag = node.tagName.toLowerCase();
      if (tag === "svg") {{ node.innerHTML = ""; }}
      if (tag === "script" || tag === "style") {{ node.remove(); return; }}
      const ce = node.getAttribute?.("contenteditable");
      const nodeEditable = (ce !== null && ce !== undefined && ce.toLowerCase() !== "false");
      if (tag === "input" || tag === "textarea" || tag === "select" || nodeEditable) {{
        node.removeAttribute("value");
        if (tag === "textarea" || nodeEditable) node.textContent = "";
      }}
      if (node.attributes) {{
        for (const attr of Array.from(node.attributes)) {{
          const name = attr.name.toLowerCase();
          if (!SAFE_HTML_ATTRS.has(name)) {{
            node.removeAttribute(attr.name);
          }} else if ((name === "href" || name === "src") && attr.value) {{
            node.setAttribute(attr.name, sanitizeUrl(attr.value));
          }} else if ((name === "id" || name === "class") && attr.value) {{
            if (sekansRedactText(attr.value) !== attr.value) {{
              node.removeAttribute(attr.name);
            }}
          }} else if (attr.value) {{
            node.setAttribute(attr.name, sekansRedactText(attr.value));
          }}
        }}
      }}
      for (const child of Array.from(node.childNodes || [])) {{
        if (child.nodeType === 3 && child.nodeValue) {{
          child.nodeValue = sekansRedactText(child.nodeValue);
        }} else if (child.nodeType === 1) {{
          stripNode(child);
        }}
      }}
    }};
    stripNode(root);
  }}

  function compactHtml(el) {{
    if (!el || el.nodeType !== 1) return "";
    if (isEditableOrFormControl(el)) {{
      const tag = el.tagName.toLowerCase();
      return `<${{tag}} />`;
    }}
    try {{
      const clone = el.cloneNode(true);
      sanitizeCloneTree(clone);
      return redactAndCap(clone.outerHTML.replace(/\s+/g, " ").trim(), 420);
    }} catch (_) {{
      return "";
    }}
  }}

  function escapeAttrVal(v) {{
    return String(v).replace(/\\/g, "\\\\").replace(/"/g, '\\"');
  }}

  function cssSelector(el) {{
    if (!el || el.nodeType !== 1) return "";
    if (el.id && !el.id.startsWith("__sekans") && sekansRedactText(el.id) === el.id) {{
      return "#" + CSS.escape(el.id);
    }}
    const stableAttrs = ["data-testid", "data-test", "name", "aria-label"];
    const parts = [];
    let cur = el;
    let depth = 0;
    while (cur && cur.nodeType === 1 && depth < 5) {{
      let seg = cur.tagName.toLowerCase();
      let matchedStable = false;
      if (cur.getAttribute) {{
        for (const attr of stableAttrs) {{
          const val = cur.getAttribute(attr);
          if (val && val.trim()) {{
            if (sekansRedactText(val.trim()) !== val.trim()) continue;
            seg += `[${{attr}}="${{escapeAttrVal(val.trim().slice(0, 48))}}"]`;
            parts.unshift(seg);
            matchedStable = true;
            break;
          }}
        }}
      }}
      if (matchedStable) {{
        const candidate = parts.join(" > ");
        try {{
          if (document.querySelectorAll(candidate).length === 1) return candidate;
        }} catch (_) {{
          return candidate;
        }}
        cur = cur.parentElement;
        depth++;
        continue;
      }}
      const rawClassAttr = (cur.getAttribute?.("class") || Array.from(cur.classList || []).join(" ")).trim();
      if (cur.classList && cur.classList.length && (!rawClassAttr || sekansRedactText(rawClassAttr) === rawClassAttr)) {{
        const cls = Array.from(cur.classList)
          .filter(c => !c.startsWith("__sekans") && c.length < 32 && !c.includes(":") && sekansRedactText(c) === c)
          .slice(0, 2);
        if (cls.length) seg += "." + cls.map(c => CSS.escape(c)).join(".");
      }}
      const parent = cur.parentElement;
      if (parent) {{
        const siblings = Array.from(parent.children).filter(c => c.tagName === cur.tagName);
        if (siblings.length > 1) {{
          seg += `:nth-of-type(${{siblings.indexOf(cur) + 1}})`;
        }}
      }}
      parts.unshift(seg);
      cur = cur.parentElement;
      depth++;
    }}
    return parts.join(" > ");
  }}

  function closeCtxMenu() {{
    if (activeCtxMenu) {{
      activeCtxMenu.remove();
      activeCtxMenu = null;
    }}
  }}

  function closePopover(discardDraft = false) {{
    closeCtxMenu();
    if (activePopover) {{
      const ta = activePopover.querySelector("#__sk_note");
      if (!discardDraft && activePopoverKey && ta && ta.value.trim()) {{
        draftNotes.set(activePopoverKey, ta.value);
      }} else if (discardDraft && activePopoverKey) {{
        draftNotes.delete(activePopoverKey);
      }}
      activePopover.remove();
      activePopover = null;
      activePopoverKey = "";
    }}
  }}

  function buildInfo(el, clientX, clientY, selectedText = "") {{
    const rc = inspectReact(el);
    const sensitive = hasEditableContent(el);
    const rawText = sensitive
      ? (el.getAttribute?.("placeholder") || el.getAttribute?.("aria-label") || "").trim()
      : (selectedText || el.innerText || el.getAttribute?.("aria-label") || "").trim();
    const safeText = redactAndCap(rawText, 140);
    return {{
      x: Math.max(0, Math.min(1, clientX / Math.max(1, window.innerWidth))),
      y: Math.max(0, Math.min(1, clientY / Math.max(1, window.innerHeight))),
      selector: sekansRedactText(cssSelector(el)),
      tag: el.tagName.toLowerCase(),
      text: safeText,
      componentStack: rc.componentStack || "",
      componentProps: redactAndCap(rc.componentProps || "", 400),
      sourceLocation: rc.sourceLocation || "",
      htmlSnippet: compactHtml(el),
      url: sanitizeUrl(location.pathname),
      breadcrumbs: recentBreadcrumbs.slice(-8).map(b => sekansRedactText(`[${{b.kind}}] ${{b.label}}`)),
      failedRequests: recentFailedRequests.slice(-5).map(r => sekansRedactText(r)),
    }};
  }}

  function formatGrabContext(info, note = "") {{
    const cleanNote = sekansRedactText((note || "").trim());
    const assembled = [
      `Component: ${{info.componentStack || info.tag}}`,
      info.componentProps ? `Props: ${{info.componentProps}}` : null,
      info.sourceLocation ? `Source: ${{info.sourceLocation}}` : null,
      `URL: ${{sanitizeUrl(info.url)}}`,
      `Selector: ${{info.selector}}`,
      info.text ? `Text: "${{info.text}}"` : null,
      info.htmlSnippet ? `HTML: ${{info.htmlSnippet}}` : null,
      info.failedRequests?.length ? `Failed HTTP: ${{info.failedRequests.join(" | ")}}` : null,
      cleanNote ? `Note: ${{cleanNote}}` : null,
    ].filter(Boolean).join("\n");
    return sekansRedactText(assembled);
  }}

  function openInlinePopover(rect, info, defaultNote = "") {{
    closePopover(false);
    ensureMounted();
    const pop = document.createElement("div");
    pop.id = "__sekans_popover";
    const popW = Math.min(360, window.innerWidth - 20);
    const left = Math.max(10, Math.min(window.innerWidth - popW - 10, rect.left));
    const preferBelow = rect.bottom + 220 < window.innerHeight;
    const top = preferBelow ? rect.bottom + 8 : Math.max(10, rect.top - 220);
    const originX = Math.max(16, Math.min(popW - 16, (rect.left + rect.width / 2) - left));
    const originY = preferBelow ? "0%" : "100%";
    Object.assign(pop.style, {{
      position: "fixed",
      left: left + "px",
      top: top + "px",
      width: popW + "px",
      zIndex: "2147483647",
      background: "rgba(22, 22, 26, 0.96)",
      backdropFilter: "blur(12px)",
      color: "#f4f4f5",
      border: "1px solid rgba(255,255,255,0.16)",
      borderRadius: "10px",
      padding: "10px",
      boxShadow: "0 18px 48px rgba(0,0,0,0.62)",
      fontFamily: "-apple-system, BlinkMacSystemFont, Inter, sans-serif",
      fontSize: "12px",
      transformOrigin: `${{originX}}px ${{originY}}`,
      opacity: "0",
      transform: `translate3d(0, ${{preferBelow ? -4 : 4}}px, 0) scale(0.96)`,
      transition: "opacity 150ms cubic-bezier(0.22, 1, 0.36, 1), transform 170ms cubic-bezier(0.22, 1, 0.36, 1)",
    }});

    const compLine = info.componentStack || `<${{info.tag || "element"}}>`;
    pop.innerHTML = `
      <div style="display:flex;align-items:center;justify-content:space-between;gap:6px;margin-bottom:5px">
        <div id="__sk_comp" style="font-family:ui-monospace,monospace;font-size:11px;color:#60a5fa;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;font-weight:600"></div>
        <button type="button" id="__sk_close" style="background:transparent;border:none;color:#71717a;cursor:pointer;font-size:14px;padding:0 4px">✕</button>
      </div>
      <div id="__sk_src" style="display:none;font-family:ui-monospace,monospace;font-size:10px;color:#71717a;margin-bottom:4px;overflow:hidden;text-overflow:ellipsis"></div>
      <div id="__sk_props" style="display:none;font-family:ui-monospace,monospace;font-size:10px;color:#a1a1aa;margin-bottom:6px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap"></div>
      <textarea id="__sk_note" spellcheck="false" style="width:100%;box-sizing:border-box;min-height:64px;resize:vertical;background:#09090b;color:#f4f4f5;border:1px solid rgba(255,255,255,0.12);border-radius:7px;padding:8px 9px;font:inherit;outline:none"></textarea>
      <div style="display:flex;gap:6px;margin-top:8px;align-items:center">
        <button type="button" id="__sk_pin" style="flex:1;background:#1c1c20;color:#f4f4f5;border:1px solid rgba(255,255,255,0.14);border-radius:6px;padding:6px 8px;cursor:pointer;font-size:11.5px;font-weight:600">Drop Pin</button>
        <button type="button" id="__sk_agent" style="flex:1;background:#f4f4f5;color:#09090b;border:1px solid #f4f4f5;border-radius:6px;padding:6px 8px;cursor:pointer;font-size:11.5px;font-weight:600"></button>
        <button type="button" id="__sk_copy" title="Copy Grab context" style="background:transparent;color:#a1a1aa;border:1px solid rgba(255,255,255,0.1);border-radius:6px;padding:6px 8px;cursor:pointer;font-size:11px">Copy</button>
      </div>
    `;
    document.body.appendChild(pop);
    activePopover = pop;
    activePopoverKey = `${{sanitizeUrl(location.pathname)}}|${{info.selector || ""}}`;
    requestAnimationFrame(() => {{
      pop.style.opacity = "1";
      pop.style.transform = "translate3d(0, 0, 0) scale(1)";
    }});

    const compEl = pop.querySelector("#__sk_comp");
    compEl.textContent = compLine;
    compEl.title = compLine;
    if (info.sourceLocation) {{
      const srcEl = pop.querySelector("#__sk_src");
      srcEl.style.display = "block";
      srcEl.textContent = info.sourceLocation;
    }}
    if (info.componentProps) {{
      const propsEl = pop.querySelector("#__sk_props");
      propsEl.style.display = "block";
      propsEl.textContent = info.componentProps;
    }}
    const ta = pop.querySelector("#__sk_note");
    ta.placeholder = `Your note… (Enter: Pin · ⌘Enter: ${{dispatchActionLabel}})`;
    const agentBtn = pop.querySelector("#__sk_agent");
    agentBtn.textContent = dispatchActionLabel;
    const savedDraft = draftNotes.get(activePopoverKey) || "";
    if (defaultNote) ta.value = defaultNote;
    else if (savedDraft) ta.value = savedDraft;
    const submit = (action) => {{
      const note = (ta.value || "").trim();
      if (!note) {{ ta.focus(); return; }}
      draftNotes.delete(activePopoverKey);
      post({{ type: "sekans:inline-submit", action, note, ...info }});
      closePopover(true);
    }};
    pop.querySelector("#__sk_close").onclick = () => closePopover(false);
    pop.querySelector("#__sk_pin").onclick = () => submit("pin");
    agentBtn.onclick = () => submit("agent");
    pop.querySelector("#__sk_copy").onclick = async () => {{
      const grabText = formatGrabContext(info, ta.value);
      const copyBtn = pop.querySelector("#__sk_copy");
      try {{
        if (!navigator.clipboard?.writeText) throw new Error("clipboard unavailable");
        await navigator.clipboard.writeText(grabText);
        copyBtn.textContent = "Copied ✓";
      }} catch (_) {{
        post({{ type: "sekans:copy-request", text: grabText }});
        copyBtn.textContent = "Sent";
      }}
    }};
    ta.addEventListener("keydown", (e) => {{
      if (e.isComposing) return;
      if (e.key === "Escape") {{ e.preventDefault(); closePopover(false); }}
      else if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {{ e.preventDefault(); submit("agent"); }}
      else if (e.key === "Enter" && !e.shiftKey) {{ e.preventDefault(); submit("pin"); }}
    }});
    requestAnimationFrame(() => ta.focus({{ preventScroll: true }}));
  }}

  function openContextMenu(clientX, clientY, el, selectedText) {{
    closeCtxMenu();
    ensureMounted();
    const rect = el.getBoundingClientRect();
    const info = buildInfo(el, clientX, clientY, selectedText);
    const menu = document.createElement("div");
    menu.id = "__sekans_ctxmenu";
    const menuW = 230;
    const left = Math.max(8, Math.min(window.innerWidth - menuW - 8, clientX));
    const top = Math.max(8, Math.min(window.innerHeight - 135, clientY));
    Object.assign(menu.style, {{
      position: "fixed",
      left: left + "px",
      top: top + "px",
      width: menuW + "px",
      zIndex: "2147483647",
      background: "rgba(22, 22, 26, 0.96)",
      backdropFilter: "blur(12px)",
      color: "#f4f4f5",
      border: "1px solid rgba(255,255,255,0.16)",
      borderRadius: "9px",
      padding: "4px",
      boxShadow: "0 16px 40px rgba(0,0,0,0.62)",
      fontFamily: "-apple-system, BlinkMacSystemFont, Inter, sans-serif",
      fontSize: "12px",
      display: "flex",
      flexDirection: "column",
      gap: "2px",
      transformOrigin: "top left",
      opacity: "0",
      transform: "scale(0.96) translate3d(0, -3px, 0)",
      transition: "opacity 120ms cubic-bezier(0.22, 1, 0.36, 1), transform 140ms cubic-bezier(0.22, 1, 0.36, 1)",
    }});
    const headLabel = (info.componentStack || `<${{info.tag}}>`).slice(0, 34);
    const btnStyle = "text-align:left;background:transparent;color:#e4e4e7;border:none;border-radius:5px;padding:6px 8px;cursor:pointer;font:inherit;display:flex;align-items:center;gap:7px;";
    menu.innerHTML = `
      <div style="font-family:ui-monospace,monospace;font-size:10px;color:#60a5fa;padding:4px 8px 6px;border-bottom:1px solid rgba(255,255,255,0.08);white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${{headLabel.replace(/</g,'&lt;').replace(/>/g,'&gt;')}}</div>
      <button type="button" id="__sk_ctx_pin" style="${{btnStyle}}">Drop Pin / Note</button>
      <button type="button" id="__sk_ctx_copy" style="${{btnStyle}}">Copy Grab Context</button>
      <div style="font-size:10px;color:#71717a;padding:4px 8px 2px;border-top:1px solid rgba(255,255,255,0.08)">Browser menu: Shift + Right-Click</div>
    `;
    menu.querySelectorAll("button").forEach(b => {{
      b.onmouseenter = () => {{ b.style.background = "#222226"; }};
      b.onmouseleave = () => {{ b.style.background = "transparent"; }};
    }});
    document.body.appendChild(menu);
    activeCtxMenu = menu;
    requestAnimationFrame(() => {{
      menu.style.opacity = "1";
      menu.style.transform = "scale(1) translate3d(0, 0, 0)";
    }});

    menu.querySelector("#__sk_ctx_pin").onclick = () => {{
      closeCtxMenu();
      post({{ type: "sekans:picked", ...info }});
      const safeSel = redactAndCap(selectedText || "", 80);
      const prefix = safeSel ? `"${{safeSel}}" — ` : "";
      openInlinePopover(rect, info, prefix);
    }};
    menu.querySelector("#__sk_ctx_copy").onclick = () => {{
      const grabText = formatGrabContext(info);
      post({{ type: "sekans:copy-request", text: grabText }});
      closeCtxMenu();
    }};
  }}

  document.addEventListener("contextmenu", (ev) => {{
    if (ev.shiftKey) return;
    if (activePopover && activePopover.contains(ev.target)) return;
    ev.preventDefault();
    const el = document.elementFromPoint(ev.clientX, ev.clientY);
    if (!el || el.id?.startsWith("__sekans")) return;
    const selObj = window.getSelection?.();
    const selInEditable = isEditableOrFormControl(selObj?.anchorNode) || isEditableOrFormControl(selObj?.focusNode) || hasEditableContent(el);
    const sel = selInEditable ? "" : (selObj?.toString() || "").trim();
    openContextMenu(ev.clientX, ev.clientY, el, sel);
  }}, true);

  function setPickMode(active) {{
    pickMode = !!active;
    ensureMounted();
    document.documentElement.style.cursor = pickMode ? "crosshair" : "";
    if (!pickMode) {{
      hideHighlight();
    }}
  }}

  function normalizePath(u) {{
    if (!u) return "";
    try {{
      const parsed = new URL(u, location.origin);
      return parsed.pathname + parsed.search;
    }} catch (_) {{
      return String(u).split("#")[0];
    }}
  }}

  function showFocusPulseAt(left, top, width, height, mySeq) {{
    if (mySeq !== focusSeq) return;
    Object.assign(pulseRing.style, {{
      display: "block",
      opacity: "1",
      transform: `translate3d(${{Math.max(4, left)}}px, ${{Math.max(4, top)}}px, 0)`,
      width: Math.max(20, width) + "px",
      height: Math.max(20, height) + "px",
    }});
    setTimeout(() => {{
      if (mySeq !== focusSeq) return;
      pulseRing.style.opacity = "0";
    }}, 900);
    setTimeout(() => {{
      if (mySeq !== focusSeq) return;
      pulseRing.style.display = "none";
      for (const dot of pinNodesById.values()) dot.classList.remove("dim");
    }}, 1120);
  }}

  function waitScrollSettle(target, cb, mySeq) {{
    let stable = 0;
    let lastTop = null;
    const deadline = performance.now() + 450;
    const tick = () => {{
      if (mySeq !== focusSeq) return;
      const r = target.getBoundingClientRect();
      if (lastTop !== null && Math.abs(r.top - lastTop) < 0.5) stable++;
      else stable = 0;
      lastTop = r.top;
      if (stable >= 2 || performance.now() >= deadline) {{
        cb(r);
      }} else {{
        requestAnimationFrame(tick);
      }}
    }};
    requestAnimationFrame(tick);
  }}

  function focusPinOnPage(pin, seq = 0) {{
    ensureMounted();
    const mySeq = seq || ++focusSeq;
    focusSeq = mySeq;
    for (const [pid, dot] of pinNodesById.entries()) {{
      dot.classList.toggle("dim", Boolean(pin?.id && pid !== pin.id));
    }}
    let target = null;
    if (pin?.selector) {{
      try {{ target = document.querySelector(pin.selector); }} catch (_) {{}}
    }}
    if (target) {{
      const curR = target.getBoundingClientRect();
      const inView = curR.top >= 24 && curR.bottom <= window.innerHeight - 24 && curR.left >= 0 && curR.right <= window.innerWidth;
      if (inView) {{
        showFocusPulseAt(curR.left - 3, curR.top - 3, curR.width + 6, curR.height + 6, mySeq);
      }} else {{
        const reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
        target.scrollIntoView({{ behavior: reduced ? "auto" : "smooth", block: "center", inline: "nearest" }});
        waitScrollSettle(target, (r) => {{
          showFocusPulseAt(r.left - 3, r.top - 3, r.width + 6, r.height + 6, mySeq);
        }}, mySeq);
      }}
    }} else if (typeof pin?.x === "number" && typeof pin?.y === "number") {{
      const px = pin.x * window.innerWidth;
      const py = pin.y * window.innerHeight;
      showFocusPulseAt(px - 18, py - 18, 36, 36, mySeq);
    }}
  }}

  function renderPins(pins) {{
    ensureMounted();
    if (Array.isArray(pins)) allScreenPins = pins;
    const curPath = normalizePath(location.pathname);
    const activeIds = new Set();

    (allScreenPins || []).forEach((p, idx) => {{
      if (p.page_url && normalizePath(p.page_url) !== curPath) return;
      if (p.resolved) {{
        // Morph previously visible open pin badge to emerald ✓ and fade out smoothly
        const existing = pinNodesById.get(p.id);
        if (existing && !existing.dataset.resolving) {{
          existing.dataset.resolving = "1";
          existing.classList.add("resolved");
          existing.textContent = "✓";
          setTimeout(() => existing.classList.add("exiting"), 560);
          setTimeout(() => {{
            existing.remove();
            if (pinNodesById.get(p.id) === existing) pinNodesById.delete(p.id);
          }}, 780);
        }}
        return;
      }}
      let px = null;
      let py = null;
      if (p.selector) {{
        try {{
          const target = document.querySelector(p.selector);
          if (!target) return;
          const r = target.getBoundingClientRect();
          if (r.width === 0 && r.height === 0) return;
          if (r.bottom < 0 || r.top > window.innerHeight || r.right < 0 || r.left > window.innerWidth) return;
          px = Math.max(12, Math.min(window.innerWidth - 12, r.right - 4));
          py = Math.max(12, Math.min(window.innerHeight - 12, r.top + 4));
        }} catch (_) {{
          if (typeof p.x === "number" && typeof p.y === "number") {{
            px = p.x * window.innerWidth;
            py = p.y * window.innerHeight;
          }}
        }}
      }} else if (typeof p.x === "number" && typeof p.y === "number") {{
        px = p.x * window.innerWidth;
        py = p.y * window.innerHeight;
      }}
      if (px === null || py === null) return;
      activeIds.add(p.id);
      let dot = pinNodesById.get(p.id);
      if (!dot) {{
        dot = document.createElement("button");
        dot.type = "button";
        dot.className = "__sk_pin_dot";
        dot.dataset.sekansPin = p.id;
        dot.addEventListener("click", (ev) => {{
          ev.preventDefault();
          ev.stopPropagation();
          post({{ type: "sekans:select-pin", pinId: p.id }});
          focusPinOnPage(p);
        }});
        pinLayer.appendChild(dot);
        pinNodesById.set(p.id, dot);
      }}
      delete dot.dataset.resolving;
      dot.classList.remove("resolved", "exiting");
      dot.textContent = String(idx + 1);
      dot.title = `Pin #${{idx + 1}}`;
      dot.style.transform = `translate3d(${{px - 11}}px, ${{py - 11}}px, 0)`;
    }});

    for (const [pid, dot] of Array.from(pinNodesById.entries())) {{
      if (!activeIds.has(pid) && !dot.dataset.resolving) {{
        dot.remove();
        pinNodesById.delete(pid);
      }}
    }}
  }}

  function scheduleRenderPins() {{
    if (pinRaf || !allScreenPins.length) return;
    pinRaf = requestAnimationFrame(() => {{
      pinRaf = 0;
      renderPins();
      if (pickMode && hovered && hovered.isConnected) {{
        paintHighlight(hovered.getBoundingClientRect(), true);
      }}
    }});
  }}
  window.addEventListener("scroll", scheduleRenderPins, true);
  window.addEventListener("resize", scheduleRenderPins);

  document.addEventListener("mousemove", (ev) => {{
    const active = pickMode || ev.altKey;
    if (!active) {{
      if (!pickMode && highlight.dataset.on === "1") hideHighlight();
      return;
    }}
    if (activePopover && activePopover.contains(ev.target)) return;
    pendingMove = {{ x: ev.clientX, y: ev.clientY }};
    if (moveRaf) return;
    moveRaf = requestAnimationFrame(() => {{
      moveRaf = 0;
      if (!pendingMove) return;
      const {{ x, y }} = pendingMove;
      pendingMove = null;
      const el = document.elementFromPoint(x, y);
      if (!el || el === highlight || el === tip || el.id?.startsWith("__sekans") || el.dataset?.sekansPin || (activePopover && activePopover.contains(el))) return;
      const rect = el.getBoundingClientRect();
      paintHighlight(rect, false);
      if (el !== hovered) {{
        hovered = el;
        const rc = inspectReact(el);
        const sel = cssSelector(el);
        hoveredLabel = rc.componentName
          ? `<${{rc.componentName}}> · ${{el.tagName.toLowerCase()}}${{rc.sourceLocation ? " (" + rc.sourceLocation.split("/").slice(-2).join("/") + ")" : ""}}`
          : (sel || el.tagName.toLowerCase());
        tip.textContent = hoveredLabel;
      }}
      const tx = Math.min(window.innerWidth - 320, Math.max(8, rect.left));
      const ty = rect.top > 36 ? rect.top - 28 : Math.min(window.innerHeight - 28, rect.bottom + 8);
      tip.style.transform = `translate3d(${{tx}}px, ${{ty}}px, 0)`;
      tip.dataset.on = "1";
    }});
  }}, true);

  document.addEventListener("click", (ev) => {{
    if (activeCtxMenu && activeCtxMenu.contains(ev.target)) return;
    closeCtxMenu();
    if (activePopover && activePopover.contains(ev.target)) return;
    if (ev.target?.dataset?.sekansPin) return;
    const active = pickMode || ev.altKey;
    if (!active) {{
      if (activePopover) closePopover();
      // Record lightweight user click breadcrumb
      const clicked = ev.target?.closest?.("button, a, [role='button'], input, select, label") || ev.target;
      if (clicked && clicked.nodeType === 1 && !clicked.id?.startsWith("__sekans")) {{
        const rc = inspectReact(clicked);
        const sensitive = hasEditableContent(clicked) || hasEditableContent(ev.target);
        const rawTxt = sensitive
          ? (clicked.getAttribute?.("aria-label") || clicked.getAttribute?.("name") || "").trim()
          : (clicked.innerText || clicked.getAttribute?.("aria-label") || clicked.getAttribute?.("name") || "").trim();
        const txt = redactAndCap(rawTxt, 48);
        const who = rc.componentName ? `<${{rc.componentName}}>` : clicked.tagName.toLowerCase();
        pushBreadcrumb("click", `${{who}}${{txt ? ` "${{txt}}"` : ""}}`);
      }}
      return;
    }}
    ev.preventDefault();
    ev.stopPropagation();
    const el = hovered || document.elementFromPoint(ev.clientX, ev.clientY);
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const info = buildInfo(el, ev.clientX, ev.clientY);
    setPickMode(false);
    post({{ type: "sekans:picked", ...info }});
    openInlinePopover(rect, info);
  }}, true);

  // Input / form breadcrumbs (redacting sensitive values)
  document.addEventListener("change", (ev) => {{
    const el = ev.target;
    if (!el || el.nodeType !== 1 || el.id?.startsWith("__sekans")) return;
    if (activePopover && activePopover.contains(el)) return;
    const tag = el.tagName.toLowerCase();
    if (tag !== "input" && tag !== "select" && tag !== "textarea") return;
    const type = (el.type || "").toLowerCase();
    const field = el.getAttribute("name") || el.getAttribute("aria-label") || el.getAttribute("placeholder") || el.id || tag;
    const valPreview = type === "checkbox" || type === "radio" ? (el.checked ? "checked" : "unchecked") : "(updated)";
    pushBreadcrumb("input", `${{field}} ${{valPreview}}`);
  }}, true);

  document.addEventListener("submit", (ev) => {{
    const f = ev.target;
    if (f && f.tagName === "FORM") {{
      const action = f.getAttribute("action") ? sanitizeUrl(f.getAttribute("action")) : "";
      pushBreadcrumb("submit", f.getAttribute("name") || f.id || action || "form");
    }}
  }}, true);

  // Forward global studio shortcuts reliably even when focus is inside the app iframe!
  document.addEventListener("keydown", (ev) => {{
    if (ev.key === "Escape") {{
      closePopover();
      if (pickMode) {{
        setPickMode(false);
        post({{ type: "sekans:pick-cancelled" }});
      }}
      return;
    }}
    if ((ev.metaKey || ev.ctrlKey) && (ev.key.toLowerCase() === "k" || ev.code === "KeyK")) {{
      ev.preventDefault();
      post({{ type: "sekans:shortcut", key: "cmd+k" }});
      return;
    }}
    if (activePopover && activePopover.contains(ev.target)) return;
    if (isEditableElement(ev.target) || isEditableElement(document.activeElement)) return;
    if (!ev.metaKey && !ev.ctrlKey && !ev.altKey && (ev.key === "p" || ev.key === "P" || ev.code === "KeyP")) {{
      ev.preventDefault();
      post({{ type: "sekans:shortcut", key: "p" }});
    }} else if (ev.altKey && !ev.metaKey && !ev.ctrlKey && ev.key === "ArrowLeft") {{
      ev.preventDefault();
      post({{ type: "sekans:shortcut", key: "prev" }});
    }} else if (ev.altKey && !ev.metaKey && !ev.ctrlKey && ev.key === "ArrowRight") {{
      ev.preventDefault();
      post({{ type: "sekans:shortcut", key: "next" }});
    }}
  }}, true);

  // Capture runtime JS errors, broken assets, console.error, fetch & XHR network calls
  window.addEventListener("error", (ev) => {{
    const target = ev.target;
    if (target && target !== window && target.tagName) {{
      const src = target.src || target.href || "";
      if (src && !src.includes("__sekans")) {{
        post({{
          type: "sekans:error",
          kind: "asset",
          message: `Failed to load <${{target.tagName.toLowerCase()}}> ${{sanitizeUrl(src)}}`,
          source: sanitizeUrl(location.pathname),
        }});
      }}
      return;
    }}
    post({{
      type: "sekans:error",
      kind: "js",
      message: redactAndCap(ev.message || "Runtime error", 600),
      source: sanitizeUrl(ev.filename || "") + ":" + (ev.lineno || 0),
    }});
  }}, true);

  window.addEventListener("unhandledrejection", (ev) => {{
    post({{
      type: "sekans:error",
      kind: "promise",
      message: redactAndCap(ev.reason?.message || ev.reason || "Unhandled rejection", 600),
      source: sanitizeUrl(location.pathname),
    }});
  }});

  function sanitizeConsoleValue(val, depth = 0, seen = new WeakSet()) {{
    if (val === null || val === undefined) return val;
    if (typeof val === "string") {{
      const t = val.trim();
      if (depth < 4 && t.length > 1 && t.length <= 16384 && (t[0] === "{{" || t[0] === "[")) {{
        try {{
          const parsed = JSON.parse(t);
          if (parsed && typeof parsed === "object") {{
            return JSON.stringify(sanitizeConsoleValue(parsed, depth + 1, seen));
          }}
        }} catch (_) {{}}
      }}
      const wasCapped = val.length > 32768;
      return sekansRedactTruncated(wasCapped ? sekansSafeSlice(val, 32768) : val, wasCapped);
    }}
    if (typeof val !== "object") return val;
    if (val instanceof Error || (typeof val.message === "string" && typeof val.name === "string")) {{
      const errTitle = val.name ? `${{val.name}}: ${{val.message}}` : val.message;
      return sekansRedactText(errTitle);
    }}
    if (depth >= 6 || seen.has(val)) return "[...]";
    seen.add(val);
    if (Array.isArray(val)) {{
      return val.slice(0, 32).map(item => sanitizeConsoleValue(item, depth + 1, seen));
    }}
    const out = Object.create(null);
    const nextSuffix = Object.create(null);
    for (const key of Object.keys(val).slice(0, 32)) {{
      const safeBase = sekansRedactText(key);
      let safeKey = safeBase;
      if (Object.prototype.hasOwnProperty.call(out, safeKey)) {{
        let n = nextSuffix[safeBase] || 2;
        while (Object.prototype.hasOwnProperty.call(out, `${{safeBase}} [${{n}}]`)) n++;
        safeKey = `${{safeBase}} [${{n}}]`;
        nextSuffix[safeBase] = n + 1;
      }}
      out[safeKey] = sekansIsSensitiveFieldKey(key)
        ? "[REDACTED]"
        : sanitizeConsoleValue(val[key], depth + 1, seen);
    }}
    return out;
  }}

  const origError = console.error.bind(console);
  console.error = function (...args) {{
    try {{
      let rendered = "";
      let lastNonWsIdx = -1;
      let wasTruncated = false;
      const appendChunk = (chunk) => {{
        if (!chunk) return;
        const rem = 32768 - rendered.length;
        if (rem <= 0) {{
          wasTruncated = true;
          return;
        }}
        const add = chunk.length > rem ? (wasTruncated = true, sekansSafeSlice(chunk, rem)) : chunk;
        const base = rendered.length;
        rendered += add;
        for (let idx = add.length - 1; idx >= 0; idx--) {{
          if (!sekansIsWs(add[idx])) {{
            lastNonWsIdx = base + idx;
            break;
          }}
        }}
      }};
      const formatArg = (a) => {{
        if (typeof a === "string") {{
          if (a.length > 32768) {{
            wasTruncated = true;
            return sekansRedactTruncated(sekansSafeSlice(a, 32768), true);
          }}
          return a;
        }}
        const safe = sanitizeConsoleValue(a);
        if (typeof safe === "string") return safe;
        return safe === undefined ? "undefined" : JSON.stringify(safe);
      }};
      const isShortSensitiveTail = () => {{
        if (lastNonWsIdx < 0) return false;
        const ch = rendered[lastNonWsIdx];
        if (ch !== ":" && ch !== "=") return false;
        const start = Math.max(0, lastNonWsIdx - 160);
        return sekansPrecededBySensitiveAssignment(rendered, start, lastNonWsIdx + 1);
      }};
      const fmtRe = /%(%|(?:[+-]?\d*(?:\.\d+)?)?[soOdifjc])/g;
      if (args.length > 1 && typeof args[0] === "string" && fmtRe.test(args[0])) {{
        fmtRe.lastIndex = 0;
        let argIdx = 1;
        let lastIdx = 0;
        const headWasTruncated = args[0].length > 32768;
        if (headWasTruncated) wasTruncated = true;
        const head = headWasTruncated ? sekansSafeSlice(args[0], 32768) : args[0];
        // Track literal and nested JSON-escaped quote depth (`"`, `\"`, `\\\"`, ...) so interpolated
        // `%s` strings stay safely escaped inside their enclosing quote before single-engine redaction.
        const qStack = [];
        const trackQuotes = (lit) => {{
          for (let i = 0; i < lit.length; i++) {{
            const c = lit[i];
            if (qStack.length === 0) {{
              if (c === '"' || c === "'" || c === "`") qStack.push(c);
            }} else if (qStack[0] === '"') {{
              if (c === "\\") {{
                let bs = 0;
                while (i + bs < lit.length && lit[i + bs] === "\\") bs++;
                if (i + bs < lit.length && lit[i + bs] === '"') {{
                  const d = qStack.length;
                  const openBs = (1 << d) - 1;
                  const closeBs = (1 << (d - 1)) - 1;
                  if (d > 1 && bs === closeBs) qStack.pop();
                  else if (d < 8 && bs === openBs) qStack.push('"');
                  i += bs;
                }} else {{
                  i += bs - 1;
                }}
              }} else if (c === '"') {{
                qStack.length = 0;
              }}
            }} else {{
              if (c === "\\") {{ i++; continue; }}
              if (c === qStack[0]) qStack.length = 0;
            }}
          }}
        }};
        let afterRedactedArg = false;
        let m;
        while ((m = fmtRe.exec(head)) !== null) {{
          const lit = head.slice(lastIdx, m.index);
          if (afterRedactedArg) {{
            const dm = lit.search(/[\s\u0085&;,"'`}}\]]/);
            if (dm >= 0) {{
              afterRedactedArg = false;
              const restLit = lit.slice(dm);
              appendChunk(restLit);
              trackQuotes(restLit);
            }}
          }} else {{
            appendChunk(lit);
            trackQuotes(lit);
          }}
          lastIdx = fmtRe.lastIndex;
          const spec = m[1];
          if (spec === "%") {{
            if (!afterRedactedArg) appendChunk("%");
          }} else if (argIdx >= args.length) {{
            if (!afterRedactedArg) appendChunk(m[0]);
          }} else {{
            const val = args[argIdx++];
            if (!spec.endsWith("c") && !afterRedactedArg) {{
              if (qStack.length === 0 && isShortSensitiveTail()) {{
                appendChunk("[REDACTED]");
                afterRedactedArg = true;
              }} else {{
                let piece = formatArg(val);
                if (qStack.length > 0 && typeof val === "string") {{
                  if (qStack[0] === '"') {{
                    for (let d = 0; d < qStack.length; d++) {{
                      piece = JSON.stringify(piece).slice(1, -1);
                    }}
                  }} else {{
                    piece = piece.replace(/\\/g, "\\\\").replaceAll(qStack[0], "\\" + qStack[0]);
                  }}
                }}
                appendChunk(piece);
              }}
            }}
          }}
          if (rendered.length >= 32768) {{
            if (lastIdx < head.length || argIdx < args.length) wasTruncated = true;
            break;
          }}
        }}
        if (rendered.length < 32768) {{
          const tailLit = head.slice(lastIdx);
          if (afterRedactedArg) {{
            const dm = tailLit.search(/[\s\u0085&;,"'`}}\]]/);
            if (dm >= 0) {{
              afterRedactedArg = false;
              appendChunk(tailLit.slice(dm));
            }}
          }} else {{
            appendChunk(tailLit);
          }}
          // When the format string was truncated, discard unmapped trailing arguments
          // whose original placeholders (potentially sensitive) may have been cut off.
          if (!headWasTruncated) {{
            for (let k = argIdx; k < args.length; k++) {{
              if (rendered.length >= 32768) {{
                wasTruncated = true;
                break;
              }}
              const piece = isShortSensitiveTail() ? "[REDACTED]" : formatArg(args[k]);
              if (rendered) appendChunk(" ");
              appendChunk(piece);
            }}
          }}
        }}
      }} else {{
        for (let k = 0; k < args.length; k++) {{
          if (rendered.length >= 32768) {{
            wasTruncated = true;
            break;
          }}
          const piece = (k > 0 && isShortSensitiveTail()) ? "[REDACTED]" : formatArg(args[k]);
          if (k > 0) appendChunk(" ");
          appendChunk(piece);
        }}
      }}
      post({{
        type: "sekans:error",
        kind: "console",
        message: redactAndCap(rendered, 400, wasTruncated),
        source: sanitizeUrl(location.pathname),
      }});
    }} catch (_) {{}}
    return origError(...args);
  }};

  function reportNetwork(entry) {{
    post({{ type: "sekans:network", ...entry }});
    if (!entry.ok) {{
      const summary = `HTTP ${{entry.status || "ERR"}} ${{entry.method}} ${{entry.url}}${{entry.error_body ? " — " + sekansSafeSlice(entry.error_body, 120) : ""}}`;
      recentFailedRequests.push(summary);
      if (recentFailedRequests.length > 10) recentFailedRequests.shift();
      post({{
        type: "sekans:error",
        kind: entry.status ? "http" : "network",
        message: summary,
        source: sanitizeUrl(location.pathname),
      }});
    }}
  }}

  async function readBoundedErrorBody(cloned) {{
    if (!CAPTURE_RESPONSE_BODY || !cloned) return "";
    try {{
      if (!cloned.body || !cloned.body.getReader) {{
        return "";
      }}
      const reader = cloned.body.getReader();
      const decoder = new TextDecoder();
      let text = "";
      let total = 0;
      let hitLimit = false;
      const limit = 2048;
      while (total < limit) {{
        const {{ done, value }} = await reader.read();
        if (done) break;
        const remaining = Math.max(0, limit - total);
        if (value.byteLength > remaining) hitLimit = true;
        const slice = value.subarray(0, remaining);
        text += decoder.decode(slice, {{ stream: true }});
        total += slice.byteLength;
        if (total >= limit) {{
          hitLimit = true;
          reader.cancel().catch(() => {{}});
          break;
        }}
      }}
      return sekansSafeSlice(sekansRedactTruncated(text, hitLimit).replace(/\s+/g, " ").trim(), 360);
    }} catch (_) {{
      return "";
    }}
  }}

  let routeEpoch = 0;
  let lastPrivateHref = String(location.href || "");
  let lastUrl = "";

  function reportUrl() {{
    const curHref = String(location.href || "");
    const cur = sanitizeUrl(location.pathname);
    const hrefChanged = Boolean(lastPrivateHref) && curHref !== lastPrivateHref;
    const pathChanged = cur !== lastUrl;

    if (hrefChanged || (pathChanged && Boolean(lastUrl))) {{
      routeEpoch += 1;
      recentBreadcrumbs.length = 0;
      recentFailedRequests.length = 0;
    }}
    lastPrivateHref = curHref;

    if (pathChanged) {{
      const prevUrl = lastUrl;
      lastUrl = cur;
      closePopover();
      post({{ type: "sekans:url", url: cur, title: document.title }});
      if (prevUrl) {{
        pushBreadcrumb("navigate", `${{prevUrl}} → ${{cur}}`);
      }}
    }} else if (hrefChanged && lastUrl) {{
      // Query-only transition: close stale popover/menu and notify Studio without sending query params
      closePopover();
      post({{ type: "sekans:route-reset" }});
    }}
    if (allScreenPins.length) renderPins();
  }}

  const origFetch = window.fetch.bind(window);
  window.fetch = async function (input, init) {{
    reportUrl();
    const reqEpoch = routeEpoch;
    const reqPageUrl = sanitizeUrl(location.pathname);
    const url = sanitizeUrl(typeof input === "string" ? input : (input?.url || ""));
    const method = (init?.method || (typeof input !== "string" && input?.method) || "GET").toUpperCase();
    const started = performance.now();
    try {{
      const res = await origFetch(input, init);
      reportUrl();
      if (reqEpoch !== routeEpoch) {{
        return res;
      }}
      const duration_ms = Math.round(performance.now() - started);
      const baseEntry = {{
        kind: "fetch",
        method,
        url,
        status: res.status,
        ok: res.status < 400,
        duration_ms,
        error_body: "",
        page_url: reqPageUrl,
      }};
      if (res.status >= 400 && CAPTURE_RESPONSE_BODY) {{
        let cloned = null;
        try {{ cloned = res.clone(); }} catch (_) {{}}
        // Never block the application fetch response while draining error excerpts
        readBoundedErrorBody(cloned).then((error_body) => {{
          reportUrl();
          if (reqEpoch === routeEpoch) reportNetwork({{ ...baseEntry, error_body }});
        }}).catch(() => {{
          reportUrl();
          if (reqEpoch === routeEpoch) reportNetwork(baseEntry);
        }});
      }} else {{
        reportNetwork(baseEntry);
      }}
      return res;
    }} catch (err) {{
      reportUrl();
      if (reqEpoch === routeEpoch) {{
        const duration_ms = Math.round(performance.now() - started);
        reportNetwork({{
          kind: "fetch",
          method,
          url,
          status: 0,
          ok: false,
          duration_ms,
          error_body: redactAndCap(err?.message || err, 200),
          page_url: reqPageUrl,
        }});
      }}
      throw err;
    }}
  }};

  // XMLHttpRequest interceptor
  const origXhrOpen = XMLHttpRequest.prototype.open;
  const origXhrSend = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open = function (method, url, ...rest) {{
    this.__sekans_xhr = {{ method: String(method || "GET").toUpperCase(), url: sanitizeUrl(url) }};
    return origXhrOpen.call(this, method, url, ...rest);
  }};
  XMLHttpRequest.prototype.send = function (...args) {{
    const meta = this.__sekans_xhr;
    if (meta) {{
      reportUrl();
      const reqEpoch = routeEpoch;
      const reqPageUrl = sanitizeUrl(location.pathname);
      const started = performance.now();
      if (this.__sekans_onLoadEnd) {{
        this.removeEventListener("loadend", this.__sekans_onLoadEnd);
      }}
      const onLoadEnd = () => {{
        this.removeEventListener("loadend", onLoadEnd);
        if (this.__sekans_onLoadEnd === onLoadEnd) this.__sekans_onLoadEnd = null;
        reportUrl();
        if (reqEpoch !== routeEpoch) return;
        const duration_ms = Math.round(performance.now() - started);
        const status = this.status || 0;
        const ok = status > 0 && status < 400;
        let error_body = "";
        if (!ok && CAPTURE_RESPONSE_BODY) {{
          try {{
            const rawText = String(this.responseText || "");
            const wasCapped = rawText.length > 32768;
            const body = wasCapped ? sekansSafeSlice(rawText, 32768) : rawText;
            error_body = sekansSafeSlice(sekansRedactTruncated(body, wasCapped).replace(/\s+/g, " ").trim(), 360);
          }} catch (_) {{}}
        }}
        reportNetwork({{
          kind: "xhr",
          method: meta.method,
          url: meta.url,
          status,
          ok,
          duration_ms,
          error_body,
          page_url: reqPageUrl,
        }});
      }};
      this.__sekans_onLoadEnd = onLoadEnd;
      this.addEventListener("loadend", onLoadEnd, {{ once: true }});
    }}
    return origXhrSend.apply(this, args);
  }};

  const origPush = history.pushState.bind(history);
  history.pushState = function (...args) {{ const r = origPush(...args); reportUrl(); return r; }};
  const origReplace = history.replaceState.bind(history);
  history.replaceState = function (...args) {{ const r = origReplace(...args); reportUrl(); return r; }};
  window.addEventListener("popstate", () => reportUrl());
  window.addEventListener("hashchange", () => reportUrl());
  setInterval(reportUrl, 400);
  reportUrl();

  window.addEventListener("message", (ev) => {{
    if (ev.origin !== STUDIO_ORIGIN) return;
    const msg = ev.data || {{}};
    if (msg.type === "sekans:pick-mode") setPickMode(msg.active);
    if (msg.type === "sekans:render-pins") renderPins(msg.pins);
    if (msg.type === "sekans:bridge-config" && msg.dispatchActionLabel) {{
      dispatchActionLabel = msg.dispatchActionLabel;
    }}
    if (msg.type === "sekans:clear-telemetry") {{
      routeEpoch += 1;
      recentBreadcrumbs.length = 0;
      recentFailedRequests.length = 0;
      closePopover();
    }}
    if (msg.type === "sekans:focus-pin") focusPinOnPage(msg.pin, msg.seq || 0);
    if (msg.type === "sekans:reload") location.reload();
  }});

  post({{ type: "sekans:ready", url: sanitizeUrl(location.pathname) }});
}})();
"##
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::response::sse::{Event, Sse};
    use axum::routing::get;
    use std::convert::Infallible;

    async fn start_mock_upstream() -> u16 {
        let app = Router::new()
            .route(
                "/page",
                get(|| async {
                    Response::builder()
                        .status(StatusCode::OK)
                        .header("content-type", "text/html; charset=utf-8")
                        .header("x-frame-options", "DENY")
                        .header("content-security-policy", "default-src 'self'; script-src 'self'; frame-ancestors 'none'")
                        .header("set-cookie", "sid=abc123; Path=/; Secure; HttpOnly")
                        .body(Body::from("<html><body><h1>Merhaba</h1></body></html>"))
                        .unwrap()
                }),
            )
            .route(
                "/events",
                get(|| async {
                    let s = tokio_stream::iter(vec![
                        Ok::<Event, Infallible>(Event::default().data("ping-1")),
                        Ok::<Event, Infallible>(Event::default().data("ping-2")),
                    ]);
                    Sse::new(s)
                }),
            )
            .route(
                "/hmr",
                get(|ws: WebSocketUpgrade| async move {
                    ws.protocols(["vite-hmr"]).on_upgrade(|mut socket| async move {
                        while let Some(Ok(msg)) = socket.recv().await {
                            if let AxumWsMsg::Text(t) = msg {
                                let _ = socket.send(AxumWsMsg::Text(format!("echo:{t}").into())).await;
                                break;
                            }
                        }
                    })
                }),
            );

        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        port
    }

    #[tokio::test]
    async fn proxy_injects_bridge_relaxes_headers_and_streams_sse_and_ws() {
        let upstream_port = start_mock_upstream().await;
        let proxy_port = spawn_target_proxy(
            "test".into(),
            format!("http://127.0.0.1:{upstream_port}"),
            0,
            7777,
            false,
        )
        .await
        .unwrap();

        let http = reqwest::Client::new();

        // 1. HTML + header rewriting + bridge.js injection
        let resp = http
            .get(format!("http://127.0.0.1:{proxy_port}/page"))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), 200);
        assert!(resp.headers().get("x-frame-options").is_none());
        let csp = resp
            .headers()
            .get("content-security-policy")
            .unwrap()
            .to_str()
            .unwrap();
        assert!(csp.contains("frame-ancestors 'self' http://127.0.0.1:7777"));
        assert!(csp.contains("http://127.0.0.1:7777"));
        let cookie = resp.headers().get("set-cookie").unwrap().to_str().unwrap();
        assert!(!cookie.to_ascii_lowercase().contains("secure"));
        let html = resp.text().await.unwrap();
        assert!(html.contains(r#"src="http://127.0.0.1:7777/__sekans/bridge.js""#));

        // 2. SSE streaming passthrough
        let sse_resp = http
            .get(format!("http://127.0.0.1:{proxy_port}/events"))
            .send()
            .await
            .unwrap();
        assert_eq!(sse_resp.status(), 200);
        assert!(
            sse_resp
                .headers()
                .get("content-type")
                .unwrap()
                .to_str()
                .unwrap()
                .contains("text/event-stream")
        );
        let sse_text = sse_resp.text().await.unwrap();
        assert!(sse_text.contains("ping-1"));
        assert!(sse_text.contains("ping-2"));

        // 3. WebSocket / Vite HMR bidirectional proxy with subprotocol negotiation
        let mut ws_req = format!("ws://127.0.0.1:{proxy_port}/hmr")
            .into_client_request()
            .unwrap();
        ws_req
            .headers_mut()
            .insert("sec-websocket-protocol", "vite-hmr".parse().unwrap());
        let (mut ws_stream, ws_resp) = tokio_tungstenite::connect_async(ws_req).await.unwrap();
        assert_eq!(
            ws_resp
                .headers()
                .get("sec-websocket-protocol")
                .and_then(|v| v.to_str().ok()),
            Some("vite-hmr")
        );
        ws_stream
            .send(TungMsg::Text("hmr-update".into()))
            .await
            .unwrap();
        let reply = ws_stream.next().await.unwrap().unwrap();
        assert_eq!(reply.into_text().unwrap(), "echo:hmr-update");
    }

    #[test]
    fn bridge_css_selector_uses_matching_attribute_name() {
        let js = bridge_js(7777, false);
        assert!(js.contains(r#"["data-testid", "data-test", "name", "aria-label"]"#));
        assert!(js.contains(r#"[${attr}="${escapeAttrVal(val.trim().slice(0, 48))}"]"#));
        assert!(js.contains(r#"type: "sekans:shortcut", key: "p""#));
        assert!(js.contains("CAPTURE_RESPONSE_BODY = false"));
        assert!(!js.contains("el.value"));
        assert!(!js.contains("location.search"));

        // Proxy Host/Origin & offline HTML escaping checks
        assert!(is_allowed_proxy_host("127.0.0.1:7778", 7778));
        assert!(is_allowed_proxy_host("localhost:7778", 7778));
        assert!(!is_allowed_proxy_host("evil.example:7778", 7778));
        assert!(is_allowed_proxy_request_origin("http://127.0.0.1:7778", 7778, 7777));
        assert!(is_allowed_proxy_request_origin("http://127.0.0.1:7777", 7778, 7777));
        assert!(!is_allowed_proxy_request_origin("https://evil.example", 7778, 7777));

        let html = offline_html("<script>x</script>", "http://user:pass@127.0.0.1:3000/app?token=1", "Bearer secret123");
        assert!(!html.contains("<script>x</script>"));
        assert!(!html.contains("pass@"));
        assert!(!html.contains("token=1"));
        assert!(!html.contains("secret123"));

        // CSP relaxation for default-src-only, script-src-elem, script-src, and default-src 'none'
        let csp1 = relax_csp_for_bridge("default-src 'self'", "http://127.0.0.1:4190");
        assert!(csp1.contains("default-src 'self'"));
        assert!(csp1.contains("script-src-elem 'self' http://127.0.0.1:4190"));
        assert!(csp1.contains("frame-ancestors 'self' http://127.0.0.1:4190"));

        let csp2 = relax_csp_for_bridge(
            "default-src 'self'; script-src-elem 'self' https://cdn.example.com",
            "http://127.0.0.1:4190",
        );
        assert!(csp2.contains("script-src-elem 'self' https://cdn.example.com http://127.0.0.1:4190"));

        let csp3 = relax_csp_for_bridge(
            "default-src 'none'; frame-ancestors 'none'",
            "http://127.0.0.1:4190",
        );
        assert!(csp3.contains("script-src-elem http://127.0.0.1:4190"));
        assert!(!csp3.contains("frame-ancestors 'none'"));
        assert!(csp3.contains("frame-ancestors 'self' http://127.0.0.1:4190"));

        // Multiple upstream CSP headers must all be preserved by the production header forwarder
        let mut upstream_hdrs = reqwest::header::HeaderMap::new();
        upstream_hdrs.append(
            "content-security-policy",
            "default-src 'self'".parse().unwrap(),
        );
        upstream_hdrs.append(
            "content-security-policy",
            "img-src https://images.example.com".parse().unwrap(),
        );
        let forwarded = build_forwarded_response_headers(
            &upstream_hdrs,
            "http://127.0.0.1:4190",
            "http://127.0.0.1:3000",
            "http://127.0.0.1:4191",
        );
        let csps: Vec<&str> = forwarded
            .get_all("content-security-policy")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .collect();
        assert_eq!(csps.len(), 2);
        assert!(csps[0].contains("script-src-elem 'self' http://127.0.0.1:4190"));
        assert!(csps[1].contains("img-src https://images.example.com"));
    }
}
