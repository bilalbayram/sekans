use crate::config::{AgentConfig, ForgejoConfig, ScreenConfig, TargetKind, write_atomic_file};
use crate::state::Pin;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

const DEFAULT_COMMAND_TIMEOUT_SECS: u64 = 30;
const MIN_COMMAND_TIMEOUT_SECS: u64 = 1;
const MAX_COMMAND_TIMEOUT_SECS: u64 = 300;
const MAX_SUBPROCESS_OUTPUT_BYTES: usize = 64 * 1024;
const MAX_ERROR_SNIPPET_CHARS: usize = 320;

#[derive(Debug, Clone, Serialize)]
pub struct AgentBridgeStatus {
    pub available: bool,
    pub mode: String,
    pub label: String,
    pub configured: bool,
    pub trusted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command_preview: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct AgentDispatchRequest {
    pub title: String,
    pub prompt: String,
    pub project_root: PathBuf,
    pub mcp_url: String,
    pub screen_id: String,
    pub screen_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DispatchedTask {
    pub task_id: String,
    pub link: Option<String>,
    pub adapter: String,
    pub summary: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ResolvedDispatch {
    McpOnly,
    Command {
        label: String,
        command: Vec<String>,
        timeout_secs: u64,
        fingerprint: String,
        command_preview: String,
        trusted: bool,
    },
}

impl ResolvedDispatch {
    pub fn resolve(
        cfg: Option<&AgentConfig>,
        project_root: &Path,
        cli_trusted: bool,
    ) -> Self {
        let Some(cfg) = cfg else {
            return Self::McpOnly;
        };
        if cfg.command.is_empty() || cfg.command[0].trim().is_empty() {
            return Self::McpOnly;
        }
        let label = cfg
            .label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Agent CLI")
            .to_string();
        let timeout_secs = cfg
            .timeout_secs
            .unwrap_or(DEFAULT_COMMAND_TIMEOUT_SECS)
            .clamp(MIN_COMMAND_TIMEOUT_SECS, MAX_COMMAND_TIMEOUT_SECS);
        let fingerprint = fingerprint_agent_command(&cfg.command);
        let command_preview = cfg.command.join(" ");
        let trusted = cli_trusted
            || is_scope_trusted(project_root, TrustScope::AgentCommand, &fingerprint);

        Self::Command {
            label,
            command: cfg.command.clone(),
            timeout_secs,
            fingerprint,
            command_preview,
            trusted,
        }
    }

    pub fn status(&self) -> AgentBridgeStatus {
        match self {
            Self::McpOnly => AgentBridgeStatus {
                available: false,
                mode: "mcp_only".to_string(),
                label: "MCP".to_string(),
                configured: false,
                trusted: false,
                command_preview: None,
                fingerprint: None,
                detail: "Streamable HTTP MCP is active. Connect any MCP-compatible agent or copy structured prompts directly.".to_string(),
            },
            Self::Command {
                label,
                fingerprint,
                command_preview,
                trusted,
                ..
            } => AgentBridgeStatus {
                available: *trusted,
                mode: "command".to_string(),
                label: label.clone(),
                configured: true,
                trusted: *trusted,
                command_preview: Some(command_preview.clone()),
                fingerprint: Some(fingerprint.clone()),
                detail: if *trusted {
                    format!("Outbound dispatch runs `{command_preview}` with the structured prompt on stdin.")
                } else {
                    format!(
                        "Outbound command `{command_preview}` requires local trust approval before execution."
                    )
                },
            },
        }
    }

    pub async fn dispatch(&self, req: &AgentDispatchRequest) -> Result<DispatchedTask> {
        match self {
            Self::McpOnly => bail!(
                "No outbound agent command is configured. Connect your agent to {} or copy the prompt from Studio.",
                req.mcp_url
            ),
            Self::Command {
                label,
                command,
                timeout_secs,
                trusted,
                ..
            } => {
                if !*trusted {
                    bail!(
                        "Project agent command is not locally trusted yet. Approve it in Studio (Agent tab) or launch Sekans with --trust."
                    );
                }
                dispatch_via_command(label, command, *timeout_secs, req).await
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustScope {
    AgentCommand,
    Forgejo,
}

impl TrustScope {
    fn key(self) -> &'static str {
        match self {
            Self::AgentCommand => "agent_command",
            Self::Forgejo => "forgejo",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct TrustStoreFile {
    #[serde(default)]
    entries: BTreeMap<String, TrustEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TrustEntry {
    fingerprint: String,
    summary: String,
    approved_at: String,
}

pub fn fingerprint_agent_command(command: &[String]) -> String {
    let joined = command.join("\0");
    sha256_hex(format!("agent-command:{joined}").as_bytes())
}

pub fn fingerprint_forgejo(cfg: &ForgejoConfig) -> String {
    let payload = format!(
        "forgejo:{}\0{}\0{}",
        cfg.base_url.trim().trim_end_matches('/'),
        cfg.repo.trim(),
        cfg.token_env.trim()
    );
    sha256_hex(payload.as_bytes())
}

fn trust_store_path() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("SEKANS_TRUST_STORE") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed).join("sekans").join("trust.json"));
        }
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|h| h.join(".config").join("sekans").join("trust.json"))
}

fn trust_entry_key(project_root: &Path, scope: TrustScope) -> String {
    let canon = project_root
        .canonicalize()
        .unwrap_or_else(|_| project_root.to_path_buf());
    format!("{}::{}", canon.display(), scope.key())
}

fn load_trust_store() -> TrustStoreFile {
    let Some(path) = trust_store_path() else {
        return TrustStoreFile::default();
    };
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return TrustStoreFile::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn is_scope_trusted(project_root: &Path, scope: TrustScope, fingerprint: &str) -> bool {
    let store = load_trust_store();
    let key = trust_entry_key(project_root, scope);
    store
        .entries
        .get(&key)
        .is_some_and(|entry| entry.fingerprint == fingerprint)
}

pub fn approve_scope_trust(
    project_root: &Path,
    scope: TrustScope,
    fingerprint: &str,
    summary: &str,
) -> Result<()> {
    let Some(path) = trust_store_path() else {
        bail!("Unable to determine local config directory for Sekans trust store.");
    };
    let mut store = load_trust_store();
    let key = trust_entry_key(project_root, scope);
    store.entries.insert(
        key,
        TrustEntry {
            fingerprint: fingerprint.to_string(),
            summary: summary.to_string(),
            approved_at: chrono::Utc::now().to_rfc3339(),
        },
    );
    let body = serde_json::to_vec_pretty(&store)?;
    write_atomic_file(&path, &body)
}

pub fn revoke_scope_trust(project_root: &Path, scope: TrustScope) -> Result<()> {
    let Some(path) = trust_store_path() else {
        return Ok(());
    };
    let mut store = load_trust_store();
    let key = trust_entry_key(project_root, scope);
    if store.entries.remove(&key).is_some() {
        let body = serde_json::to_vec_pretty(&store)?;
        write_atomic_file(&path, &body)?;
    }
    Ok(())
}
pub use crate::redact::{
    JS_REDACT_TEXT_FN, is_sensitive_field_key, redact_text, redact_text_truncated, sanitize_url,
};

pub fn format_agent_prompt(
    project_name: &str,
    screen: &ScreenConfig,
    target_kind: TargetKind,
    mcp_url: &str,
    user_prompt: &str,
    pins: &[&Pin],
    errors: &[String],
) -> String {
    let mut sections = vec![
        format!("# Sekans Visual Task: {}", screen.title),
        format!(
            "- **Project:** `{project_name}`\n- **Screen:** `{}` (`{}`)\n- **Target:** `{}` ({})\n- **Route:** `{}`\n- **Sekans MCP:** `{mcp_url}`",
            screen.title,
            screen.id,
            screen.target,
            match target_kind {
                TargetKind::Ios => "iOS Simulator",
                TargetKind::Web => "Web",
            },
            sanitize_url(&screen.path)
        ),
    ];

    if !screen.files.is_empty() {
        sections.push(format!(
            "## Related Source Files\n{}",
            screen
                .files
                .iter()
                .map(|f| format!("- `{f}`"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }

    if !user_prompt.trim().is_empty() {
        sections.push(format!("## Instructions\n{}", redact_text(user_prompt.trim())));
    }

    if !pins.is_empty() {
        let mut pin_lines = vec!["## Pinned UI Elements & Feedback".to_string()];
        for (i, pin) in pins.iter().enumerate() {
            pin_lines.push(format!("### Pin {} (id: `{}`)", i + 1, pin.id));
            pin_lines.push(format!("- **Note:** {}", redact_text(&pin.note)));
            if let Some(vp) = &pin.viewport {
                pin_lines.push(format!("- **Viewport:** `{vp}`"));
            }
            if let Some(url) = &pin.page_url {
                pin_lines.push(format!("- **Live URL:** `{}`", sanitize_url(url)));
            }
            if let Some(comp) = &pin.component_stack
                && !comp.trim().is_empty()
            {
                pin_lines.push(format!("- **Component Stack:** `{}`", redact_text(comp)));
            }
            if let Some(props) = &pin.component_props
                && !props.trim().is_empty()
            {
                pin_lines.push(format!("- **Props:** `{}`", redact_text(props)));
            }
            if let Some(loc) = &pin.source_location
                && !loc.trim().is_empty()
            {
                pin_lines.push(format!("- **Source Location:** `{loc}`"));
            }
            if let Some(sel) = &pin.selector {
                pin_lines.push(format!("- **Selector:** `{sel}`"));
            }
            if let Some(tag) = &pin.element_tag {
                pin_lines.push(format!("- **Element:** `<{tag}>`"));
            }
            if let Some(txt) = &pin.element_text
                && !txt.trim().is_empty()
            {
                let snippet: String = redact_text(txt.trim()).chars().take(160).collect();
                pin_lines.push(format!("- **Text:** `{snippet}`"));
            }
            if let Some(html) = &pin.html_snippet
                && !html.trim().is_empty()
            {
                let snippet: String = redact_text(html.trim()).chars().take(400).collect();
                pin_lines.push(format!("- **HTML:**\n```html\n{snippet}\n```"));
            }
            if !pin.breadcrumbs.is_empty() {
                pin_lines.push("- **User Actions Leading Here (Breadcrumbs):**".to_string());
                for b in &pin.breadcrumbs {
                    pin_lines.push(format!("  - {}", redact_text(b)));
                }
            }
            if !pin.failed_requests.is_empty() {
                pin_lines.push("- **Failed Network Requests:**".to_string());
                for r in &pin.failed_requests {
                    pin_lines.push(format!("  - `{}`", redact_text(r)));
                }
            }
        }
        sections.push(pin_lines.join("\n"));
    }

    if !errors.is_empty() {
        sections.push(format!(
            "## Recent Console / Network Errors\n{}",
            errors
                .iter()
                .map(|e| format!("- {}", redact_text(e)))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }

    let verify_line = match target_kind {
        TargetKind::Ios => format!(
            "## Verification Loop\n1. Inspect the relevant Swift/SwiftUI source files above.\n2. Apply the fix and rebuild/relaunch the app in iOS Simulator if needed.\n3. Confirm visually via Sekans MCP: call `sekans_navigate(screen_id=\"{}\", reload=true)` then `sekans_ios_inspect(target=\"{}\", capture_screenshot=true)`.\n4. Resolve each fixed pin via `sekans_resolve_pin(pin_id=\"...\")`.",
            screen.id, screen.target
        ),
        TargetKind::Web => format!(
            "## Verification Loop\n1. Inspect the relevant source files above.\n2. Apply the fix.\n3. Verify in Sekans Studio via MCP: call `sekans_navigate(screen_id=\"{}\", reload=true)`.\n4. Resolve each fixed pin via `sekans_resolve_pin(pin_id=\"...\")`.",
            screen.id
        ),
    };
    sections.push(verify_line);

    sections.join("\n\n")
}

async fn read_bounded<R: AsyncRead + Unpin>(mut reader: R, limit: usize) -> (Vec<u8>, bool) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut truncated = false;
    loop {
        match reader.read(&mut chunk).await {
            Ok(0) => break,
            Ok(n) => {
                let remaining = limit.saturating_sub(buf.len());
                if remaining > 0 {
                    buf.extend_from_slice(&chunk[..n.min(remaining)]);
                }
                if n > remaining {
                    truncated = true;
                }
            }
            Err(_) => break,
        }
    }
    (buf, truncated)
}

fn apply_sanitized_env(cmd: &mut Command, req: &AgentDispatchRequest) {
    const SAFE_KEYS: &[&str] = &[
        "PATH",
        "HOME",
        "USER",
        "LOGNAME",
        "SHELL",
        "LANG",
        "TERM",
        "TMPDIR",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_CACHE_HOME",
    ];
    cmd.env_clear();
    for key in SAFE_KEYS {
        if let Some(val) = std::env::var_os(key) {
            cmd.env(key, val);
        }
    }
    for (k, v) in std::env::vars_os() {
        if let Some(ks) = k.to_str()
            && ks.starts_with("LC_")
        {
            cmd.env(k, v);
        }
    }
    cmd.env("SEKANS_MCP_URL", &req.mcp_url)
        .env("SEKANS_PROJECT_ROOT", &req.project_root)
        .env("SEKANS_SCREEN_ID", &req.screen_id)
        .env("SEKANS_SCREEN_PATH", sanitize_url(&req.screen_path))
        .env("SEKANS_TITLE", &req.title);
}

async fn dispatch_via_command(
    label: &str,
    command: &[String],
    timeout_secs: u64,
    req: &AgentDispatchRequest,
) -> Result<DispatchedTask> {
    let program = &command[0];
    let args = &command[1..];

    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(&req.project_root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    apply_sanitized_env(&mut cmd, req);

    let mut child = cmd
        .spawn()
        .with_context(|| format!("Failed to spawn agent command `{program}`"))?;

    let mut stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let prompt_bytes = req.prompt.as_bytes().to_vec();

    let io_and_wait = async {
        let write_fut = async {
            if let Some(mut s) = stdin.take() {
                let _ = s.write_all(&prompt_bytes).await;
                let _ = s.shutdown().await;
            }
        };
        let stdout_fut = async {
            if let Some(out) = stdout {
                read_bounded(out, MAX_SUBPROCESS_OUTPUT_BYTES).await
            } else {
                (Vec::new(), false)
            }
        };
        let stderr_fut = async {
            if let Some(err) = stderr {
                read_bounded(err, MAX_SUBPROCESS_OUTPUT_BYTES).await
            } else {
                (Vec::new(), false)
            }
        };

        let (_, (stdout_bytes, stdout_trunc), (stderr_bytes, stderr_trunc)) =
            tokio::join!(write_fut, stdout_fut, stderr_fut);
        let status = child
            .wait()
            .await
            .with_context(|| format!("Failed waiting for `{program}`"))?;
        Ok::<_, anyhow::Error>((status, stdout_bytes, stdout_trunc, stderr_bytes, stderr_trunc))
    };

    let (status, stdout_bytes, stdout_trunc, stderr_bytes, stderr_trunc) =
        match tokio::time::timeout(Duration::from_secs(timeout_secs), io_and_wait).await {
            Ok(res) => res?,
            Err(_) => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                bail!(
                    "Agent command `{program}` timed out after {timeout_secs}s and was terminated."
                );
            }
        };

    let stdout_str = redact_text_truncated(&String::from_utf8_lossy(&stdout_bytes), stdout_trunc);
    let stderr_str = redact_text_truncated(&String::from_utf8_lossy(&stderr_bytes), stderr_trunc);

    if !status.success() {
        let detail = if !stderr_str.trim().is_empty() {
            stderr_str.trim()
        } else {
            stdout_str.trim()
        };
        let snippet: String = detail.chars().take(MAX_ERROR_SNIPPET_CHARS).collect();
        let trunc_note = if stderr_trunc || stdout_trunc {
            " (output truncated)"
        } else {
            ""
        };
        if snippet.is_empty() {
            bail!("Agent command `{program}` exited with {status}{trunc_note}");
        }
        bail!("Agent command `{program}` exited with {status}{trunc_note}: {snippet}");
    }

    let first_line = stdout_str
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(|s| s.chars().take(180).collect::<String>());
    let link = first_line
        .as_deref()
        .filter(|l| l.starts_with("http://") || l.starts_with("https://"))
        .map(str::to_string);

    Ok(DispatchedTask {
        task_id: format!("cmd-{}", &uuid::Uuid::new_v4().to_string()[..8]),
        link,
        adapter: label.to_string(),
        summary: first_line,
    })
}

/// Pure-Rust SHA-256 hex digest (zero external dependencies) for local trust fingerprints.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64) * 8;
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{NewPinInput, SekansState};

    #[test]
    fn resolve_dispatch_defaults_to_mcp_only_even_with_vendor_env() {
        let dir = std::env::temp_dir().join(format!("sekans-mcp-only-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let resolved = ResolvedDispatch::resolve(None, &dir, false);
        let status = resolved.status();
        assert!(!status.available);
        assert!(!status.configured);
        assert_eq!(status.mode, "mcp_only");
        assert_eq!(status.label, "MCP");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_dispatch_requires_trust_for_configured_command() {
        let dir = std::env::temp_dir().join(format!("sekans-trust-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = AgentConfig {
            label: Some("Codex CLI".into()),
            command: vec!["codex".into(), "exec".into()],
            timeout_secs: Some(45),
        };
        let untrusted = ResolvedDispatch::resolve(Some(&cfg), &dir, false);
        assert!(!untrusted.status().available);
        assert!(untrusted.status().configured);
        assert!(!untrusted.status().trusted);

        let trusted = ResolvedDispatch::resolve(Some(&cfg), &dir, true);
        assert!(trusted.status().available);
        assert!(trusted.status().trusted);
        assert_eq!(trusted.status().mode, "command");
        assert_eq!(trusted.status().label, "Codex CLI");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn redacts_urls_and_sensitive_tokens() {
        assert_eq!(
            sanitize_url("https://alice:s3cr3t@app.example.com:8443/checkout?token=abc#step2"),
            "https://app.example.com:8443/checkout"
        );
        assert_eq!(sanitize_url("/orders?session=xyz#top"), "/orders");
        assert_eq!(
            sanitize_url("/login?next=https://app.example.com/home?a=1"),
            "/login"
        );

        assert_eq!(
            sanitize_url("//user:pass@cdn.example.com/app?key=1#h"),
            "//cdn.example.com/app"
        );

        let redacted = redact_text(
            r#"{"password":"sensitive","token":"tok123"} https://example.test/login?code=exposed Authorization: Bearer super_secret_123 api_key=mysecret123 sk-1234567890abcdef"#,
        );
        assert!(!redacted.contains("sensitive"));
        assert!(!redacted.contains("tok123"));
        assert!(!redacted.contains("code=exposed"));
        assert!(redacted.contains("https://example.test/login"));
        assert!(!redacted.contains("super_secret_123"));
        assert!(!redacted.contains("mysecret123"));
        assert!(!redacted.contains("sk-1234567890abcdef"));

        // Dedicated URL sanitizer handles extra slashes, protocol-relative, and special single-slash URLs
        assert_eq!(
            sanitize_url("https:///bob:PRIVATE@host/path?code=q"),
            "https://host/path"
        );
        assert_eq!(
            sanitize_url("///bob:PRIVATE@host/path?code=q"),
            "//host/path"
        );
        assert_eq!(
            sanitize_url("http:/bob:PRIVATE@host/path#frag"),
            "http://host/path"
        );

        // Edge cases: multi-param URL with token=, relative route query, escaped quotes, truncated JSON string
        assert_eq!(
            redact_text("https://example.test/cb?token=abcd&code=exposed#fragment"),
            "https://example.test/cb"
        );
        assert_eq!(redact_text("/login?code=exposed"), "/login");
        let escaped_json = redact_text(r#"{"password":"first\"secondHalf"}"#);
        assert!(!escaped_json.contains("first"));
        assert!(!escaped_json.contains("secondHalf"));
        let truncated_json = redact_text(r#"{"password":"truncated_secret_value"#);
        assert!(!truncated_json.contains("truncated_secret_value"));

        // Additional Round 6 edge cases: optional userinfo, bracketed query params, embedded relative routes, trailing backslash
        for bad in [
            "https://:private-value@service.test/path",
            "https://private-value@service.test/path",
            "GET /login?fields[]=name&code=private-value",
            "redirect=/login?code=private-value",
            r#"{"password":"private-value\"#,
            r#"{"url":"https://service.test","password":"name@private-value"}"#,
            "{'url':'https://service.test','password':'name@private-value'}",
            "url:https://service.test/login?code=private-value",
            "GET /login?filter=(active)&code=private-value",
            "GET /login?name=O'Neil&code=private-value",
            "GET /login?filter=one,'two'&code=private-value",
            "https://alice:one,two@service.test/login",
            "https://alice:one;two@service.test/login",
            "https://alice:O'Neil@service.test/login",
            "https://alice:one,two=three@service.test/login",
            "https://alice:one;two=three@service.test/login",
            "https://alice:one,(two)@service.test/login",
            "(https://alice:one,(two)@service.test/login)",
            "https://alice:one,'two'@service.test/login",
            "https://alice:one,password=three@service.test/login",
            "https://alice:1234,password=three@service.test/login",
            "https://alice:1234;token:three@service.test/login",
            "url=https://service.test:8080,password=name@private-value",
            "url=https://service.test:8080,password=name@private.value",
            "url='https://a.test:80,password=name@private-value.example'",
            "https://alice:p@host/a→https://bob:private-value@host/b",
            "https://alice:p@host/a|https://bob:private-value@host/b",
            "https://alice:p@host/a🔗https://bob:private-value@host/b",
            "https://alice:p@host/a,https://bob:private-value@host/b",
            r#"{"config":{"data":"{\"password\":\"private-value\"}"}}"#,
            "<button>https://alice:private-value@service.test/login?code=private-value</button>",
            "🔗https://alice:private-value@service.test/login?code=private-value",
            "→https://alice:private-value@service.test/login?code=private-value",
            "|https://alice:private-value@service.test/login?code=private-value",
            "\u{00a0}https://alice:private-value@service.test/login?code=private-value",
            r#"button[aria-label="token=private-value"]"#,
            "https://alice:pass',word@service.test/login",
            r#"{"url":"https://alice:O'Neil@service.test/login"}"#,
            "url=https://service.test,password=name@private-value",
            "url=https://service.test;password=name@private-value",
            "url=https://service.test,'password':'name@private-value'",
            "https://alice:one,two@service.test,password=private-value",
            "url:/login?code=private-value",
            "route:/checkout#private-value",
        ] {
            let cleaned = redact_text(bad);
            assert!(
                !cleaned.contains("private-value")
                    && !cleaned.contains("one,two")
                    && !cleaned.contains("one;two")
                    && !cleaned.contains("one,(two)")
                    && !cleaned.contains("one,'two'")
                    && !cleaned.contains("one,password=three")
                    && !cleaned.contains("pass',word")
                    && !cleaned.contains("O'Neil"),
                "leaked secret for `{bad}` -> `{cleaned}`"
            );
        }
        assert_eq!(
            redact_text("https://alice:one,two=three@service.test/login"),
            "https://[REDACTED]@service.test/login"
        );
        assert_eq!(
            redact_text("https://alice:one;two=three@service.test/login"),
            "https://[REDACTED]@service.test/login"
        );
        assert_eq!(
            redact_text("https://alice:one,(two)@service.test/login"),
            "https://[REDACTED]@service.test/login"
        );
        assert_eq!(
            redact_text("(https://alice:one,(two)@service.test/login)"),
            "(https://[REDACTED]@service.test/login)"
        );
        assert_eq!(
            redact_text("url=https://service.test,'password':'name@private-value'"),
            "url=https://service.test,'password':'[REDACTED]'"
        );
        assert_eq!(
            redact_text("<button>https://alice:private@service.test/login?code=private-value</button>"),
            "<button>https://[REDACTED]@service.test/login</button>"
        );
        assert_eq!(
            redact_text("https://alice:1234,password=three@service.test/login"),
            "https://[REDACTED]"
        );
        assert_eq!(
            redact_text("https://alice:1234;token:three@service.test/login"),
            "https://[REDACTED]"
        );
        assert_eq!(
            redact_text("url=https://service.test:8080,password=name@private-value"),
            "url=https://[REDACTED]"
        );
        assert_eq!(
            redact_text("url=https://service.test:8080,password=name@private.value"),
            "url=https://[REDACTED]"
        );
        assert_eq!(
            redact_text("🔗https://alice:private@service.test/login?code=private-value"),
            "🔗https://[REDACTED]@service.test/login"
        );
        assert_eq!(
            redact_text("→https://alice:private@service.test/login?code=private-value"),
            "→https://[REDACTED]@service.test/login"
        );
        assert_eq!(
            redact_text("|https://alice:private@service.test/login?code=private-value"),
            "|https://[REDACTED]@service.test/login"
        );
        assert_eq!(
            redact_text("\u{00a0}https://alice:private@service.test/login?code=private-value"),
            "\u{00a0}https://[REDACTED]@service.test/login"
        );
        assert_eq!(
            redact_text("https://alice:p@host/a→https://bob:PRIVATE@host/b"),
            "https://[REDACTED]@host/a→https://[REDACTED]@host/b"
        );
        assert_eq!(
            redact_text("https://alice:p@host/a|https://bob:PRIVATE@host/b"),
            "https://[REDACTED]@host/a|https://[REDACTED]@host/b"
        );
        assert_eq!(
            redact_text("https://alice:p@host/a🔗https://bob:PRIVATE@host/b"),
            "https://[REDACTED]@host/a🔗https://[REDACTED]@host/b"
        );
        assert_eq!(
            redact_text("https://alice:p@host/a,https://bob:PRIVATE@host/b"),
            "https://[REDACTED]@host/a,https://[REDACTED]@host/b"
        );
        assert_eq!(
            redact_text("url='https://a.test:80,password=name@PRIVATE.value'"),
            "url='https://[REDACTED]'"
        );
        assert_eq!(
            redact_text(r#"{"config":{"data":"{\"password\":\"PRIVATE\"}"}}"#),
            r#"{"config":{"data":"{\"password\":\"[REDACTED]\"}"}}"#
        );
        // Round 14 regressions: authority-only adjacent URLs, quoted adjacent URLs, Unicode paths,
        // pipe in query, escaped inner quotes in nested JSON, Cookie/Set-Cookie, camelCase keys, truncated guard
        assert_eq!(
            redact_text("https://alice:p@host|https://bob:PRIVATE@host/b"),
            "https://[REDACTED]@host|https://[REDACTED]@host/b"
        );
        assert_eq!(
            redact_text("https://alice:p@host→https://bob:PRIVATE@host/b"),
            "https://[REDACTED]@host→https://[REDACTED]@host/b"
        );
        assert_eq!(
            redact_text(r#""https://alice:p@host/a,https://bob:PRIVATE@host/b""#),
            r#""https://[REDACTED]@host/a,https://[REDACTED]@host/b""#
        );
        assert_eq!(redact_text("/café?code=PRIVATE#PRIVATE"), "/café");
        assert_eq!(redact_text("https://host/ürün?code=PRIVATE"), "https://host/ürün");
        assert_eq!(redact_text("https://host/a?filter=x|y&code=PRIVATE"), "https://host/a");
        assert_eq!(
            redact_text(r#"Request failed {"data":"{\"password\":\"first\\\"PRIVATE\"}"}"#),
            r#"Request failed {"data":"{\"password\":\"[REDACTED]\"}"}"#
        );
        assert_eq!(redact_text("Cookie: sid=PRIVATE; preferred=dark"), "Cookie: [REDACTED]");
        assert_eq!(redact_text("Set-Cookie: sid=PRIVATE; Path=/"), "Set-Cookie: [REDACTED]");
        assert_eq!(
            redact_text(r#"{"data":"Cookie: session=PRIVATE"}"#),
            r#"{"data":"Cookie: [REDACTED]"}"#
        );
        assert!(is_sensitive_field_key("apiKey"));
        assert!(is_sensitive_field_key("sessionId"));
        assert_eq!(
            redact_text_truncated("https://bob:PRIVATExxxx", true),
            "https://[REDACTED]"
        );
        // Round 15 regressions: protocol-relative/parenthesized adjacent URLs, comma-URL query stripping,
        // quoted cookie values, Authorization: ApiKey, authKey/privateKey, apostrophe truncated authority, idempotence
        assert_eq!(
            redact_text("https://alice:p@host/a|//bob:PRIVATE@host/b"),
            "https://[REDACTED]@host/a|//[REDACTED]@host/b"
        );
        assert_eq!(
            redact_text("https://alice:p@host/a(https://bob:PRIVATE@host/b)"),
            "https://[REDACTED]@host/a(https://[REDACTED]@host/b)"
        );
        assert_eq!(
            redact_text("https://host/a?dest=https://a.example,https://b.example/path&code=PRIVATE"),
            "https://host/a"
        );
        assert_eq!(
            redact_text(r#"Cookie: sid="PRIVATE"; theme=dark"#),
            "Cookie: [REDACTED]"
        );
        assert_eq!(
            redact_text(r#"Set-Cookie: sid="PRIVATE"; Path=/"#),
            "Set-Cookie: [REDACTED]"
        );
        assert_eq!(
            redact_text("Authorization: ApiKey PRIVATE"),
            "Authorization: [REDACTED]"
        );
        assert_eq!(
            redact_text(r#"{"authKey":"PRIVATE","privateKey":"PRIVATE"}"#),
            r#"{"authKey":"[REDACTED]","privateKey":"[REDACTED]"}"#
        );
        assert_eq!(
            redact_text_truncated("https://bob:O'PRIVATEaaaa", true),
            "https://[REDACTED]"
        );
        // Idempotence: repeated redaction never accumulates closing brackets
        for sample in [
            "Error: apiKey=PRIVATE",
            r#"Cookie: sid="PRIVATE"; theme=dark"#,
            "Authorization: ApiKey PRIVATE",
            r#"{"authKey":"PRIVATE","password":"PRIVATE"}"#,
            "https://alice:p@host/a|//bob:PRIVATE@host/b",
        ] {
            let once = redact_text(sample);
            let twice = redact_text(&once);
            assert_eq!(once, twice, "redaction not idempotent for `{sample}`");
        }
        assert_eq!(
            redact_text("https://alice:one,two@service.test/login"),
            "https://[REDACTED]@service.test/login"
        );
        assert_eq!(
            redact_text("https://alice:one;two@service.test/login"),
            "https://[REDACTED]@service.test/login"
        );
        assert_eq!(
            redact_text("https://alice:O'Neil@service.test/login"),
            "https://[REDACTED]@service.test/login"
        );
        assert_eq!(
            redact_text("url=https://service.test,password=name@private-value"),
            "url=https://service.test,password=[REDACTED]"
        );
        assert_eq!(
            redact_text("url=https://service.test;password=name@private-value"),
            "url=https://service.test;password=[REDACTED]"
        );
        assert_eq!(
            redact_text("https://alice:one,two@service.test,password=private-value"),
            "https://[REDACTED]@service.test,password=[REDACTED]"
        );
        assert_eq!(
            redact_text("url:/login?code=private-value"),
            "url:/login"
        );
        assert_eq!(
            redact_text("route:/checkout#private-value"),
            "route:/checkout"
        );
        assert_eq!(
            redact_text("{'url':'https://service.test','password':'name@private-value'}"),
            "{'url':'https://service.test','password':'[REDACTED]'}"
        );
        assert_eq!(
            redact_text("url:https://service.test/login?code=private-value"),
            "url:https://service.test/login"
        );
        assert_eq!(
            redact_text("GET /login?filter=one,'two'&code=private-value"),
            "GET /login"
        );
        assert_eq!(
            redact_text(r#"{"url":"https://service.test","password":"name@private-value"}"#),
            r#"{"url":"https://service.test","password":"[REDACTED]"}"#
        );
        assert_eq!(
            redact_text("GET /login?filter=(active)&code=private-value"),
            "GET /login"
        );
        assert_eq!(
            redact_text("GET /login?name=O'Neil&code=private-value"),
            "GET /login"
        );
        // Execute the complete shared Rust/JS parity fixture corpus + idempotence check
        #[derive(Deserialize)]
        struct ParityCase {
            input: String,
            expected: String,
        }
        #[derive(Deserialize)]
        struct ParityFixture {
            cases: Vec<ParityCase>,
            truncated_cases: Vec<ParityCase>,
        }
        let fixture: ParityFixture =
            serde_json::from_str(include_str!("../tests/redact_parity_cases.json")).unwrap();
        assert!(fixture.cases.len() >= 30);
        for case in &fixture.cases {
            let once = redact_text(&case.input);
            assert_eq!(
                once, case.expected,
                "Rust parity mismatch for {:?}",
                case.input
            );
            let twice = redact_text(&once);
            assert_eq!(
                once, twice,
                "Rust redaction not idempotent for {:?}",
                case.input
            );
        }
        for case in &fixture.truncated_cases {
            let once = redact_text_truncated(&case.input, true);
            assert_eq!(
                once, case.expected,
                "Rust truncated parity mismatch for {:?}",
                case.input
            );
            let twice = redact_text_truncated(&once, true);
            assert_eq!(
                once, twice,
                "Rust truncated redaction not idempotent for {:?}",
                case.input
            );
        }
        // Verify shared JS redactor is injected cleanly into both Studio HTML and proxy bridge
        let html = crate::ui::studio_html();
        assert!(html.contains("function sekansRedactText("));
        assert!(!html.contains("/*__SEKANS_REDACT_JS__*/"));
        let bridge = crate::proxy::bridge_js(4190, false);
        assert!(bridge.contains("function sekansRedactText("));
    }

    #[test]
    fn format_agent_prompt_includes_screen_id_and_redacts_secrets() {
        let screen = ScreenConfig {
            id: "checkout".into(),
            group: "Shop".into(),
            title: "Checkout".into(),
            target: "web".into(),
            path: "/checkout?promo=secret".into(),
            description: None,
            thumbnail: None,
            files: vec!["src/Checkout.tsx".into()],
            checklist: vec![],
            viewport: None,
            launch_args: vec![],
        };
        let pin = SekansState::new_pin(NewPinInput {
            screen_id: "checkout".into(),
            note: "Button overflows with Bearer topsecret99".into(),
            page_url: Some("http://127.0.0.1:3000/checkout?token=abc".into()),
            ..Default::default()
        });
        let prompt = format_agent_prompt(
            "demo",
            &screen,
            TargetKind::Web,
            "http://127.0.0.1:4173/mcp",
            "Fix spacing",
            &[&pin],
            &["Console Error: password=hunter2".into()],
        );
        assert!(prompt.contains("http://127.0.0.1:4173/mcp"));
        assert!(prompt.contains("sekans_navigate(screen_id=\"checkout\", reload=true)"));
        assert!(!prompt.contains("topsecret99"));
        assert!(!prompt.contains("token=abc"));
        assert!(!prompt.contains("hunter2"));
    }

    #[tokio::test]
    async fn command_adapter_dispatches_via_stdin_and_blocks_untrusted() {
        let dir = std::env::temp_dir().join(format!("sekans-cmd-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let out_file = dir.join("received.txt");
        let cfg = AgentConfig {
            label: Some("Custom Agent".into()),
            command: vec![
                "sh".into(),
                "-c".into(),
                format!("cat > \"{}\"; echo https://example.com/run/1", out_file.display()),
            ],
            timeout_secs: Some(10),
        };
        let req = AgentDispatchRequest {
            title: "Fix header".into(),
            prompt: "Hello from Sekans".into(),
            project_root: dir.clone(),
            mcp_url: "http://127.0.0.1:4173/mcp".into(),
            screen_id: "home".into(),
            screen_path: "/".into(),
        };

        // Untrusted must be blocked
        let untrusted = ResolvedDispatch::resolve(Some(&cfg), &dir, false);
        assert!(untrusted.dispatch(&req).await.is_err());

        // Trusted succeeds
        let trusted = ResolvedDispatch::resolve(Some(&cfg), &dir, true);
        let task = trusted.dispatch(&req).await.unwrap();
        assert_eq!(task.adapter, "Custom Agent");
        assert_eq!(task.link.as_deref(), Some("https://example.com/run/1"));
        assert_eq!(std::fs::read_to_string(&out_file).unwrap(), "Hello from Sekans");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn command_adapter_enforces_timeout_and_missing_binary() {
        let dir = std::env::temp_dir().join(format!("sekans-cmd-timeout-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let req = AgentDispatchRequest {
            title: "Slow".into(),
            prompt: "test".into(),
            project_root: dir.clone(),
            mcp_url: "http://127.0.0.1:4173/mcp".into(),
            screen_id: "home".into(),
            screen_path: "/".into(),
        };

        let slow_cfg = AgentConfig {
            label: Some("Slow".into()),
            command: vec!["sh".into(), "-c".into(), "sleep 5".into()],
            timeout_secs: Some(1),
        };
        let slow = ResolvedDispatch::resolve(Some(&slow_cfg), &dir, true);
        let err = slow.dispatch(&req).await.unwrap_err().to_string();
        assert!(err.contains("timed out"), "unexpected error: {err}");

        let missing_cfg = AgentConfig {
            label: Some("Missing".into()),
            command: vec!["/nonexistent/sekans-missing-bin".into()],
            timeout_secs: Some(5),
        };
        let missing = ResolvedDispatch::resolve(Some(&missing_cfg), &dir, true);
        assert!(missing.dispatch(&req).await.is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
