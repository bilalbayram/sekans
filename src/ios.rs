use crate::config::{ScreenConfig, TargetConfig};
use crate::server::{RuntimeErrorEntry, StudioPushEvent};
use anyhow::{Context, Result, anyhow, bail};
use bytes::{BufMut, Bytes, BytesMut};
use chrono::Utc;
use futures_util::stream::{self, Stream};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::{RwLock, broadcast, mpsc};
use tracing::{debug, warn};

pub const MJPEG_BOUNDARY: &str = "sekansframe";
pub const MAX_MJPEG_FRAME_BYTES: usize = 20 * 1024 * 1024;

const ALLOWED_BUTTONS: &[&str] = &["home", "lock", "side-button", "siri", "apple-pay"];
const ALLOWED_APPEARANCES: &[&str] = &["light", "dark"];
const ALLOWED_TEXT_SIZES: &[&str] = &[
    "extra-small",
    "small",
    "medium",
    "large",
    "extra-large",
    "extra-extra-large",
    "extra-extra-extra-large",
    "accessibility-medium",
    "accessibility-large",
    "accessibility-extra-large",
    "accessibility-extra-extra-large",
    "accessibility-extra-extra-extra-large",
];
const ALLOWED_STATUS_BAR_PRESETS: &[&str] = &["screenshot", "clear"];

// ============================= TOOL LOOKUP =============================

pub fn find_axe_bin() -> Option<PathBuf> {
    if let Ok(env_path) = std::env::var("SEKANS_AXE_BIN") {
        let p = PathBuf::from(env_path.trim());
        if !env_path.trim().is_empty() && p.is_file() {
            return Some(p);
        }
    }
    if let Ok(libexec) = std::env::var("SEKANS_LIBEXEC_DIR") {
        let trimmed = libexec.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed).join("axe").join("axe");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed).join("sekans").join("axe").join("axe");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let trimmed = home.trim();
        if !trimmed.is_empty() {
            let xdg_default = PathBuf::from(trimmed)
                .join(".local")
                .join("share")
                .join("sekans")
                .join("axe")
                .join("axe");
            if xdg_default.is_file() {
                return Some(xdg_default);
            }
            let dot_sekans = PathBuf::from(trimmed).join(".sekans").join("axe").join("axe");
            if dot_sekans.is_file() {
                return Some(dot_sekans);
            }
        }
    }
    if let Some(in_path) = find_in_path("axe") {
        return Some(in_path);
    }
    for candidate in ["/opt/homebrew/bin/axe", "/usr/local/bin/axe"] {
        let p = PathBuf::from(candidate);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub fn find_xcrun_bin() -> Option<PathBuf> {
    let default = PathBuf::from("/usr/bin/xcrun");
    if default.is_file() {
        return Some(default);
    }
    find_in_path("xcrun")
}

pub fn is_axe_available() -> bool {
    find_axe_bin().is_some()
}

pub fn is_xcrun_available() -> bool {
    find_xcrun_bin().is_some()
}

fn find_in_path(bin: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let cand = dir.join(bin);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

// ============================= VALIDATORS =============================

pub fn validate_udid(udid: &str) -> Result<&str> {
    let trimmed = udid.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        bail!("Invalid iOS UDID length");
    }
    if trimmed.starts_with('-') {
        bail!("UDID cannot start with '-'");
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        bail!("Invalid character in UDID");
    }
    Ok(trimmed)
}

pub fn validate_bundle_id(bundle_id: &str) -> Result<&str> {
    let trimmed = bundle_id.trim();
    if trimmed.is_empty() || trimmed.len() > 255 || trimmed.starts_with('-') {
        bail!("Invalid Bundle ID");
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        bail!("Bundle ID contains invalid characters");
    }
    Ok(trimmed)
}

pub fn validate_deep_link(url: &str) -> Result<&str> {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        bail!("Invalid deep link URL");
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        bail!("Deep link URL cannot contain whitespace or control characters");
    }
    let Some((scheme, _)) = trimmed.split_once("://") else {
        bail!("Deep link URL must contain '://'");
    };
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        bail!("URL scheme cannot be empty");
    };
    if !first.is_ascii_alphabetic()
        || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
    {
        bail!("Invalid URL scheme: {scheme}");
    }
    Ok(trimmed)
}

fn validate_coord(val: f64, name: &str) -> Result<f64> {
    if !val.is_finite() || !(0.0..=5000.0).contains(&val) {
        bail!("Invalid {name} coordinate: {val}");
    }
    Ok(val)
}

fn validate_duration(val: Option<f64>, default: f64) -> Result<f64> {
    match val {
        None => Ok(default),
        Some(d) => {
            if !d.is_finite() || d <= 0.0 {
                bail!("Invalid duration: {d}");
            }
            Ok(d.clamp(0.05, 5.0))
        }
    }
}

// ============================= DEVICES =============================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IosDevice {
    pub udid: String,
    pub name: String,
    pub state: String,
    pub runtime: String,
    pub platform: String,
    pub is_physical: bool,
}

impl IosDevice {
    pub fn is_booted(&self) -> bool {
        let lower = self.state.to_ascii_lowercase();
        matches!(lower.as_str(), "booted" | "connected" | "available" | "ready")
    }

    fn platform_rank(&self) -> u8 {
        let plat = self.platform.to_ascii_lowercase();
        let name = self.name.to_ascii_lowercase();
        if plat.contains("ios") || name.contains("iphone") || name.contains("ipad") {
            0
        } else if plat.contains("vision") {
            1
        } else if plat.contains("tvos") {
            2
        } else if plat.contains("watch") || name.contains("watch") {
            3
        } else {
            1
        }
    }
}

pub fn pick_preferred_device(devices: &[IosDevice]) -> Option<String> {
    let mut booted: Vec<&IosDevice> = devices.iter().filter(|d| d.is_booted()).collect();
    if booted.is_empty() {
        return None;
    }
    booted.sort_by(|a, b| {
        a.platform_rank()
            .cmp(&b.platform_rank())
            .then_with(|| a.is_physical.cmp(&b.is_physical))
            .then_with(|| a.name.cmp(&b.name))
    });
    booted.first().map(|d| d.udid.clone())
}

pub async fn list_devices() -> Vec<IosDevice> {
    let mut devices = Vec::new();
    let mut seen = HashSet::new();

    // 1. Simulators via AXe, fallback to xcrun simctl
    let mut sims = Vec::new();
    if let Some(axe) = find_axe_bin()
        && let Ok(out) = Command::new(&axe)
            .args(["--output", "json", "list-simulators"])
            .output()
            .await
        && out.status.success()
    {
        sims = parse_axe_simulators_json(&String::from_utf8_lossy(&out.stdout));
    }
    if sims.is_empty()
        && let Some(xcrun) = find_xcrun_bin()
        && let Ok(out) = Command::new(&xcrun)
            .args(["simctl", "list", "devices", "-j"])
            .output()
            .await
        && out.status.success()
    {
        sims = parse_simctl_devices_json(&String::from_utf8_lossy(&out.stdout));
    }
    for d in sims {
        if seen.insert(d.udid.clone()) {
            devices.push(d);
        }
    }

    // 2. Physical devices via AXe
    if let Some(axe) = find_axe_bin()
        && let Ok(out) = Command::new(&axe)
            .args(["--output", "json", "list-devices"])
            .output()
            .await
        && out.status.success()
    {
        for d in parse_axe_physical_devices_json(&String::from_utf8_lossy(&out.stdout)) {
            if seen.insert(d.udid.clone()) {
                devices.push(d);
            }
        }
    }

    devices.sort_by(|a, b| {
        b.is_booted()
            .cmp(&a.is_booted())
            .then_with(|| a.platform_rank().cmp(&b.platform_rank()))
            .then_with(|| a.name.cmp(&b.name))
    });
    devices
}

pub async fn resolve_udid(
    configured: Option<&str>,
    override_udid: Option<&str>,
) -> Option<String> {
    if let Some(u) = override_udid.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(u.to_string());
    }
    if let Some(u) = configured.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(u.to_string());
    }
    let devices = list_devices().await;
    pick_preferred_device(&devices)
}

pub fn unwrap_axe_json(raw: &str) -> Option<Value> {
    let val: Value = serde_json::from_str(raw.trim()).ok()?;
    if val.get("didError").and_then(|v| v.as_bool()) == Some(true) {
        return None;
    }
    if let Some(data) = val.get("data") {
        if let Some(result) = data.get("result") {
            return Some(result.clone());
        }
        return Some(data.clone());
    }
    Some(val)
}

pub fn parse_axe_simulators_json(raw: &str) -> Vec<IosDevice> {
    let Some(root) = unwrap_axe_json(raw) else {
        return Vec::new();
    };
    let arr = root
        .as_array()
        .or_else(|| root.get("simulators").and_then(|v| v.as_array()))
        .or_else(|| root.get("devices").and_then(|v| v.as_array()));
    let Some(items) = arr else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let udid = item.get("udid").and_then(|v| v.as_str())?.trim();
            if udid.is_empty() {
                return None;
            }
            let name = item
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("Simulator")
                .to_string();
            let state = item
                .get("state")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown")
                .to_string();
            let runtime = item
                .get("runtime")
                .or_else(|| item.get("osVersion"))
                .or_else(|| item.get("os"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let platform = item
                .get("platform")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| infer_platform(&runtime, &name));
            Some(IosDevice {
                udid: udid.to_string(),
                name,
                state,
                runtime,
                platform,
                is_physical: false,
            })
        })
        .collect()
}

pub fn parse_axe_physical_devices_json(raw: &str) -> Vec<IosDevice> {
    let Some(root) = unwrap_axe_json(raw) else {
        return Vec::new();
    };
    let arr = root
        .as_array()
        .or_else(|| root.get("devices").and_then(|v| v.as_array()));
    let Some(items) = arr else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let udid = item
                .get("udid")
                .or_else(|| item.get("identifier"))
                .and_then(|v| v.as_str())?
                .trim();
            if udid.is_empty() {
                return None;
            }
            let name = item
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("iOS Device")
                .to_string();
            let state = derive_physical_device_state(item);
            let runtime = item
                .get("osVersion")
                .or_else(|| item.get("runtime"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let platform = item
                .get("platform")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| infer_platform(&runtime, &name));
            Some(IosDevice {
                udid: udid.to_string(),
                name,
                state,
                runtime,
                platform,
                is_physical: true,
            })
        })
        .collect()
}

fn derive_physical_device_state(item: &Value) -> String {
    if let Some(checks) = item.get("checks").and_then(|v| v.as_array())
        && !checks.is_empty()
    {
        let mut all_ready = true;
        let mut disconnected = false;
        for chk in checks {
            let id = chk.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let status = chk
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let is_ok = matches!(status.as_str(), "ready" | "ok" | "passed");
            if !is_ok {
                all_ready = false;
                if id.eq_ignore_ascii_case("deviceNotConnected")
                    || id.to_ascii_lowercase().contains("notconnected")
                {
                    disconnected = true;
                }
            }
        }
        return if all_ready {
            "Ready".to_string()
        } else if disconnected {
            "Disconnected".to_string()
        } else {
            "Unready".to_string()
        };
    }

    if let Some(explicit) = item
        .get("state")
        .or_else(|| item.get("connectionState"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return explicit.to_string();
    }

    if item.get("ready").and_then(|v| v.as_bool()) == Some(true)
        || item.get("isConnected").and_then(|v| v.as_bool()) == Some(true)
    {
        return "Ready".to_string();
    }

    "Unknown".to_string()
}

pub fn parse_simctl_devices_json(raw: &str) -> Vec<IosDevice> {
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let Some(map) = val.get("devices").and_then(|v| v.as_object()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (runtime_key, list) in map {
        let Some(arr) = list.as_array() else {
            continue;
        };
        let short_runtime = runtime_key
            .rsplit('.')
            .next()
            .unwrap_or(runtime_key)
            .replace('-', " ");
        for item in arr {
            if item.get("isAvailable").and_then(|v| v.as_bool()) == Some(false) {
                continue;
            }
            let Some(udid) = item.get("udid").and_then(|v| v.as_str()) else {
                continue;
            };
            let name = item
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("Simulator")
                .to_string();
            let state = item
                .get("state")
                .and_then(|v| v.as_str())
                .unwrap_or("Shutdown")
                .to_string();
            let platform = infer_platform(&short_runtime, &name);
            out.push(IosDevice {
                udid: udid.to_string(),
                name,
                state,
                runtime: short_runtime.clone(),
                platform,
                is_physical: false,
            });
        }
    }
    out
}

fn infer_platform(runtime: &str, name: &str) -> String {
    let combined = format!("{runtime} {name}").to_ascii_lowercase();
    if combined.contains("watch") {
        "watchOS".to_string()
    } else if combined.contains("tvos") || combined.contains("apple tv") {
        "tvOS".to_string()
    } else if combined.contains("xros") || combined.contains("vision") {
        "visionOS".to_string()
    } else {
        "iOS".to_string()
    }
}

// ============================= DISPLAY INFO =============================

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct DisplayInfo {
    pub width: f64,
    pub height: f64,
}

impl Default for DisplayInfo {
    fn default() -> Self {
        Self {
            width: 393.0,
            height: 852.0,
        }
    }
}

pub async fn get_display_info(udid: &str) -> DisplayInfo {
    let Ok(udid) = validate_udid(udid) else {
        return DisplayInfo::default();
    };
    if let Some(axe) = find_axe_bin() {
        if let Ok(out) = Command::new(&axe)
            .args(["--output", "json", "displays", "--udid", udid])
            .output()
            .await
            && out.status.success()
            && let Some(info) = parse_displays_json(&String::from_utf8_lossy(&out.stdout))
        {
            return info;
        }
        // Fallback: root frame from describe-ui
        if let Ok(out) = Command::new(&axe)
            .args(["describe-ui", "--udid", udid])
            .output()
            .await
            && out.status.success()
            && let Ok(nodes) = parse_ax_tree(&String::from_utf8_lossy(&out.stdout), &HashMap::new())
            && let Some(root) = nodes
                .iter()
                .find(|n| n.frame.width > 50.0 && n.frame.height > 50.0)
        {
            return DisplayInfo {
                width: root.frame.width,
                height: root.frame.height,
            };
        }
    }
    DisplayInfo::default()
}

pub fn parse_displays_json(raw: &str) -> Option<DisplayInfo> {
    let root = unwrap_axe_json(raw)?;
    let candidates = root
        .get("displays")
        .or_else(|| root.get("screens"))
        .and_then(|v| v.as_array())
        .or_else(|| root.as_array());

    if let Some(arr) = candidates {
        // Prefer active display if flagged (AXe v2 uses `isActive` or `active`)
        let active = arr
            .iter()
            .find(|d| {
                d.get("isActive").and_then(|v| v.as_bool()) == Some(true)
                    || d.get("active").and_then(|v| v.as_bool()) == Some(true)
            })
            .or_else(|| arr.first());
        if let Some(item) = active
            && let Some(info) = extract_display_dims(item)
        {
            return Some(info);
        }
    }
    extract_display_dims(&root)
}

fn extract_display_dims(val: &Value) -> Option<DisplayInfo> {
    let width = val
        .get("widthPoints")
        .or_else(|| val.get("width"))
        .or_else(|| val.get("pointWidth"))
        .or_else(|| val.get("pointsWidth"))
        .or_else(|| val.pointer("/size/width"))
        .or_else(|| val.pointer("/points/width"))
        .and_then(|v| v.as_f64());
    let height = val
        .get("heightPoints")
        .or_else(|| val.get("height"))
        .or_else(|| val.get("pointHeight"))
        .or_else(|| val.get("pointsHeight"))
        .or_else(|| val.pointer("/size/height"))
        .or_else(|| val.pointer("/points/height"))
        .and_then(|v| v.as_f64());
    match (width, height) {
        (Some(w), Some(h)) if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 => {
            Some(DisplayInfo {
                width: w,
                height: h,
            })
        }
        _ => None,
    }
}

// ============================= MJPEG LIVE STREAM =============================

/// Cancel-safe reader for AXe's `--format raw` stream (4-byte big-endian length + JPEG bytes).
/// Retains partially read header/payload bytes across `tokio::time::timeout` cancellations.
pub struct RawFrameReader<R> {
    reader: R,
    header_buf: [u8; 4],
    header_filled: usize,
    payload_buf: Vec<u8>,
    payload_filled: usize,
}

impl<R: AsyncRead + Unpin> RawFrameReader<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            header_buf: [0u8; 4],
            header_filled: 0,
            payload_buf: Vec::new(),
            payload_filled: 0,
        }
    }

    pub async fn next_frame(&mut self) -> Result<Option<Vec<u8>>> {
        if self.payload_buf.is_empty() {
            while self.header_filled < 4 {
                let n = self.reader.read(&mut self.header_buf[self.header_filled..]).await?;
                if n == 0 {
                    if self.header_filled == 0 {
                        return Ok(None);
                    }
                    bail!("Truncated MJPEG frame length header (EOF)");
                }
                self.header_filled += n;
            }
            let len = u32::from_be_bytes(self.header_buf) as usize;
            self.header_filled = 0;
            if len == 0 || len > MAX_MJPEG_FRAME_BYTES {
                bail!(
                    "Invalid MJPEG frame size: {len} bytes (limit {MAX_MJPEG_FRAME_BYTES})"
                );
            }
            self.payload_buf = vec![0u8; len];
            self.payload_filled = 0;
        }

        while self.payload_filled < self.payload_buf.len() {
            let n = self
                .reader
                .read(&mut self.payload_buf[self.payload_filled..])
                .await?;
            if n == 0 {
                bail!("Truncated MJPEG frame body (EOF)");
            }
            self.payload_filled += n;
        }

        self.payload_filled = 0;
        Ok(Some(std::mem::take(&mut self.payload_buf)))
    }
}

pub fn format_mjpeg_chunk(jpeg: &[u8]) -> Bytes {
    let header = format!(
        "--{MJPEG_BOUNDARY}\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
        jpeg.len()
    );
    let mut buf = BytesMut::with_capacity(header.len() + jpeg.len() + 2);
    buf.put_slice(header.as_bytes());
    buf.put_slice(jpeg);
    buf.put_slice(b"\r\n");
    buf.freeze()
}

pub async fn spawn_mjpeg_stream(
    udid: &str,
    fps: u8,
    quality: u8,
    scale: f32,
) -> Result<impl Stream<Item = Result<Bytes, std::io::Error>> + Send + 'static> {
    let udid = validate_udid(udid)?.to_string();
    let axe_bin = find_axe_bin().ok_or_else(|| {
        anyhow!("`axe` binary not found. Install with: brew install cameroncooke/axe/axe")
    })?;

    let fps = fps.clamp(1, 30);
    let quality = quality.clamp(1, 100);
    let scale = if scale.is_finite() {
        scale.clamp(0.1, 1.0)
    } else {
        0.5
    };

    let mut cmd = Command::new(&axe_bin);
    cmd.arg("stream-video")
        .arg("--udid")
        .arg(&udid)
        .arg("--format")
        .arg("raw")
        .arg("--fps")
        .arg(fps.to_string())
        .arg("--quality")
        .arg(quality.to_string())
        .arg("--scale")
        .arg(format!("{scale:.2}"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd
        .spawn()
        .with_context(|| format!("Failed to start axe stream-video (udid={udid})"))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow!("Failed to capture axe stream-video stdout"))?;

    let stderr_tail = Arc::new(RwLock::new(Vec::<String>::new()));
    if let Some(stderr) = child.stderr.take() {
        let stderr_tail_bg = Arc::clone(&stderr_tail);
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            let mut logged = 0usize;
            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    if logged < 6 {
                        warn!(stderr = %trimmed, "axe stream-video stderr");
                        logged += 1;
                    }
                    let mut buf = stderr_tail_bg.write().await;
                    if buf.len() < 8 {
                        buf.push(trimmed.to_string());
                    }
                }
            }
        });
    }

    let mut frame_reader = RawFrameReader::new(BufReader::new(stdout));

    // Wait briefly for the first frame or early process failure so broken/shutdown simulators
    // return a real HTTP error instead of an empty 200 OK stream.
    // RawFrameReader is cancel-safe, so timing out mid-header or mid-payload preserves all bytes.
    let first_frame = match tokio::time::timeout(
        std::time::Duration::from_millis(1500),
        frame_reader.next_frame(),
    )
    .await
    {
        Ok(Ok(Some(jpeg))) => Some(format_mjpeg_chunk(&jpeg)),
        Ok(Ok(None)) => {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            let errs = stderr_tail.read().await.join(" | ");
            bail!(
                "axe stream-video exited without producing frames{}",
                if errs.is_empty() {
                    String::new()
                } else {
                    format!(": {errs}")
                }
            );
        }
        Ok(Err(err)) => {
            let errs = stderr_tail.read().await.join(" | ");
            bail!(
                "axe stream-video first-frame error: {err}{}",
                if errs.is_empty() {
                    String::new()
                } else {
                    format!(" ({errs})")
                }
            );
        }
        Err(_) => {
            // If child already exited, fail; otherwise stream lazily preserving partial bytes
            if let Ok(Some(status)) = child.try_wait() {
                let errs = stderr_tail.read().await.join(" | ");
                bail!(
                    "axe stream-video exited (code={:?}){}",
                    status.code(),
                    if errs.is_empty() {
                        String::new()
                    } else {
                        format!(": {errs}")
                    }
                );
            }
            None
        }
    };

    // The stream owns `child` (with kill_on_drop(true)), so dropping the HTTP response
    // immediately terminates `axe stream-video`.
    Ok(stream::unfold(
        (child, frame_reader, first_frame, false),
        |(child, mut frame_reader, first, ended)| async move {
            if ended {
                return None;
            }
            if let Some(chunk) = first {
                return Some((Ok(chunk), (child, frame_reader, None, false)));
            }
            match frame_reader.next_frame().await {
                Ok(Some(jpeg)) => {
                    Some((Ok(format_mjpeg_chunk(&jpeg)), (child, frame_reader, None, false)))
                }
                Ok(None) => None,
                Err(err) => {
                    warn!(%err, "axe stream-video read error");
                    Some((
                        Err(std::io::Error::other(err.to_string())),
                        (child, frame_reader, None, true),
                    ))
                }
            }
        },
    ))
}

// ============================= INPUT FORWARDING =============================

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum IosInputAction {
    Tap {
        x: f64,
        y: f64,
    },
    Swipe {
        start_x: f64,
        start_y: f64,
        end_x: f64,
        end_y: f64,
        #[serde(default)]
        duration: Option<f64>,
    },
    Drag {
        start_x: f64,
        start_y: f64,
        end_x: f64,
        end_y: f64,
        #[serde(default)]
        duration: Option<f64>,
    },
    Type {
        text: String,
    },
    Button {
        name: String,
    },
    Key {
        keycode: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedInputCommand {
    pub args: Vec<String>,
    pub stdin_payload: Option<String>,
    pub breadcrumb: String,
}

pub fn build_input_command(udid: &str, action: &IosInputAction) -> Result<ValidatedInputCommand> {
    let udid = validate_udid(udid)?;
    match action {
        IosInputAction::Tap { x, y } => {
            let x = validate_coord(*x, "x")?;
            let y = validate_coord(*y, "y")?;
            Ok(ValidatedInputCommand {
                args: vec![
                    "tap".into(),
                    "-x".into(),
                    format!("{x:.1}"),
                    "-y".into(),
                    format!("{y:.1}"),
                    "--udid".into(),
                    udid.into(),
                ],
                stdin_payload: None,
                breadcrumb: format!("tap ({x:.0}, {y:.0})"),
            })
        }
        IosInputAction::Swipe {
            start_x,
            start_y,
            end_x,
            end_y,
            duration,
        } => {
            let sx = validate_coord(*start_x, "start_x")?;
            let sy = validate_coord(*start_y, "start_y")?;
            let ex = validate_coord(*end_x, "end_x")?;
            let ey = validate_coord(*end_y, "end_y")?;
            let dur = validate_duration(*duration, 0.35)?;
            Ok(ValidatedInputCommand {
                args: vec![
                    "swipe".into(),
                    "--start-x".into(),
                    format!("{sx:.1}"),
                    "--start-y".into(),
                    format!("{sy:.1}"),
                    "--end-x".into(),
                    format!("{ex:.1}"),
                    "--end-y".into(),
                    format!("{ey:.1}"),
                    "--duration".into(),
                    format!("{dur:.2}"),
                    "--udid".into(),
                    udid.into(),
                ],
                stdin_payload: None,
                breadcrumb: format!("swipe ({sx:.0},{sy:.0})→({ex:.0},{ey:.0})"),
            })
        }
        IosInputAction::Drag {
            start_x,
            start_y,
            end_x,
            end_y,
            duration,
        } => {
            let sx = validate_coord(*start_x, "start_x")?;
            let sy = validate_coord(*start_y, "start_y")?;
            let ex = validate_coord(*end_x, "end_x")?;
            let ey = validate_coord(*end_y, "end_y")?;
            let dur = validate_duration(*duration, 0.6)?;
            Ok(ValidatedInputCommand {
                args: vec![
                    "drag".into(),
                    "--start-x".into(),
                    format!("{sx:.1}"),
                    "--start-y".into(),
                    format!("{sy:.1}"),
                    "--end-x".into(),
                    format!("{ex:.1}"),
                    "--end-y".into(),
                    format!("{ey:.1}"),
                    "--duration".into(),
                    format!("{dur:.2}"),
                    "--udid".into(),
                    udid.into(),
                ],
                stdin_payload: None,
                breadcrumb: format!("drag ({sx:.0},{sy:.0})→({ex:.0},{ey:.0})"),
            })
        }
        IosInputAction::Type { text } => {
            if text.is_empty() || text.len() > 1024 {
                bail!("Text must be between 1 and 1024 bytes");
            }
            let char_count = text.chars().count();
            Ok(ValidatedInputCommand {
                args: vec![
                    "type".into(),
                    "--stdin".into(),
                    "--udid".into(),
                    udid.into(),
                ],
                stdin_payload: Some(text.clone()),
                breadcrumb: format!("type ({char_count} chars, redacted)"),
            })
        }
        IosInputAction::Button { name } => {
            let clean = name.trim().to_ascii_lowercase();
            if !ALLOWED_BUTTONS.contains(&clean.as_str()) {
                bail!(
                    "Unsupported hardware button: {name} (allowed: {})",
                    ALLOWED_BUTTONS.join(", ")
                );
            }
            Ok(ValidatedInputCommand {
                args: vec!["button".into(), clean.clone(), "--udid".into(), udid.into()],
                stdin_payload: None,
                breadcrumb: format!("button {clean}"),
            })
        }
        IosInputAction::Key { keycode } => Ok(ValidatedInputCommand {
            args: vec![
                "key".into(),
                keycode.to_string(),
                "--udid".into(),
                udid.into(),
            ],
            stdin_payload: None,
            breadcrumb: format!("key {keycode}"),
        }),
    }
}

pub async fn send_input(udid: &str, action: &IosInputAction) -> Result<String> {
    let spec = build_input_command(udid, action)?;
    let axe_bin = find_axe_bin().ok_or_else(|| anyhow!("`axe` not found"))?;

    let mut cmd = Command::new(&axe_bin);
    cmd.args(&spec.args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    if spec.stdin_payload.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }

    let mut child = cmd.spawn().context("Failed to start axe input command")?;
    if let Some(payload) = spec.stdin_payload
        && let Some(mut stdin) = child.stdin.take()
    {
        stdin.write_all(payload.as_bytes()).await?;
        stdin.shutdown().await?;
    }

    let out = child.wait_with_output().await?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        bail!(
            "axe input error: {}",
            if !stderr.is_empty() { stderr } else { stdout }
        );
    }

    Ok(spec.breadcrumb)
}

// ============================= AX TREE & HIT TEST =============================

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct AxFrame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxNode {
    pub id: Option<String>,
    pub role: String,
    pub label: Option<String>,
    pub value: Option<String>,
    pub frame: AxFrame,
    pub depth: usize,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component_stack: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component_props: Option<String>,
}

pub fn parse_ax_tree(
    raw_json: &str,
    source_map: &HashMap<String, SekansKitSourceEntry>,
) -> Result<Vec<AxNode>> {
    let val: Value = serde_json::from_str(raw_json.trim())
        .context("Failed to parse AXe describe-ui JSON")?;
    let root = if let Some(data) = val.get("data") {
        data.get("tree")
            .or_else(|| data.get("elements"))
            .unwrap_or(data)
    } else {
        &val
    };

    let mut out = Vec::new();
    let mut ancestors = Vec::new();
    match root {
        Value::Array(arr) => {
            for item in arr {
                walk_ax_node(item, 0, &mut ancestors, source_map, &mut out);
            }
        }
        Value::Object(_) => {
            walk_ax_node(root, 0, &mut ancestors, source_map, &mut out);
        }
        _ => {}
    }
    Ok(out)
}

fn walk_ax_node(
    val: &Value,
    depth: usize,
    ancestors: &mut Vec<String>,
    source_map: &HashMap<String, SekansKitSourceEntry>,
    out: &mut Vec<AxNode>,
) {
    let Some(obj) = val.as_object() else {
        return;
    };

    let raw_id = first_nonempty_str(obj, &["AXUniqueId", "identifier", "unique_id", "id"]);
    let id = raw_id.as_deref().map(crate::agent::redact_text);
    let role = first_nonempty_str(obj, &["AXRole", "type", "role", "AXRoleDescription"])
        .unwrap_or_else(|| "Element".to_string());
    let label = first_nonempty_str(obj, &["AXLabel", "title", "label", "AXTitle", "AXDescription"])
        .map(|l| crate::agent::redact_text(&l));
    let role_lower = role.to_ascii_lowercase();
    let is_text_entry_role = role_lower.contains("textfield")
        || role_lower.contains("textview")
        || role_lower.contains("searchfield")
        || role_lower.contains("textarea")
        || role_lower.contains("secure")
        || role_lower.contains("password")
        || role_lower.contains("combobox")
        || role_lower.contains("edittext");
    let value = if is_text_entry_role {
        None
    } else {
        extract_scalar_str(obj.get("AXValue").or_else(|| obj.get("value")))
            .map(|v| crate::agent::redact_text(&v))
    };
    let frame = extract_ax_frame(obj.get("frame").or_else(|| obj.get("AXFrame")));

    let seg = if let Some(ref uid) = id {
        format!("{role}#{uid}")
    } else if let Some(ref lbl) = label {
        let short: String = lbl.chars().take(24).collect();
        format!("{role}(\"{short}\")")
    } else {
        role.clone()
    };

    ancestors.push(seg);
    let path = ancestors.join(" › ");

    let (source_location, component_stack, component_props) = if let Some(ref uid) = raw_id
        && let Some(entry) = source_map.get(uid)
    {
        let props = if entry.props.is_empty() {
            None
        } else {
            let mut pairs: Vec<(&String, &String)> = entry.props.iter().collect();
            pairs.sort_by(|a, b| a.0.cmp(b.0));
            Some(
                pairs
                    .into_iter()
                    .map(|(k, v)| {
                        let safe_k = crate::agent::redact_text(k);
                        let safe_v = if crate::agent::is_sensitive_field_key(k) {
                            "[REDACTED]".to_string()
                        } else {
                            crate::agent::redact_text(v)
                        };
                        format!("{safe_k}=\"{safe_v}\"")
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        };
        (
            Some(format!("{}:{}", crate::agent::redact_text(&entry.file), entry.line)),
            Some(format!("<{}>", crate::agent::redact_text(&entry.view_name))),
            props,
        )
    } else {
        (None, None, None)
    };

    out.push(AxNode {
        id,
        role,
        label,
        value,
        frame,
        depth,
        path,
        source_location,
        component_stack,
        component_props,
    });

    if let Some(children) = obj
        .get("children")
        .or_else(|| obj.get("AXChildren"))
        .and_then(|v| v.as_array())
    {
        for child in children {
            walk_ax_node(child, depth + 1, ancestors, source_map, out);
        }
    }

    ancestors.pop();
}

fn first_nonempty_str(
    obj: &serde_json::Map<String, Value>,
    keys: &[&str],
) -> Option<String> {
    for k in keys {
        if let Some(s) = obj.get(*k).and_then(|v| v.as_str()) {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn extract_scalar_str(val: Option<&Value>) -> Option<String> {
    match val? {
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        }
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn extract_ax_frame(val: Option<&Value>) -> AxFrame {
    let Some(obj) = val.and_then(|v| v.as_object()) else {
        return AxFrame {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
    };
    let num = |keys: &[&str], ptr: Option<&str>| -> f64 {
        for k in keys {
            if let Some(v) = obj.get(*k).and_then(|v| v.as_f64())
                && v.is_finite()
            {
                return v;
            }
        }
        if let Some(p) = ptr
            && let Some(v) = Value::Object(obj.clone()).pointer(p).and_then(|v| v.as_f64())
            && v.is_finite()
        {
            return v;
        }
        0.0
    };
    AxFrame {
        x: num(&["x", "X"], Some("/origin/x")),
        y: num(&["y", "Y"], Some("/origin/y")),
        width: num(&["width", "Width", "w"], Some("/size/width")),
        height: num(&["height", "Height", "h"], Some("/size/height")),
    }
}

pub fn hit_test(nodes: &[AxNode], x: f64, y: f64) -> Option<&AxNode> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let mut best: Option<(&AxNode, f64)> = None;
    for node in nodes {
        let f = node.frame;
        if f.width <= 0.0 || f.height <= 0.0 {
            continue;
        }
        if x >= f.x && x <= f.x + f.width && y >= f.y && y <= f.y + f.height {
            let area = f.width * f.height;
            match best {
                None => best = Some((node, area)),
                Some((cur_node, cur_area)) => {
                    if area + 1e-6 < cur_area
                        || ((area - cur_area).abs() <= 1e-6 && node.depth > cur_node.depth)
                    {
                        best = Some((node, area));
                    }
                }
            }
        }
    }
    best.map(|(n, _)| n)
}

pub async fn describe_ui(
    udid: &str,
    point: Option<(f64, f64)>,
    source_map: &HashMap<String, SekansKitSourceEntry>,
) -> Result<Vec<AxNode>> {
    let udid = validate_udid(udid)?;
    let axe_bin = find_axe_bin().ok_or_else(|| anyhow!("`axe` not found"))?;

    let mut cmd = Command::new(&axe_bin);
    cmd.arg("describe-ui").arg("--udid").arg(udid);
    if let Some((x, y)) = point {
        let x = validate_coord(x, "x")?;
        let y = validate_coord(y, "y")?;
        cmd.arg("--point").arg(format!("{x:.1},{y:.1}"));
    }

    let out = cmd.output().await.context("Failed to run axe describe-ui")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        bail!(
            "axe describe-ui error: {}",
            if !stderr.is_empty() { stderr } else { stdout }
        );
    }
    parse_ax_tree(&String::from_utf8_lossy(&out.stdout), source_map)
}

// ============================= NAVIGATION, SETTINGS, SCREENSHOT =============================

pub async fn navigate_screen(
    target: &TargetConfig,
    resolved_udid: Option<&str>,
    screen: &ScreenConfig,
    bridge_hub: &IosBridgeHub,
) -> Result<String> {
    // 1. Prefer live SekansKit bridge when connected
    let payload = json!({
        "type": "navigate",
        "screen_id": screen.id,
        "path": screen.path,
    });
    if bridge_hub
        .send_to_client(target.bundle_id.as_deref(), &payload)
        .await
    {
        return Ok("sekans_kit".to_string());
    }

    let udid = resolved_udid
        .ok_or_else(|| anyhow!("No active iOS Simulator or device found (no booted simulator)"))?;
    let udid = validate_udid(udid)?;

    // 2. Direct deep link URL
    if screen.path.contains("://") {
        let url = validate_deep_link(&screen.path)?;
        run_simctl(&["openurl", udid, url]).await?;
        return Ok("openurl".to_string());
    }

    // 3. Target URL scheme + path
    if let Some(ref scheme) = target.scheme
        && !scheme.trim().is_empty()
        && screen.path.starts_with('/')
    {
        let trimmed = screen.path.trim_start_matches('/');
        let constructed = format!("{}://{trimmed}", scheme.trim());
        let url = validate_deep_link(&constructed)?;
        run_simctl(&["openurl", udid, url]).await?;
        return Ok("scheme_openurl".to_string());
    }

    // 4. Launch arguments
    if !screen.launch_args.is_empty() || screen.path.starts_with('-') {
        let bundle_id = target
            .bundle_id
            .as_deref()
            .ok_or_else(|| anyhow!("target.bundle_id is required for launch arguments"))?;
        let mut args = screen.launch_args.clone();
        if screen.path.starts_with('-') && args.is_empty() {
            args.extend(screen.path.split_whitespace().map(|s| s.to_string()));
        }
        relaunch_app(udid, bundle_id, &args).await?;
        return Ok("launch_args".to_string());
    }

    // 5. Fallback: ensure app is launched
    if let Some(ref bundle_id) = target.bundle_id {
        let bid = validate_bundle_id(bundle_id)?;
        run_simctl(&["launch", udid, bid]).await?;
        return Ok("launch".to_string());
    }

    Ok("noop".to_string())
}

pub async fn relaunch_app(udid: &str, bundle_id: &str, launch_args: &[String]) -> Result<()> {
    let udid = validate_udid(udid)?;
    let bundle_id = validate_bundle_id(bundle_id)?;
    let xcrun = find_xcrun_bin().ok_or_else(|| anyhow!("`xcrun` not found"))?;

    let mut cmd = Command::new(&xcrun);
    cmd.arg("simctl")
        .arg("launch")
        .arg("--terminate-running-process")
        .arg(udid)
        .arg(bundle_id);
    for arg in launch_args {
        cmd.arg(arg);
    }

    let out = cmd.output().await.context("Failed to run simctl launch")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        bail!("Failed to relaunch app: {stderr}");
    }
    Ok(())
}

pub async fn open_deep_link(udid: &str, url: &str) -> Result<()> {
    let udid = validate_udid(udid)?;
    let url = validate_deep_link(url)?;
    run_simctl(&["openurl", udid, url]).await?;
    Ok(())
}

async fn run_simctl(args: &[&str]) -> Result<String> {
    let xcrun = find_xcrun_bin().ok_or_else(|| anyhow!("`xcrun` not found"))?;
    let out = Command::new(&xcrun)
        .arg("simctl")
        .args(args)
        .output()
        .await
        .context("Failed to run xcrun simctl")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        bail!(
            "simctl error: {}",
            if !stderr.is_empty() { stderr } else { stdout }
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

pub async fn get_settings(udid: &str) -> Result<Value> {
    let udid = validate_udid(udid)?;
    let axe_bin = find_axe_bin().ok_or_else(|| anyhow!("`axe` not found"))?;
    let out = Command::new(&axe_bin)
        .args(["--output", "json", "settings", "show", "--udid", udid])
        .output()
        .await
        .context("Failed to run axe settings show")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        bail!("axe settings show error: {stderr}");
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    Ok(unwrap_axe_json(&stdout).unwrap_or_else(|| json!({ "raw": stdout.trim() })))
}

pub async fn apply_settings(
    udid: &str,
    appearance: Option<&str>,
    text_size: Option<&str>,
    status_bar_preset: Option<&str>,
) -> Result<Value> {
    let udid = validate_udid(udid)?;
    let axe_bin = find_axe_bin().ok_or_else(|| anyhow!("`axe` not found"))?;

    if let Some(app) = appearance
        && !ALLOWED_APPEARANCES.contains(&app)
    {
        bail!("Invalid appearance value: {app} (expected light or dark)");
    }
    if let Some(ts) = text_size
        && !ALLOWED_TEXT_SIZES.contains(&ts)
    {
        bail!("Invalid text_size value: {ts}");
    }
    if let Some(sb) = status_bar_preset
        && !ALLOWED_STATUS_BAR_PRESETS.contains(&sb)
    {
        bail!("Invalid status_bar_preset value: {sb} (expected screenshot or clear)");
    }

    let mut result = json!({ "ok": true });

    if appearance.is_some() || text_size.is_some() {
        let mut cmd = Command::new(&axe_bin);
        cmd.args(["--output", "json", "settings", "set", "--udid", udid]);
        if let Some(app) = appearance {
            cmd.arg("--appearance").arg(app);
        }
        if let Some(ts) = text_size {
            cmd.arg("--text-size").arg(ts);
        }
        let out = cmd.output().await.context("Failed to run axe settings set")?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            bail!("axe settings set error: {stderr}");
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        if let Some(parsed) = unwrap_axe_json(&stdout) {
            result["settings"] = parsed;
        }
    }

    if let Some(sb) = status_bar_preset {
        let mut cmd = Command::new(&axe_bin);
        if sb == "screenshot" {
            cmd.args(["settings", "status-bar", "preset", "screenshot", "--udid", udid]);
        } else {
            cmd.args(["settings", "status-bar", "clear", "--udid", udid]);
        }
        let out = cmd
            .output()
            .await
            .context("Failed to run axe settings status-bar")?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            bail!("axe settings status-bar error: {stderr}");
        }
        result["status_bar_preset"] = json!(sb);
    }

    Ok(result)
}

pub async fn capture_screenshot(udid: &str, output_path: &Path) -> Result<()> {
    let udid = validate_udid(udid)?;
    if let Some(parent) = output_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    if let Some(axe_bin) = find_axe_bin() {
        let out = Command::new(&axe_bin)
            .arg("screenshot")
            .arg("--udid")
            .arg(udid)
            .arg("--output")
            .arg(output_path)
            .output()
            .await;
        if let Ok(o) = out
            && o.status.success()
            && output_path.is_file()
        {
            return Ok(());
        }
    }

    let xcrun = find_xcrun_bin().ok_or_else(|| anyhow!("Either axe or xcrun is required for screenshots"))?;
    let out = Command::new(&xcrun)
        .arg("simctl")
        .arg("io")
        .arg(udid)
        .arg("screenshot")
        .arg(output_path)
        .output()
        .await
        .context("Failed to run simctl io screenshot")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        bail!("Failed to capture screenshot: {stderr}");
    }
    Ok(())
}

// ============================= SIMCTL LOG STREAMER =============================

pub fn parse_simctl_log_line(line: &str) -> Option<RuntimeErrorEntry> {
    let trimmed = line.trim();
    if !trimmed.starts_with('{') {
        return None;
    }
    let val: Value = serde_json::from_str(trimmed).ok()?;
    let msg_type = val
        .get("messageType")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let kind = match msg_type.to_ascii_lowercase().as_str() {
        "fault" => "ios_fault",
        "error" => "ios_error",
        _ => return None,
    };
    let message = val
        .get("eventMessage")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();

    let subsystem = val
        .get("subsystem")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty());
    let category = val
        .get("category")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty());
    let proc_name = val
        .get("processImagePath")
        .and_then(|v| v.as_str())
        .and_then(|p| p.rsplit('/').next())
        .filter(|s| !s.is_empty());

    let source = match (subsystem, category, proc_name) {
        (Some(sub), Some(cat), _) => Some(format!("{sub} · {cat}")),
        (Some(sub), None, _) => Some(sub.to_string()),
        (None, _, Some(proc)) => Some(proc.to_string()),
        _ => None,
    };
    let timestamp = val
        .get("timestamp")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| Some(Utc::now().to_rfc3339()));

    Some(crate::server::normalize_runtime_error(RuntimeErrorEntry {
        kind: kind.to_string(),
        message,
        source,
        screen_id: None,
        timestamp,
    }))
}

pub fn build_log_predicate(bundle_id: &str) -> Result<String> {
    let clean_bid = validate_bundle_id(bundle_id)?;
    let proc_name = clean_bid.rsplit('.').next().unwrap_or(clean_bid);
    Ok(format!(
        "subsystem == \"{clean_bid}\" OR process ==[c] \"{proc_name}\""
    ))
}

pub fn spawn_log_watcher(
    udid: String,
    bundle_id: String,
    runtime_errors: Arc<RwLock<Vec<RuntimeErrorEntry>>>,
    events_tx: broadcast::Sender<StudioPushEvent>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let Ok(clean_udid) = validate_udid(&udid) else {
            return;
        };
        let Ok(predicate) = build_log_predicate(&bundle_id) else {
            return;
        };
        let Some(xcrun) = find_xcrun_bin() else {
            return;
        };

        let mut cmd = Command::new(&xcrun);
        cmd.arg("simctl")
            .arg("spawn")
            .arg(clean_udid)
            .arg("log")
            .arg("stream")
            .arg("--style")
            .arg("ndjson")
            .arg("--level")
            .arg("error")
            .arg("--predicate")
            .arg(&predicate)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let Ok(mut child) = cmd.spawn() else {
            debug!(udid = %clean_udid, "Failed to start simctl log stream");
            return;
        };

        if let Some(stderr) = child.stderr.take() {
            tokio::spawn(async move {
                let mut err_lines = BufReader::new(stderr).lines();
                while let Ok(Some(_)) = err_lines.next_line().await {}
            });
        }

        let Some(stdout) = child.stdout.take() else {
            return;
        };
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(entry) = parse_simctl_log_line(&line) {
                {
                    let mut errs = runtime_errors.write().await;
                    errs.push(entry);
                    if errs.len() > 100 {
                        let drop_n = errs.len() - 100;
                        errs.drain(0..drop_n);
                    }
                }
                let _ = events_tx.send(StudioPushEvent::TelemetryUpdated);
            }
        }
        let _ = child.wait().await;
    })
}

// ============================= SEKANSKIT BRIDGE HUB =============================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SekansKitSourceEntry {
    pub view_name: String,
    pub file: String,
    pub line: u32,
    #[serde(default)]
    pub props: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConnectedClientInfo {
    pub client_id: String,
    pub bundle_id: Option<String>,
    pub device_name: Option<String>,
    pub routes: Vec<String>,
}

struct ConnectedClient {
    info: ConnectedClientInfo,
    tx: mpsc::UnboundedSender<String>,
}

#[derive(Clone, Default)]
pub struct IosBridgeHub {
    clients: Arc<RwLock<HashMap<String, ConnectedClient>>>,
    source_map: Arc<RwLock<HashMap<String, SekansKitSourceEntry>>>,
    active_udids: Arc<RwLock<HashMap<String, String>>>,
    log_watchers: Arc<RwLock<HashMap<String, tokio::task::JoinHandle<()>>>>,
}

impl IosBridgeHub {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn register_client(
        &self,
        client_id: String,
        tx: mpsc::UnboundedSender<String>,
    ) {
        let info = ConnectedClientInfo {
            client_id: client_id.clone(),
            bundle_id: None,
            device_name: None,
            routes: Vec::new(),
        };
        self.clients
            .write()
            .await
            .insert(client_id, ConnectedClient { info, tx });
    }

    pub async fn unregister_client(&self, client_id: &str) {
        self.clients.write().await.remove(client_id);
    }

    pub async fn update_hello(
        &self,
        client_id: &str,
        bundle_id: Option<String>,
        device_name: Option<String>,
        routes: Vec<String>,
    ) {
        if let Some(c) = self.clients.write().await.get_mut(client_id) {
            c.info.bundle_id = bundle_id;
            c.info.device_name = device_name;
            c.info.routes = routes;
        }
    }

    pub async fn upsert_source_entries(&self, entries: HashMap<String, SekansKitSourceEntry>) {
        let mut map = self.source_map.write().await;
        for (id, entry) in entries {
            if map.len() >= 2000 && !map.contains_key(&id) {
                break;
            }
            map.insert(id, entry);
        }
    }

    pub async fn source_map_snapshot(&self) -> HashMap<String, SekansKitSourceEntry> {
        self.source_map.read().await.clone()
    }

    fn find_client<'a>(
        clients: &'a HashMap<String, ConnectedClient>,
        bundle_id: Option<&str>,
    ) -> Option<&'a ConnectedClient> {
        let matching = clients.values().find(|c| match bundle_id {
            Some(bid) => c.info.bundle_id.as_deref() == Some(bid),
            None => true,
        });
        matching.or_else(|| {
            if clients.len() == 1 {
                clients.values().next()
            } else {
                None
            }
        })
    }

    pub async fn is_connected_for(&self, bundle_id: Option<&str>) -> bool {
        let clients = self.clients.read().await;
        Self::find_client(&clients, bundle_id).is_some()
    }

    pub async fn connected_clients(&self) -> Vec<ConnectedClientInfo> {
        self.clients
            .read()
            .await
            .values()
            .map(|c| c.info.clone())
            .collect()
    }

    pub async fn send_to_client(&self, bundle_id: Option<&str>, payload: &Value) -> bool {
        let Ok(text) = serde_json::to_string(payload) else {
            return false;
        };
        let clients = self.clients.read().await;
        if let Some(client) = Self::find_client(&clients, bundle_id) {
            client.tx.send(text).is_ok()
        } else {
            false
        }
    }

    pub async fn set_active_udid(&self, target: &str, udid: String) {
        self.active_udids
            .write()
            .await
            .insert(target.to_string(), udid);
    }

    pub async fn get_active_udid(&self, target: &str) -> Option<String> {
        self.active_udids.read().await.get(target).cloned()
    }

    pub async fn restart_log_watcher(
        &self,
        target: &str,
        udid: String,
        bundle_id: String,
        runtime_errors: Arc<RwLock<Vec<RuntimeErrorEntry>>>,
        events_tx: broadcast::Sender<StudioPushEvent>,
    ) {
        let handle = spawn_log_watcher(udid, bundle_id, runtime_errors, events_tx);
        let mut watchers = self.log_watchers.write().await;
        if let Some(prev) = watchers.insert(target.to_string(), handle) {
            prev.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ax_tree_enriches_source_map_and_hit_tests_smallest_area() {
        let raw = r#"[
          {
            "AXRole": "AXApplication",
            "AXLabel": "DemoApp",
            "frame": { "x": 0, "y": 0, "width": 393, "height": 852 },
            "children": [
              {
                "AXRole": "AXGroup",
                "frame": { "x": 16, "y": 100, "width": 361, "height": 120 },
                "children": [
                  {
                    "AXRole": "AXButton",
                    "AXUniqueId": "checkout.payBtn",
                    "AXLabel": "Ödeme Yap",
                    "frame": { "x": 24, "y": 140, "width": 345, "height": 48 }
                  },
                  {
                    "AXRole": "AXStaticText",
                    "AXUniqueId": "checkout.payLabel",
                    "AXLabel": "Ödeme Yap",
                    "frame": { "x": 120, "y": 152, "width": 120, "height": 24 }
                  },
                  {
                    "AXRole": "AXSecureTextField",
                    "AXUniqueId": "checkout.cvv",
                    "AXLabel": "CVV",
                    "AXValue": "942",
                    "frame": { "x": 24, "y": 195, "width": 120, "height": 32 }
                  },
                  {
                    "AXRole": "AXStaticText",
                    "AXLabel": "https://alice:PRIVATE@service.test/login?code=PRIVATE token=PRIVATE",
                    "frame": { "x": 24, "y": 235, "width": 200, "height": 20 }
                  }
                ]
              }
            ]
          }
        ]"#;

        let mut source_map = HashMap::new();
        source_map.insert(
            "checkout.payBtn".to_string(),
            SekansKitSourceEntry {
                view_name: "PayButton".to_string(),
                file: "Features/Checkout/PayButton.swift".to_string(),
                line: 42,
                props: HashMap::from([
                    ("style".to_string(), "primary".to_string()),
                    ("password".to_string(), "PRIVATE".to_string()),
                    ("apiKey".to_string(), "PRIVATE".to_string()),
                    ("sessionId".to_string(), "PRIVATE".to_string()),
                ]),
            },
        );

        let nodes = parse_ax_tree(raw, &source_map).unwrap();
        assert_eq!(nodes.len(), 6);
        let cvv = nodes.iter().find(|n| n.id.as_deref() == Some("checkout.cvv")).unwrap();
        assert_eq!(cvv.value, None, "Text-entry AX values must be suppressed");
        let secret_text = nodes
            .iter()
            .find(|n| n.id.is_none() && n.role == "AXStaticText")
            .unwrap();
        assert!(!secret_text.label.as_deref().unwrap_or("").contains("PRIVATE"));
        assert!(!secret_text.path.contains("PRIVATE"));

        let btn = nodes
            .iter()
            .find(|n| n.id.as_deref() == Some("checkout.payBtn"))
            .unwrap();
        assert_eq!(
            btn.source_location.as_deref(),
            Some("Features/Checkout/PayButton.swift:42")
        );
        assert_eq!(btn.component_stack.as_deref(), Some("<PayButton>"));
        assert_eq!(
            btn.component_props.as_deref(),
            Some("apiKey=\"[REDACTED]\" password=\"[REDACTED]\" sessionId=\"[REDACTED]\" style=\"primary\"")
        );
        assert!(btn.path.contains("AXButton#checkout.payBtn"));

        // Point inside both button and inner text -> smallest area wins (StaticText)
        let hit_text = hit_test(&nodes, 150.0, 160.0).unwrap();
        assert_eq!(hit_text.id.as_deref(), Some("checkout.payLabel"));

        // Point inside button but outside text -> PayButton wins
        let hit_btn = hit_test(&nodes, 40.0, 160.0).unwrap();
        assert_eq!(hit_btn.id.as_deref(), Some("checkout.payBtn"));

        // Point outside all frames
        assert!(hit_test(&nodes, 999.0, 999.0).is_none());
    }

    #[test]
    fn validates_input_actions_and_rejects_invalid_values() {
        let udid = "A1B2C3D4-E5F6-7890-ABCD-EF1234567890";

        let ok_tap = build_input_command(udid, &IosInputAction::Tap { x: 196.5, y: 420.0 }).unwrap();
        assert_eq!(ok_tap.args[0], "tap");
        assert!(ok_tap.breadcrumb.contains("tap"));

        // NaN / Inf / out-of-bounds rejected
        assert!(build_input_command(udid, &IosInputAction::Tap { x: f64::NAN, y: 10.0 }).is_err());
        assert!(build_input_command(udid, &IosInputAction::Tap { x: f64::INFINITY, y: 10.0 }).is_err());
        assert!(build_input_command(udid, &IosInputAction::Tap { x: -1.0, y: 10.0 }).is_err());
        assert!(build_input_command(udid, &IosInputAction::Tap { x: 5001.0, y: 10.0 }).is_err());

        // Invalid button rejected; valid button accepted
        assert!(
            build_input_command(
                udid,
                &IosInputAction::Button {
                    name: "power; rm -rf /".into()
                }
            )
            .is_err()
        );
        let ok_btn = build_input_command(
            udid,
            &IosInputAction::Button {
                name: "home".into(),
            },
        )
        .unwrap();
        assert_eq!(ok_btn.args, vec!["button", "home", "--udid", udid]);

        // Type passes text over stdin so flag-like text cannot inject options
        let ok_type = build_input_command(
            udid,
            &IosInputAction::Type {
                text: "--help".into(),
            },
        )
        .unwrap();
        assert!(ok_type.args.contains(&"--stdin".to_string()));
        assert_eq!(ok_type.stdin_payload.as_deref(), Some("--help"));

        // Invalid UDID rejected
        assert!(validate_udid("--flag").is_err());
        assert!(validate_udid("abc def").is_err());
    }

    #[tokio::test]
    async fn raw_mjpeg_frame_parser_and_oom_guard() {
        // Valid 2-frame stream
        let f1 = b"\xff\xd8\xff\xe0JPEG1\xff\xd9";
        let f2 = b"\xff\xd8\xff\xe0JPEG22\xff\xd9";
        let mut wire = Vec::new();
        wire.extend_from_slice(&(f1.len() as u32).to_be_bytes());
        wire.extend_from_slice(f1);
        wire.extend_from_slice(&(f2.len() as u32).to_be_bytes());
        wire.extend_from_slice(f2);

        let mut reader = RawFrameReader::new(std::io::Cursor::new(wire));
        let r1 = reader.next_frame().await.unwrap().unwrap();
        assert_eq!(r1, f1);
        let chunk = format_mjpeg_chunk(&r1);
        assert!(chunk.starts_with(b"--sekansframe\r\nContent-Type: image/jpeg\r\n"));
        let r2 = reader.next_frame().await.unwrap().unwrap();
        assert_eq!(r2, f2);
        assert!(reader.next_frame().await.unwrap().is_none());

        // Zero-length frame rejected
        let mut zero_reader = RawFrameReader::new(std::io::Cursor::new(0u32.to_be_bytes().to_vec()));
        assert!(zero_reader.next_frame().await.is_err());

        // Oversized (> 20 MiB) frame rejected before allocation
        let huge = ((MAX_MJPEG_FRAME_BYTES as u32) + 1).to_be_bytes().to_vec();
        let mut huge_reader = RawFrameReader::new(std::io::Cursor::new(huge));
        assert!(huge_reader.next_frame().await.is_err());
    }

    #[tokio::test]
    async fn raw_frame_reader_is_cancel_safe_across_timeout_boundaries() {
        let (mut writer, reader_io) = tokio::io::duplex(64);
        let mut frame_reader = RawFrameReader::new(reader_io);

        let frame = b"\xff\xd8\xff\xe0CANCEL_SAFE_JPEG_PAYLOAD\xff\xd9";
        let len_bytes = (frame.len() as u32).to_be_bytes();

        // 1. Write only 2 of 4 header bytes -> timeout cancels mid-header
        writer.write_all(&len_bytes[..2]).await.unwrap();
        let timed_out_hdr = tokio::time::timeout(
            std::time::Duration::from_millis(25),
            frame_reader.next_frame(),
        )
        .await;
        assert!(timed_out_hdr.is_err());

        // 2. Write remaining 2 header bytes + first half of payload -> timeout cancels mid-payload
        let mid = frame.len() / 2;
        writer.write_all(&len_bytes[2..]).await.unwrap();
        writer.write_all(&frame[..mid]).await.unwrap();
        let timed_out_body = tokio::time::timeout(
            std::time::Duration::from_millis(25),
            frame_reader.next_frame(),
        )
        .await;
        assert!(timed_out_body.is_err());

        // 3. Write remaining payload bytes -> resumed next_frame() returns exact intact JPEG!
        writer.write_all(&frame[mid..]).await.unwrap();
        let recovered = frame_reader.next_frame().await.unwrap().unwrap();
        assert_eq!(recovered, frame);

        // 4. Clean EOF afterwards
        drop(writer);
        assert!(frame_reader.next_frame().await.unwrap().is_none());
    }

    #[test]
    fn parses_simctl_ndjson_log_lines_and_device_preference() {
        let err_line = r#"{"timestamp":"2026-12-19 15:00:00.000+0300","messageType":"Error","subsystem":"com.acme.demo","category":"network","eventMessage":"Request failed with 500"}"#;
        let parsed = parse_simctl_log_line(err_line).unwrap();
        assert_eq!(parsed.kind, "ios_error");
        assert_eq!(parsed.message, "Request failed with 500");
        assert_eq!(parsed.source.as_deref(), Some("com.acme.demo · network"));

        let secret_line = r#"{"messageType":"Error","subsystem":"com.acme.demo","eventMessage":"{\"password\":\"sensitive\"} https://example.test/login?code=exposed Bearer simsecret99"}"#;
        let parsed_secret = parse_simctl_log_line(secret_line).unwrap();
        assert!(!parsed_secret.message.contains("sensitive"));
        assert!(!parsed_secret.message.contains("code=exposed"));
        assert!(!parsed_secret.message.contains("simsecret99"));
        assert!(parsed_secret.message.contains("[REDACTED]"));

        let info_line = r#"{"messageType":"Info","eventMessage":"ignored"}"#;
        assert!(parse_simctl_log_line(info_line).is_none());

        let devices = vec![
            IosDevice {
                udid: "WATCH-1".into(),
                name: "Apple Watch Series 10".into(),
                state: "Booted".into(),
                runtime: "watchOS 11".into(),
                platform: "watchOS".into(),
                is_physical: false,
            },
            IosDevice {
                udid: "IPHONE-1".into(),
                name: "iPhone 16 Pro".into(),
                state: "Booted".into(),
                runtime: "iOS 18.2".into(),
                platform: "iOS".into(),
                is_physical: false,
            },
        ];
        assert_eq!(pick_preferred_device(&devices).as_deref(), Some("IPHONE-1"));
        assert_eq!(
            build_log_predicate("com.acme.demoapp").unwrap(),
            "subsystem == \"com.acme.demoapp\" OR process ==[c] \"demoapp\""
        );
    }

    #[test]
    fn parses_axe_v2_data_result_envelopes_for_simulators_devices_displays_and_settings() {
        // 1. list-simulators with AXe v2.0.4 data.result envelope
        let sims_json = r#"{
            "command": "list-simulators",
            "data": {
                "result": {
                    "simulators": [
                        {
                            "udid": "SIM-BOOTED-1",
                            "name": "iPhone 16 Pro",
                            "state": "Booted",
                            "runtime": "iOS 18.2"
                        },
                        {
                            "udid": "SIM-OFF-2",
                            "name": "iPhone 15",
                            "state": "Shutdown",
                            "runtime": "iOS 17.5"
                        }
                    ]
                }
            },
            "didError": false,
            "schema": "axe.output.command-result",
            "schemaVersion": "1"
        }"#;
        let sims = parse_axe_simulators_json(sims_json);
        assert_eq!(sims.len(), 2);
        assert_eq!(sims[0].udid, "SIM-BOOTED-1");
        assert!(sims[0].is_booted());
        assert!(!sims[1].is_booted());

        // 2. list-devices with AXe v2.0.4 checks array (connected vs disconnected vs unready)
        let phys_json = r#"{
            "command": "list-devices",
            "data": {
                "result": {
                    "devices": [
                        {
                            "udid": "PHYS-DISCONNECTED",
                            "name": "Offline iPhone",
                            "osVersion": "iOS 18.2",
                            "checks": [
                                { "id": "deviceNotConnected", "status": "unchecked" },
                                { "id": "developerMode", "status": "unchecked" }
                            ]
                        },
                        {
                            "udid": "PHYS-READY",
                            "name": "Desk iPhone 16",
                            "osVersion": "iOS 18.2",
                            "checks": [
                                { "id": "deviceNotConnected", "status": "ready" },
                                { "id": "developerMode", "status": "ready" }
                            ]
                        },
                        {
                            "udid": "PHYS-UNREADY",
                            "name": "Locked iPad",
                            "osVersion": "iPadOS 18.2",
                            "checks": [
                                { "id": "deviceNotConnected", "status": "ready" },
                                { "id": "developerMode", "status": "failed" }
                            ]
                        }
                    ]
                }
            },
            "didError": false
        }"#;
        let phys = parse_axe_physical_devices_json(phys_json);
        assert_eq!(phys.len(), 3);
        assert_eq!(phys[0].state, "Disconnected");
        assert!(!phys[0].is_booted());
        assert_eq!(phys[1].state, "Ready");
        assert!(phys[1].is_booted());
        assert_eq!(phys[2].state, "Unready");
        assert!(!phys[2].is_booted());
        assert_eq!(pick_preferred_device(&phys).as_deref(), Some("PHYS-READY"));

        // 3. displays with AXe v2.0.4 data.result + isActive + widthPoints/heightPoints
        let displays_json = r#"{
            "command": "displays",
            "data": {
                "result": {
                    "displays": [
                        { "id": 0, "isActive": false, "widthPoints": 320, "heightPoints": 568 },
                        { "id": 1, "isActive": true, "widthPoints": 402, "heightPoints": 874 }
                    ]
                }
            },
            "didError": false
        }"#;
        let disp = parse_displays_json(displays_json).unwrap();
        assert_eq!(disp, DisplayInfo { width: 402.0, height: 874.0 });

        // 4. settings with AXe v2.0.4 data.result envelope
        let settings_json = r#"{
            "command": "settings show",
            "data": {
                "result": {
                    "appearance": "dark",
                    "textSize": "extra-large"
                }
            },
            "didError": false
        }"#;
        let unwrapped = unwrap_axe_json(settings_json).unwrap();
        assert_eq!(unwrapped["appearance"], "dark");
        assert_eq!(unwrapped["textSize"], "extra-large");
    }

    #[tokio::test]
    async fn bridge_hub_single_client_fallback_is_consistent() {
        let hub = IosBridgeHub::new();
        let (tx, mut rx) = mpsc::unbounded_channel();
        hub.register_client("c1".into(), tx).await;
        hub.update_hello("c1", Some("com.acme.app.debug".into()), Some("iPhone".into()), vec![])
            .await;

        // Configured bundle_id without .debug suffix still matches single connected client consistently
        assert!(hub.is_connected_for(Some("com.acme.app")).await);
        assert!(
            hub.send_to_client(Some("com.acme.app"), &json!({ "type": "reload" }))
                .await
        );
        assert!(rx.try_recv().is_ok());
    }
}
