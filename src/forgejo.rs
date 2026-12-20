use crate::agent::{redact_text, sanitize_url};
use crate::config::{ForgejoConfig, ScreenConfig};
use crate::state::Pin;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
struct CreateIssueBody {
    title: String,
    body: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    labels: Vec<u64>,
}

#[derive(Debug, Deserialize)]
struct LabelItem {
    id: u64,
    name: String,
}

#[derive(Debug, Deserialize)]
pub struct CreatedIssue {
    pub number: u64,
    pub html_url: String,
}

pub async fn create_issue_for_pin(
    http: &reqwest::Client,
    cfg: &ForgejoConfig,
    token: &str,
    screen: &ScreenConfig,
    pin: &Pin,
) -> Result<CreatedIssue> {
    let base = cfg.base_url.trim_end_matches('/');
    let api = format!("{base}/api/v1/repos/{}", cfg.repo);

    // Resolve label IDs if configured
    let mut label_ids = Vec::new();
    if !cfg.labels.is_empty() {
        let resp = http
            .get(format!("{api}/labels?limit=100"))
            .header("Authorization", format!("token {token}"))
            .send()
            .await
            .context("Failed to fetch Forgejo labels")?;
        if resp.status().is_success() {
            let existing: Vec<LabelItem> = resp.json().await.unwrap_or_default();
            for wanted in &cfg.labels {
                if let Some(found) = existing.iter().find(|l| l.name.eq_ignore_ascii_case(wanted)) {
                    label_ids.push(found.id);
                }
            }
        }
    }

    let short_note: String = redact_text(pin.note.lines().next().unwrap_or("Screen feedback"))
        .chars()
        .take(72)
        .collect();
    let title = format!("[Sekans · {}] {}", screen.title, short_note);

    let mut body_parts = vec![
        format!("### Screen: `{}` ({})", screen.title, screen.group),
        format!("- **Route:** `{}` (`{}`)", sanitize_url(&screen.path), screen.target),
    ];
    if let Some(vp) = &pin.viewport {
        body_parts.push(format!("- **Viewport:** `{vp}`"));
    }
    if let Some(url) = &pin.page_url {
        body_parts.push(format!("- **Live URL:** `{}`", sanitize_url(url)));
    }
    if let Some(comp) = &pin.component_stack
        && !comp.trim().is_empty()
    {
        body_parts.push(format!("- **Component:** `{}`", redact_text(comp)));
    }
    if let Some(loc) = &pin.source_location
        && !loc.trim().is_empty()
    {
        body_parts.push(format!("- **Source:** `{loc}`"));
    }
    if let Some(sel) = &pin.selector {
        body_parts.push(format!("- **Selector:** `{sel}`"));
    }
    if let Some(txt) = &pin.element_text
        && !txt.trim().is_empty()
    {
        body_parts.push(format!(
            "- **Element Text:** `{}`",
            redact_text(txt.trim()).chars().take(120).collect::<String>()
        ));
    }
    if !screen.files.is_empty() {
        body_parts.push(format!(
            "- **Related Files:** {}",
            screen.files.iter().map(|f| format!("`{f}`")).collect::<Vec<_>>().join(", ")
        ));
    }
    body_parts.push(String::new());
    body_parts.push("### Feedback".to_string());
    body_parts.push(redact_text(&pin.note));
    body_parts.push(String::new());
    body_parts.push("---\n*Created via Sekans Studio.*".to_string());

    let resp = http
        .post(format!("{api}/issues"))
        .header("Authorization", format!("token {token}"))
        .json(&CreateIssueBody {
            title,
            body: body_parts.join("\n"),
            labels: label_ids,
        })
        .send()
        .await
        .context("Failed to send Forgejo issue request")?;

    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        bail!("Forgejo HTTP {status}: {text}");
    }

    let created: CreatedIssue = resp.json().await.context("Failed to parse Forgejo response")?;
    Ok(created)
}
