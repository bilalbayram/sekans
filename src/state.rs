use crate::agent::{redact_text, sanitize_url};
use crate::config::write_atomic_file;
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScreenStatus {
    #[default]
    Pending,
    Flagged,
    Approved,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ScreenReview {
    #[serde(default)]
    pub status: ScreenStatus,
    #[serde(default)]
    pub checks: HashMap<usize, bool>,
    #[serde(default)]
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default)]
pub struct NewPinInput {
    pub screen_id: String,
    pub note: String,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub selector: Option<String>,
    pub element_tag: Option<String>,
    pub element_text: Option<String>,
    pub component_stack: Option<String>,
    pub component_props: Option<String>,
    pub source_location: Option<String>,
    pub html_snippet: Option<String>,
    pub page_url: Option<String>,
    pub viewport: Option<String>,
    pub breadcrumbs: Vec<String>,
    pub failed_requests: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pin {
    pub id: String,
    pub screen_id: String,
    pub note: String,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub selector: Option<String>,
    #[serde(default)]
    pub element_tag: Option<String>,
    #[serde(default)]
    pub element_text: Option<String>,
    #[serde(default)]
    pub component_stack: Option<String>,
    #[serde(default)]
    pub component_props: Option<String>,
    #[serde(default)]
    pub source_location: Option<String>,
    #[serde(default)]
    pub html_snippet: Option<String>,
    #[serde(default)]
    pub page_url: Option<String>,
    #[serde(default)]
    pub viewport: Option<String>,
    #[serde(default)]
    pub breadcrumbs: Vec<String>,
    #[serde(default)]
    pub failed_requests: Vec<String>,
    #[serde(default)]
    pub resolved: bool,
    #[serde(default)]
    pub forgejo_issue_url: Option<String>,
    #[serde(default)]
    pub forgejo_issue_number: Option<u64>,
    #[serde(default, alias = "t3_thread_id")]
    pub agent_task_id: Option<String>,
    #[serde(default, alias = "t3_thread_link")]
    pub agent_task_link: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentDispatchRecord {
    pub id: String,
    pub screen_id: String,
    #[serde(alias = "thread_id")]
    pub task_id: String,
    #[serde(default)]
    pub link: Option<String>,
    pub title: String,
    pub prompt: String,
    pub pin_count: usize,
    #[serde(default)]
    pub adapter: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SekansState {
    #[serde(default)]
    pub reviews: HashMap<String, ScreenReview>,
    #[serde(default)]
    pub pins: Vec<Pin>,
    #[serde(default, alias = "t3_launches")]
    pub agent_dispatches: Vec<AgentDispatchRecord>,
}

fn clean_opt(opt: Option<String>, max_chars: usize) -> Option<String> {
    opt.map(|s| redact_text(s.trim()).chars().take(max_chars).collect::<String>())
        .filter(|s| !s.is_empty())
}

fn clamp_coord(v: Option<f64>) -> Option<f64> {
    v.filter(|n| n.is_finite()).map(|n| n.clamp(0.0, 1.0))
}

fn is_valid_pin_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl Pin {
    /// Applies the canonical pin ID validation, coordinate clamping, URL stripping,
    /// and credential redaction rules. Used identically on newly created pins and
    /// on persisted pins loaded from disk (e.g. upgrades from older Sekans versions).
    pub fn sanitize(&mut self) {
        if !is_valid_pin_id(&self.id) {
            self.id = Uuid::new_v4().to_string();
        }
        self.note = redact_text(self.note.trim());
        self.x = clamp_coord(self.x);
        self.y = clamp_coord(self.y);
        self.selector = clean_opt(self.selector.take(), 280);
        self.element_tag = clean_opt(self.element_tag.take(), 64);
        self.element_text = clean_opt(self.element_text.take(), 240);
        self.component_stack = clean_opt(self.component_stack.take(), 400);
        self.component_props = clean_opt(self.component_props.take(), 400);
        self.source_location = clean_opt(self.source_location.take(), 280);
        self.html_snippet = clean_opt(self.html_snippet.take(), 800);
        self.page_url = self
            .page_url
            .take()
            .map(|u| sanitize_url(&u))
            .filter(|u| !u.is_empty());
        self.viewport = clean_opt(self.viewport.take(), 64);
        self.breadcrumbs = std::mem::take(&mut self.breadcrumbs)
            .into_iter()
            .take(16)
            .map(|b| redact_text(&b).chars().take(200).collect())
            .collect();
        self.failed_requests = std::mem::take(&mut self.failed_requests)
            .into_iter()
            .take(16)
            .map(|r| redact_text(&r).chars().take(260).collect())
            .collect();
        self.forgejo_issue_url = self
            .forgejo_issue_url
            .take()
            .map(|u| sanitize_url(&u))
            .filter(|u| !u.is_empty());
        self.agent_task_link = self
            .agent_task_link
            .take()
            .map(|u| sanitize_url(&u))
            .filter(|u| !u.is_empty());
    }
}

impl SekansState {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read state file: {}", path.display()))?;
        let mut parsed: Self = serde_json::from_str(&raw)
            .with_context(|| format!("Invalid state JSON: {}", path.display()))?;
        for pin in &mut parsed.pins {
            pin.sanitize();
        }
        for dispatch in &mut parsed.agent_dispatches {
            dispatch.title = redact_text(dispatch.title.trim());
            dispatch.prompt = redact_text(dispatch.prompt.trim());
            dispatch.link = dispatch
                .link
                .take()
                .map(|u| sanitize_url(&u))
                .filter(|u| !u.is_empty());
        }
        Ok(parsed)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let body = serde_json::to_vec_pretty(self)?;
        write_atomic_file(path, &body)
    }

    pub fn new_pin(input: NewPinInput) -> Pin {
        let mut pin = Pin {
            id: Uuid::new_v4().to_string(),
            screen_id: input.screen_id,
            note: input.note,
            x: input.x,
            y: input.y,
            selector: input.selector,
            element_tag: input.element_tag,
            element_text: input.element_text,
            component_stack: input.component_stack,
            component_props: input.component_props,
            source_location: input.source_location,
            html_snippet: input.html_snippet,
            page_url: input.page_url,
            viewport: input.viewport,
            breadcrumbs: input.breadcrumbs,
            failed_requests: input.failed_requests,
            resolved: false,
            forgejo_issue_url: None,
            forgejo_issue_number: None,
            agent_task_id: None,
            agent_task_link: None,
            created_at: Utc::now(),
        };
        pin.sanitize();
        pin
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_save_load_and_legacy_pin_compat() {
        let dir = std::env::temp_dir().join(format!("sekans-state-test-{}", Uuid::new_v4()));
        let path = dir.join("state.json");

        // Legacy v0.3.0 pin JSON without new fields + pre-redaction legacy secrets
        let legacy = r#"{
            "reviews": { "home": { "status": "flagged", "checks": { "0": true } } },
            "pins": [
                {
                    "id": "p1",
                    "screen_id": "home",
                    "note": "Legacy pin password=private-value",
                    "page_url": "https://alice:old@service.test/login?code=private-value",
                    "element_text": "https://alice:one,two@service.test/login?code=private-value",
                    "forgejo_issue_url": "https://alice:private@forge.test/issues/1?code=private-value",
                    "agent_task_link": "https://alice:private@agent.test/run/1?token=private-value",
                    "created_at": "2026-01-01T00:00:00Z"
                },
                {
                    "id": "bad');alert(1)//",
                    "screen_id": "home",
                    "note": "Untrusted ID pin",
                    "created_at": "2026-01-01T00:00:00Z"
                }
            ],
            "t3_launches": []
        }"#;
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, legacy).unwrap();

        let mut loaded = SekansState::load(&path).unwrap();
        assert_eq!(loaded.pins.len(), 2);
        assert_eq!(loaded.pins[0].id, "p1");
        assert!(!loaded.pins[0].note.contains("private-value"));
        assert_eq!(
            loaded.pins[0].page_url.as_deref(),
            Some("https://service.test/login")
        );
        assert_eq!(
            loaded.pins[0].element_text.as_deref(),
            Some("https://[REDACTED]@service.test/login")
        );
        assert_eq!(
            loaded.pins[0].forgejo_issue_url.as_deref(),
            Some("https://forge.test/issues/1")
        );
        assert_eq!(
            loaded.pins[0].agent_task_link.as_deref(),
            Some("https://agent.test/run/1")
        );
        assert!(is_valid_pin_id(&loaded.pins[1].id));
        assert!(!loaded.pins[1].id.contains("alert"));
        assert!(loaded.pins[0].breadcrumbs.is_empty());
        assert!(loaded.pins[0].failed_requests.is_empty());
        assert_eq!(loaded.reviews["home"].status, ScreenStatus::Flagged);

        let pin = SekansState::new_pin(NewPinInput {
            screen_id: "home".into(),
            note: "New pin with Bearer secret123".into(),
            x: Some(0.5),
            y: Some(0.5),
            selector: Some("[data-testid=\"save\"]".into()),
            element_tag: Some("button".into()),
            element_text: Some("Save".into()),
            component_stack: Some("<App> › <SaveBtn>".into()),
            component_props: Some("variant=primary".into()),
            source_location: Some("src/SaveBtn.tsx:12".into()),
            html_snippet: Some("<button>Save</button>".into()),
            page_url: Some("http://127.0.0.1:3000/home?token=abc#frag".into()),
            viewport: Some("desktop".into()),
            breadcrumbs: vec!["click button[data-testid=\"save\"]".into()],
            failed_requests: vec!["500 POST /api/save".into()],
        });
        assert!(!pin.note.contains("secret123"));
        assert_eq!(pin.page_url.as_deref(), Some("http://127.0.0.1:3000/home"));
        loaded.pins.push(pin);
        loaded.save(&path).unwrap();

        let reloaded = SekansState::load(&path).unwrap();
        assert_eq!(reloaded.pins.len(), 3);
        assert_eq!(reloaded.pins[2].breadcrumbs.len(), 1);
        assert_eq!(reloaded.pins[2].failed_requests.len(), 1);
        assert_eq!(reloaded.pins[2].component_props.as_deref(), Some("variant=primary"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
