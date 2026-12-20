use anyhow::{Context, Result, bail};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SekansConfig {
    pub project: ProjectConfig,
    #[serde(default, alias = "t3", skip_serializing_if = "Option::is_none")]
    pub agent: Option<AgentConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgejo: Option<ForgejoConfig>,
    #[serde(default)]
    pub targets: HashMap<String, TargetConfig>,
    #[serde(default)]
    pub screens: Vec<ScreenConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectConfig {
    pub name: String,
    #[serde(default = "default_root")]
    pub root: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_file: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub capture_response_body: bool,
}

fn default_root() -> String {
    ".".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub command: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForgejoConfig {
    pub base_url: String,
    pub repo: String,
    #[serde(default = "default_forgejo_token_env")]
    pub token_env: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
}

fn default_forgejo_token_env() -> String {
    "FORGEJO_TOKEN".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    #[default]
    Web,
    Ios,
}

impl TargetKind {
    pub fn is_web(&self) -> bool {
        matches!(self, Self::Web)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetConfig {
    #[serde(default, skip_serializing_if = "TargetKind::is_web")]
    pub kind: TargetKind,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub udid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheme: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xcode_project: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct IosOverrides {
    pub enabled: bool,
    pub udid: Option<String>,
    pub bundle_id: Option<String>,
    pub scheme: Option<String>,
}

impl IosOverrides {
    pub fn any_set(&self) -> bool {
        self.enabled || self.udid.is_some() || self.bundle_id.is_some() || self.scheme.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenConfig {
    pub id: String,
    pub group: String,
    pub title: String,
    pub target: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checklist: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewport: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub launch_args: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ResolvedConfig {
    pub raw: SekansConfig,
    pub config_path: PathBuf,
    pub project_root: PathBuf,
    pub state_path: PathBuf,
    pub is_ephemeral: bool,
    pub ephemeral_screen_ids: HashSet<String>,
}

fn resolve_state_path(project_root: &Path, state_file: Option<&str>) -> Result<PathBuf> {
    match state_file {
        Some(p) => safe_join(project_root, p)
            .with_context(|| format!("Invalid project.state_file (must stay within project root): {p}")),
        None => safe_join(project_root, ".sekans/state.json")
            .context("Default state path `.sekans/state.json` escapes project root via symlink"),
    }
}

fn resolve_project_root(config_dir: &Path, raw_root: &str) -> Result<PathBuf> {
    let base_dir = if config_dir.file_name().and_then(|n| n.to_str()) == Some(".sekans") {
        config_dir.parent().unwrap_or(config_dir)
    } else {
        config_dir
    };
    let canon_base = base_dir
        .canonicalize()
        .unwrap_or_else(|_| base_dir.to_path_buf());
    let trimmed = raw_root.trim();
    if trimmed.is_empty() || trimmed == "." {
        return Ok(canon_base);
    }
    let root_path = Path::new(trimmed);
    if root_path.is_absolute() {
        let canon_target = root_path
            .canonicalize()
            .with_context(|| format!("Invalid project.root: {trimmed}"))?;
        if !canon_target.starts_with(&canon_base) {
            bail!(
                "project.root `{trimmed}` escapes configuration directory `{}`",
                canon_base.display()
            );
        }
        return Ok(canon_target);
    }
    safe_join(&canon_base, trimmed)
        .with_context(|| format!("project.root `{trimmed}` escapes configuration directory"))
}

impl ResolvedConfig {
    pub fn load(path: &Path) -> Result<Self> {
        let abs_config = if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()?.join(path)
        };
        let text = std::fs::read_to_string(&abs_config)
            .with_context(|| format!("Failed to read sekans config: {}", abs_config.display()))?;
        let raw: SekansConfig = toml::from_str(&text)
            .with_context(|| format!("Failed to parse sekans.toml: {}", abs_config.display()))?;

        let config_dir = abs_config.parent().unwrap_or_else(|| Path::new("."));
        let project_root = resolve_project_root(config_dir, &raw.project.root)?;
        let state_path = resolve_state_path(&project_root, raw.project.state_file.as_deref())?;

        Ok(Self {
            raw,
            config_path: abs_config,
            project_root,
            state_path,
            is_ephemeral: false,
            ephemeral_screen_ids: HashSet::new(),
        })
    }

    /// Loads an explicit config, or auto-locates `./sekans.toml` / `./.sekans/sekans.toml`,
    /// or runs zero-config project auto-discovery in `cwd` (optionally overriding target URL or iOS settings).
    pub fn load_or_discover(
        config_arg: Option<&Path>,
        url_override: Option<&str>,
        ios_overrides: Option<&IosOverrides>,
        cwd: &Path,
    ) -> Result<Self> {
        if let Some(explicit) = config_arg {
            let mut cfg = Self::load(explicit)?;
            if let Some(url) = url_override {
                apply_url_override(&mut cfg.raw, url);
            }
            if let Some(ios) = ios_overrides
                && ios.any_set()
            {
                apply_ios_overrides(&mut cfg.raw, ios);
            }
            return Ok(cfg);
        }

        // Check project-local config files automatically
        let candidates = [cwd.join("sekans.toml"), cwd.join(".sekans").join("sekans.toml")];
        for cand in &candidates {
            if cand.is_file() {
                let mut cfg = Self::load(cand)?;
                if let Some(url) = url_override {
                    apply_url_override(&mut cfg.raw, url);
                }
                if let Some(ios) = ios_overrides
                    && ios.any_set()
                {
                    apply_ios_overrides(&mut cfg.raw, ios);
                }
                return Ok(cfg);
            }
        }

        discover_project(cwd, url_override, true, ios_overrides)
    }

    pub fn save_toml(&self) -> Result<()> {
        let mut to_save = self.raw.clone();
        if !self.ephemeral_screen_ids.is_empty() {
            to_save
                .screens
                .retain(|s| !self.ephemeral_screen_ids.contains(&s.id));
        }
        let body =
            toml::to_string_pretty(&to_save).context("Failed to serialize sekans.toml")?;
        write_atomic_file(&self.config_path, body.as_bytes())
    }

    pub fn save_all_toml(&mut self) -> Result<()> {
        let body =
            toml::to_string_pretty(&self.raw).context("Failed to serialize sekans.toml")?;
        write_atomic_file(&self.config_path, body.as_bytes())?;
        self.ephemeral_screen_ids.clear();
        self.is_ephemeral = false;
        Ok(())
    }

    pub fn add_screen(&mut self, mut screen: ScreenConfig, persist: bool) -> Result<ScreenConfig> {
        if screen.target.trim().is_empty() {
            let mut keys: Vec<String> = self.raw.targets.keys().cloned().collect();
            keys.sort();
            screen.target = keys.into_iter().next().unwrap_or_else(|| "app".to_string());
        }
        let is_ios_target = self
            .raw
            .targets
            .get(&screen.target)
            .is_some_and(|t| t.kind == TargetKind::Ios);
        if !is_ios_target
            && !screen.path.starts_with('/')
            && !screen.path.contains("://")
            && !screen.path.starts_with('-')
        {
            screen.path = format!("/{}", screen.path);
        }
        if screen.title.trim().is_empty() {
            screen.title = title_from_path(&screen.path);
        }
        if screen.group.trim().is_empty() {
            screen.group = group_from_path(&screen.path);
        }
        let base_id = if screen.id.trim().is_empty() {
            slugify(&screen.title)
        } else {
            slugify(&screen.id)
        };
        let mut candidate = if base_id.is_empty() {
            "screen".to_string()
        } else {
            base_id
        };
        let mut suffix = 2usize;
        while self.raw.screens.iter().any(|s| s.id == candidate) {
            candidate = format!("{}-{suffix}", slugify(&screen.title));
            suffix += 1;
        }
        screen.id = candidate;

        let mut staged = self.clone();
        staged.raw.screens.push(screen.clone());
        if persist {
            staged.ephemeral_screen_ids.remove(&screen.id);
            staged.is_ephemeral = false;
            staged.save_toml()?;
        } else {
            staged.ephemeral_screen_ids.insert(screen.id.clone());
        }
        *self = staged;
        Ok(screen)
    }

    pub fn remove_screen(&mut self, screen_id: &str, persist: bool) -> Result<bool> {
        let mut staged = self.clone();
        let before = staged.raw.screens.len();
        staged.raw.screens.retain(|s| s.id != screen_id);
        let was_ephemeral = staged.ephemeral_screen_ids.remove(screen_id);
        let removed = staged.raw.screens.len() < before;
        if removed && (persist || (!staged.is_ephemeral && !was_ephemeral)) {
            staged.save_toml()?;
        }
        *self = staged;
        Ok(removed)
    }

    pub fn forgejo_token(&self) -> Option<String> {
        let cfg = self.raw.forgejo.as_ref()?;
        std::env::var(&cfg.token_env)
            .ok()
            .filter(|v| !v.trim().is_empty())
    }
}

fn apply_url_override(raw: &mut SekansConfig, url: &str) {
    let normalized = normalize_url(url);
    if raw.targets.is_empty() {
        raw.targets.insert(
            "app".to_string(),
            TargetConfig {
                kind: TargetKind::Web,
                url: normalized,
                label: Some("Local App".to_string()),
                proxy_port: None,
                udid: None,
                bundle_id: None,
                scheme: None,
                xcode_project: None,
            },
        );
    } else if raw.targets.len() == 1 {
        if let Some(t) = raw.targets.values_mut().next() {
            t.url = normalized;
        }
    } else if let Some(t) = raw.targets.get_mut("app") {
        t.url = normalized;
    } else if let Some(t) = raw.targets.get_mut("web") {
        t.url = normalized;
    } else {
        let mut keys: Vec<String> = raw.targets.keys().cloned().collect();
        keys.sort();
        if let Some(first) = keys.first()
            && let Some(t) = raw.targets.get_mut(first)
        {
            t.url = normalized;
        }
    }
}

fn apply_ios_overrides(raw: &mut SekansConfig, ios: &IosOverrides) {
    let target_key = raw
        .targets
        .iter()
        .find(|(_, t)| t.kind == TargetKind::Ios)
        .map(|(k, _)| k.clone())
        .or_else(|| {
            if raw.targets.contains_key("ios") {
                Some("ios".to_string())
            } else {
                None
            }
        });

    if let Some(key) = target_key
        && let Some(t) = raw.targets.get_mut(&key)
    {
        t.kind = TargetKind::Ios;
        if let Some(ref udid) = ios.udid {
            t.udid = Some(udid.clone());
        }
        if let Some(ref bundle_id) = ios.bundle_id {
            t.bundle_id = Some(bundle_id.clone());
        }
        if let Some(ref scheme) = ios.scheme {
            t.scheme = Some(scheme.clone());
        }
    } else if ios.enabled || ios.udid.is_some() || ios.bundle_id.is_some() || ios.scheme.is_some() {
        raw.targets.insert(
            "ios".to_string(),
            TargetConfig {
                kind: TargetKind::Ios,
                url: String::new(),
                label: Some("iOS Simulator".to_string()),
                proxy_port: None,
                udid: ios.udid.clone(),
                bundle_id: ios.bundle_id.clone(),
                scheme: ios.scheme.clone(),
                xcode_project: None,
            },
        );
    }
}

fn normalize_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else if trimmed.chars().all(|c| c.is_ascii_digit()) {
        format!("http://127.0.0.1:{trimmed}")
    } else {
        format!("http://{trimmed}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DetectedFramework {
    NextJs,
    TanStack,
    ViteReact,
    Generic,
}

impl DetectedFramework {
    fn label(self) -> &'static str {
        match self {
            Self::NextJs => "Next.js",
            Self::TanStack => "TanStack",
            Self::ViteReact => "Vite / React",
            Self::Generic => "Web App",
        }
    }

    fn default_port(self) -> u16 {
        match self {
            Self::NextJs => 3000,
            Self::TanStack => 3000,
            Self::ViteReact => 5173,
            Self::Generic => 3000,
        }
    }
}

/// Discovers project metadata, dev server URL (or native Swift/Xcode iOS target), and routes/screens from a directory without requiring sekans.toml.
pub fn discover_project(
    cwd: &Path,
    url_override: Option<&str>,
    probe_ports: bool,
    ios_overrides: Option<&IosOverrides>,
) -> Result<ResolvedConfig> {
    let project_root = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
    let has_pkg_json = project_root.join("package.json").is_file();
    let swift_meta = detect_swift_project(&project_root);
    let ios_forced = ios_overrides.is_some_and(|o| o.any_set());

    if (ios_forced && url_override.is_none())
        || ios_overrides.is_some_and(|o| o.enabled)
        || (swift_meta.is_some() && !has_pkg_json && url_override.is_none())
    {
        return discover_ios_project(
            project_root,
            swift_meta.unwrap_or_default(),
            ios_overrides,
        );
    }

    let (pkg_name, framework, script_port) = inspect_package_json(&project_root);

    let folder_name = project_root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Sekans Project")
        .to_string();
    let project_name = pkg_name.unwrap_or(folder_name);

    let target_url = if let Some(u) = url_override {
        normalize_url(u)
    } else {
        let preferred_port = script_port.unwrap_or_else(|| framework.default_port());
        let chosen_port = if probe_ports {
            probe_local_dev_port(preferred_port).unwrap_or(preferred_port)
        } else {
            preferred_port
        };
        format!("http://127.0.0.1:{chosen_port}")
    };

    let mut targets = HashMap::new();
    targets.insert(
        "app".to_string(),
        TargetConfig {
            kind: TargetKind::Web,
            url: target_url,
            label: Some(format!("{} (Local)", framework.label())),
            proxy_port: None,
            udid: None,
            bundle_id: None,
            scheme: None,
            xcode_project: None,
        },
    );

    let mut screens = scan_project_screens(&project_root, "app");
    if screens.is_empty() {
        screens.push(ScreenConfig {
            id: "home".to_string(),
            group: "General".to_string(),
            title: "Home".to_string(),
            target: "app".to_string(),
            path: "/".to_string(),
            description: None,
            thumbnail: None,
            files: Vec::new(),
            checklist: vec![
                "Page loads with zero console or network errors".to_string(),
                "No horizontal overflow on desktop and mobile (390px)".to_string(),
            ],
            viewport: None,
            launch_args: Vec::new(),
        });
    }

    let raw = SekansConfig {
        project: ProjectConfig {
            name: project_name,
            root: ".".to_string(),
            state_file: None,
            capture_response_body: false,
        },
        agent: None,
        forgejo: None,
        targets,
        screens,
    };

    let state_path = resolve_state_path(&project_root, None)?;

    Ok(ResolvedConfig {
        raw,
        config_path: project_root.join("sekans.toml"),
        state_path,
        project_root,
        is_ephemeral: true,
        ephemeral_screen_ids: HashSet::new(),
    })
}

#[derive(Debug, Clone, Default)]
struct SwiftProjectMeta {
    project_name: Option<String>,
    xcode_project: Option<String>,
    bundle_id: Option<String>,
    scheme: Option<String>,
}

fn ios_default_checklist() -> Vec<String> {
    vec![
        "No text overflow or truncation at Dynamic Type (XL/XXXL)".to_string(),
        "Light and Dark Mode contrast meets accessibility standards".to_string(),
        "Safe Area, Dynamic Island, and bottom bar insets are preserved".to_string(),
        "VoiceOver / Accessibility labels and tap targets (≥44pt) are valid".to_string(),
    ]
}

fn discover_ios_project(
    project_root: PathBuf,
    meta: SwiftProjectMeta,
    ios_overrides: Option<&IosOverrides>,
) -> Result<ResolvedConfig> {
    let folder_name = project_root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Sekans iOS Project")
        .to_string();
    let project_name = meta.project_name.unwrap_or(folder_name);
    let bundle_id = ios_overrides
        .and_then(|o| o.bundle_id.clone())
        .or(meta.bundle_id);
    let scheme = ios_overrides
        .and_then(|o| o.scheme.clone())
        .or(meta.scheme);
    let udid = ios_overrides.and_then(|o| o.udid.clone());

    let mut targets = HashMap::new();
    targets.insert(
        "ios".to_string(),
        TargetConfig {
            kind: TargetKind::Ios,
            url: String::new(),
            label: Some("iOS Simulator".to_string()),
            proxy_port: None,
            udid,
            bundle_id,
            scheme,
            xcode_project: meta.xcode_project,
        },
    );

    let mut screens = scan_swift_screens(&project_root, "ios");
    if screens.is_empty() {
        screens.push(ScreenConfig {
            id: "home".to_string(),
            group: "General".to_string(),
            title: "Home".to_string(),
            target: "ios".to_string(),
            path: "/".to_string(),
            description: None,
            thumbnail: None,
            files: Vec::new(),
            checklist: ios_default_checklist(),
            viewport: Some("mobile".to_string()),
            launch_args: Vec::new(),
        });
    }

    let raw = SekansConfig {
        project: ProjectConfig {
            name: project_name,
            root: ".".to_string(),
            state_file: None,
            capture_response_body: false,
        },
        agent: None,
        forgejo: None,
        targets,
        screens,
    };

    let state_path = resolve_state_path(&project_root, None)?;

    Ok(ResolvedConfig {
        raw,
        config_path: project_root.join("sekans.toml"),
        state_path,
        project_root,
        is_ephemeral: true,
        ephemeral_screen_ids: HashSet::new(),
    })
}

fn is_unresolved_xcode_macro(val: &str) -> bool {
    let trimmed = val.trim();
    trimmed.is_empty() || trimmed.contains("$(") || trimmed.contains("${")
}

fn detect_swift_project(root: &Path) -> Option<SwiftProjectMeta> {
    let entries = std::fs::read_dir(root).ok()?;
    let mut items: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    items.sort();

    let mut xcworkspace: Option<PathBuf> = None;
    let mut xcodeproj: Option<PathBuf> = None;
    let mut project_yml: Option<PathBuf> = None;
    let mut package_swift: Option<PathBuf> = None;

    for p in items {
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.ends_with(".xcworkspace") && p.is_dir() && xcworkspace.is_none() {
            xcworkspace = Some(p);
        } else if name.ends_with(".xcodeproj") && p.is_dir() && xcodeproj.is_none() {
            xcodeproj = Some(p);
        } else if name == "project.yml" && p.is_file() {
            project_yml = Some(p);
        } else if name == "Package.swift" && p.is_file() {
            package_swift = Some(p);
        }
    }

    if xcworkspace.is_none() && xcodeproj.is_none() && project_yml.is_none() && package_swift.is_none() {
        return None;
    }

    let xcode_project = xcworkspace
        .as_ref()
        .or(xcodeproj.as_ref())
        .or(project_yml.as_ref())
        .or(package_swift.as_ref())
        .and_then(|p| p.file_name().and_then(|n| n.to_str()).map(|s| s.to_string()));

    let mut project_name = xcworkspace
        .as_ref()
        .or(xcodeproj.as_ref())
        .and_then(|p| p.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string()));

    let mut bundle_id: Option<String> = None;
    let mut scheme: Option<String> = None;

    // 1. Scan Info.plist files (depth <= 3)
    let mut plist_files = Vec::new();
    collect_named_files(root, "Info.plist", 3, &mut plist_files);
    for plist in &plist_files {
        if let Ok(text) = std::fs::read_to_string(plist) {
            if bundle_id.is_none() {
                bundle_id = extract_plist_string(&text, "CFBundleIdentifier");
            }
            if scheme.is_none() {
                scheme = extract_plist_url_scheme(&text);
            }
        }
    }

    // 2. Parse project.yml (XcodeGen)
    if let Some(ref pyml) = project_yml
        && let Ok(text) = std::fs::read_to_string(pyml)
    {
        if project_name.is_none()
            && let Ok(re) = Regex::new(r#"(?m)^name:\s*["']?([^"'\r\n#]+?)["']?\s*$"#)
            && let Some(caps) = re.captures(&text)
        {
            let n = caps[1].trim().to_string();
            if !n.is_empty() {
                project_name = Some(n);
            }
        }
        if bundle_id.is_none()
            && let Ok(re) = Regex::new(r#"(?m)PRODUCT_BUNDLE_IDENTIFIER:\s*["']?([^"'\s#]+)["']?"#)
            && let Some(caps) = re.captures(&text)
        {
            let cand = caps[1].trim();
            if !is_unresolved_xcode_macro(cand) {
                bundle_id = Some(cand.to_string());
            }
        }
        if scheme.is_none() {
            scheme = extract_project_yml_scheme(&text);
        }
    }

    // 3. Parse *.xcodeproj/project.pbxproj
    if let Some(ref proj) = xcodeproj
        && let Ok(text) = std::fs::read_to_string(proj.join("project.pbxproj"))
        && bundle_id.is_none()
        && let Ok(re) = Regex::new(r#"PRODUCT_BUNDLE_IDENTIFIER\s*=\s*"?([^";\r\n]+)"?\s*;"#)
    {
        let mut fallback: Option<String> = None;
        for caps in re.captures_iter(&text) {
            let cand = caps[1].trim();
            if is_unresolved_xcode_macro(cand) {
                continue;
            }
            if !cand.ends_with("Tests") && !cand.ends_with("UITests") {
                bundle_id = Some(cand.to_string());
                break;
            }
            if fallback.is_none() {
                fallback = Some(cand.to_string());
            }
        }
        if bundle_id.is_none() {
            bundle_id = fallback;
        }
    }

    // 4. Parse Package.swift for name
    if project_name.is_none()
        && let Some(ref pkg) = package_swift
        && let Ok(text) = std::fs::read_to_string(pkg)
        && let Ok(re) = Regex::new(r#"name\s*:\s*"([^"]+)""#)
        && let Some(caps) = re.captures(&text)
    {
        let n = caps[1].trim().to_string();
        if !n.is_empty() {
            project_name = Some(n);
        }
    }

    Some(SwiftProjectMeta {
        project_name,
        xcode_project,
        bundle_id,
        scheme,
    })
}

fn collect_named_files(dir: &Path, filename: &str, max_depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut items: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    items.sort();
    for path in items {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if path.is_dir() {
            if max_depth == 0 || is_ignored_swift_dir(name) {
                continue;
            }
            collect_named_files(&path, filename, max_depth - 1, out);
        } else if path.is_file() && name == filename {
            out.push(path);
        }
    }
}

fn extract_plist_string(plist: &str, key: &str) -> Option<String> {
    let pattern = format!(
        r"<key>\s*{}\s*</key>\s*<string>([^<]+)</string>",
        regex::escape(key)
    );
    let re = Regex::new(&pattern).ok()?;
    let caps = re.captures(plist)?;
    let val = caps[1].trim();
    if is_unresolved_xcode_macro(val) {
        None
    } else {
        Some(val.to_string())
    }
}

fn extract_plist_url_scheme(plist: &str) -> Option<String> {
    let arr_re = Regex::new(r"(?s)<key>\s*CFBundleURLSchemes\s*</key>\s*<array>(.*?)</array>").ok()?;
    let str_re = Regex::new(r"<string>([^<]+)</string>").ok()?;
    for caps in arr_re.captures_iter(plist) {
        for sc in str_re.captures_iter(&caps[1]) {
            let val = sc[1].trim();
            if !is_unresolved_xcode_macro(val) {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn extract_project_yml_scheme(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    for (idx, line) in lines.iter().enumerate() {
        if line.contains("CFBundleURLSchemes:") {
            for next in lines.iter().skip(idx + 1).take(6) {
                let trimmed = next.trim();
                if let Some(rest) = trimmed.strip_prefix('-') {
                    let cand = rest.trim().trim_matches('"').trim_matches('\'');
                    if !is_unresolved_xcode_macro(cand) {
                        return Some(cand.to_string());
                    }
                } else if !trimmed.is_empty() && !trimmed.starts_with('#') {
                    break;
                }
            }
        }
    }
    None
}

fn is_ignored_swift_dir(name: &str) -> bool {
    matches!(
        name,
        "Tests"
            | "UITests"
            | ".build"
            | "DerivedData"
            | "SekansKit"
            | "Pods"
            | "Packages"
            | "Carthage"
            | "node_modules"
            | "target"
            | "dist"
            | "build"
            | ".git"
            | ".swiftpm"
    ) || name.starts_with('.')
        || name.ends_with("Tests")
        || name.ends_with("UITests")
        || name.ends_with(".xcodeproj")
        || name.ends_with(".xcworkspace")
}

fn scan_swift_screens(root: &Path, target: &str) -> Vec<ScreenConfig> {
    let mut found: Vec<(String, String, String, String)> = Vec::new(); // (route, title, group, rel_file)
    collect_swift_screen_files(root, root, 0, &mut found);

    let mut seen_paths = HashSet::new();
    let mut unique = Vec::new();
    for item in found {
        if seen_paths.insert(item.0.clone()) {
            unique.push(item);
        }
    }
    unique.sort_by(|a, b| {
        let a_root = a.0 == "/";
        let b_root = b.0 == "/";
        b_root.cmp(&a_root).then_with(|| a.0.cmp(&b.0))
    });
    unique.truncate(60);

    let mut used_ids = HashSet::new();
    unique
        .into_iter()
        .map(|(path, title, group, rel_file)| {
            let base_id = slugify(&title);
            let mut id = if base_id.is_empty() {
                "ekran".to_string()
            } else {
                base_id
            };
            let mut n = 2usize;
            while !used_ids.insert(id.clone()) {
                id = format!("{}-{n}", slugify(&title));
                n += 1;
            }
            ScreenConfig {
                id,
                group,
                title,
                target: target.to_string(),
                path,
                description: None,
                thumbnail: None,
                files: vec![rel_file],
                checklist: ios_default_checklist(),
                viewport: Some("mobile".to_string()),
                launch_args: Vec::new(),
            }
        })
        .collect()
}

fn collect_swift_screen_files(
    project_root: &Path,
    cur: &Path,
    depth: usize,
    out: &mut Vec<(String, String, String, String)>,
) {
    if depth > 8 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(cur) else {
        return;
    };
    let mut items: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    items.sort();

    for path in items {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if path.is_dir() {
            if is_ignored_swift_dir(name) {
                continue;
            }
            collect_swift_screen_files(project_root, &path, depth + 1, out);
        } else if path.is_file()
            && (name.ends_with("Screen.swift") || name.ends_with("View.swift"))
            && !name.ends_with("Tests.swift")
            && !name.ends_with("Preview.swift")
            && !name.ends_with("Previews.swift")
            && !name.starts_with("Sekans")
        {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let base = stem
                .strip_suffix("Screen")
                .or_else(|| stem.strip_suffix("View"))
                .unwrap_or(stem);
            if base.is_empty() {
                continue;
            }

            let is_root = matches!(base, "Content" | "Root" | "Main" | "Home");
            let route = if is_root {
                "/".to_string()
            } else {
                format!("/{}", camel_to_kebab(base))
            };
            let title = if base == "Content" || base == "Root" {
                "Home".to_string()
            } else {
                camel_to_title(base)
            };

            let rel_parent = cur.strip_prefix(project_root).unwrap_or(Path::new(""));
            let group = rel_parent
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|g| !matches!(*g, "Sources" | "Views" | "Screens" | "UI" | "App"))
                .map(humanize_segment)
                .unwrap_or_else(|| "Screens".to_string());

            let rel_file = path
                .strip_prefix(project_root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");

            out.push((route, title, group, rel_file));
        }
    }
}

fn camel_to_kebab(input: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = input.chars().collect();
    for (i, &ch) in chars.iter().enumerate() {
        if ch.is_uppercase() {
            let prev_lower = i > 0 && chars[i - 1].is_lowercase();
            let next_lower = i + 1 < chars.len() && chars[i + 1].is_lowercase();
            if i > 0 && (prev_lower || next_lower) && !out.ends_with('-') {
                out.push('-');
            }
            out.push(ch.to_ascii_lowercase());
        } else if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

fn camel_to_title(input: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = input.chars().collect();
    for (i, &ch) in chars.iter().enumerate() {
        if ch == '_' || ch == '-' {
            if !out.ends_with(' ') {
                out.push(' ');
            }
            continue;
        }
        if ch.is_uppercase() && i > 0 {
            let prev_lower = chars[i - 1].is_lowercase();
            let next_lower = i + 1 < chars.len() && chars[i + 1].is_lowercase();
            if (prev_lower || next_lower) && !out.ends_with(' ') {
                out.push(' ');
            }
        }
        out.push(ch);
    }
    out.trim().to_string()
}

fn inspect_package_json(root: &Path) -> (Option<String>, DetectedFramework, Option<u16>) {
    let pkg_path = root.join("package.json");
    let Ok(text) = std::fs::read_to_string(&pkg_path) else {
        return (None, DetectedFramework::Generic, None);
    };
    let Ok(val) = serde_json::from_str::<Value>(&text) else {
        return (None, DetectedFramework::Generic, None);
    };

    let name = val
        .get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let has_dep = |dep: &str| {
        val.pointer(&format!("/dependencies/{dep}")).is_some()
            || val.pointer(&format!("/devDependencies/{dep}")).is_some()
    };

    let mut fw = if has_dep("next") {
        DetectedFramework::NextJs
    } else if has_dep("@tanstack/react-router")
        || has_dep("@tanstack/react-start")
        || has_dep("@tanstack/start")
    {
        DetectedFramework::TanStack
    } else if has_dep("vite") || has_dep("react") {
        DetectedFramework::ViteReact
    } else {
        DetectedFramework::Generic
    };

    let mut script_port = extract_port_from_scripts(&val);

    // Check monorepo apps/* if root didn't specify a web framework
    if fw == DetectedFramework::Generic
        && let Ok(entries) = std::fs::read_dir(root.join("apps"))
    {
        let mut sub_dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        sub_dirs.sort();
        for sub in sub_dirs {
            let (_, sub_fw, sub_port) = inspect_package_json(&sub);
            if sub_fw != DetectedFramework::Generic {
                fw = sub_fw;
                if script_port.is_none() {
                    script_port = sub_port;
                }
                break;
            }
        }
    }

    (name, fw, script_port)
}

fn extract_port_from_scripts(pkg: &Value) -> Option<u16> {
    let dev = pkg
        .pointer("/scripts/dev")
        .or_else(|| pkg.pointer("/scripts/start"))
        .and_then(|v| v.as_str())?;
    let tokens: Vec<&str> = dev.split_whitespace().collect();
    for (i, tok) in tokens.iter().enumerate() {
        if (*tok == "-p" || *tok == "--port")
            && let Some(next) = tokens.get(i + 1)
            && let Ok(p) = next.parse::<u16>()
        {
            return Some(p);
        }
        if let Some(rest) = tok.strip_prefix("--port=").or_else(|| tok.strip_prefix("PORT="))
            && let Ok(p) = rest.parse::<u16>()
        {
            return Some(p);
        }
    }
    None
}

fn probe_local_dev_port(preferred: u16) -> Option<u16> {
    let mut ports = vec![preferred];
    for p in [3000, 5173, 4320, 3001, 4321, 5174, 4173, 8080, 8000] {
        if !ports.contains(&p) {
            ports.push(p);
        }
    }
    for port in ports {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
        if TcpStream::connect_timeout(&addr, Duration::from_millis(80)).is_ok() {
            return Some(port);
        }
    }
    None
}

fn scan_project_screens(root: &Path, target: &str) -> Vec<ScreenConfig> {
    let mut discovered: Vec<(String, String)> = Vec::new(); // (route_path, rel_file)

    let mut search_roots = vec![root.to_path_buf()];
    if let Ok(entries) = std::fs::read_dir(root.join("apps")) {
        let mut subs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        subs.sort();
        search_roots.extend(subs);
    }

    for base in search_roots {
        // 1. Next.js App Router (app/**/page.* or src/app/**/page.*)
        for app_dir in [base.join("app"), base.join("src/app")] {
            if app_dir.is_dir() {
                collect_next_app_routes(root, &app_dir, &app_dir, &mut discovered);
            }
        }
        // 2. TanStack Router (src/routes/** or app/routes/**)
        for routes_dir in [base.join("src/routes"), base.join("app/routes")] {
            if routes_dir.is_dir() {
                collect_tanstack_routes(root, &routes_dir, &routes_dir, &mut discovered);
            }
        }
        // 3. Next.js Pages Router / generic pages dir
        for pages_dir in [base.join("pages"), base.join("src/pages")] {
            if pages_dir.is_dir() {
                collect_pages_routes(root, &pages_dir, &pages_dir, &mut discovered);
            }
        }
    }

    // Deduplicate by path and sort root first, then lexicographically
    let mut seen_paths = HashSet::new();
    let mut unique: Vec<(String, String)> = Vec::new();
    for (route, file) in discovered {
        if seen_paths.insert(route.clone()) {
            unique.push((route, file));
        }
    }
    unique.sort_by(|a, b| {
        let a_root = a.0 == "/";
        let b_root = b.0 == "/";
        b_root.cmp(&a_root).then_with(|| a.0.cmp(&b.0))
    });
    unique.truncate(60);

    let mut used_ids = HashSet::new();
    unique
        .into_iter()
        .map(|(path, rel_file)| {
            let title = title_from_path(&path);
            let group = group_from_path(&path);
            let base_id = slugify(&title);
            let mut id = if base_id.is_empty() {
                "ekran".to_string()
            } else {
                base_id
            };
            let mut n = 2usize;
            while !used_ids.insert(id.clone()) {
                id = format!("{}-{n}", slugify(&title));
                n += 1;
            }
            ScreenConfig {
                id,
                group,
                title,
                target: target.to_string(),
                path,
                description: None,
                thumbnail: None,
                files: vec![rel_file],
                checklist: Vec::new(),
                viewport: None,
                launch_args: Vec::new(),
            }
        })
        .collect()
}

fn is_react_code_ext(ext: &str) -> bool {
    matches!(ext, "tsx" | "ts" | "jsx" | "js")
}

fn is_ignored_dir_name(name: &str) -> bool {
    matches!(
        name,
        "node_modules" | ".git" | ".next" | "dist" | "build" | "target" | "api" | "__tests__"
    ) || name.starts_with('.')
        || name.starts_with('_')
        || name.starts_with('-')
}

fn collect_next_app_routes(
    project_root: &Path,
    app_root: &Path,
    cur: &Path,
    out: &mut Vec<(String, String)>,
) {
    let Ok(entries) = std::fs::read_dir(cur) else {
        return;
    };
    let mut items: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    items.sort();

    for path in items {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if path.is_dir() {
            if is_ignored_dir_name(name) || name.starts_with('@') {
                continue;
            }
            collect_next_app_routes(project_root, app_root, &path, out);
        } else if path.is_file() {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if stem == "page" && is_react_code_ext(ext) {
                let rel_to_app = cur.strip_prefix(app_root).unwrap_or(Path::new(""));
                let mut segs = Vec::new();
                for comp in rel_to_app.components() {
                    if let Component::Normal(os) = comp
                        && let Some(s) = os.to_str()
                    {
                        // Skip route groups like (marketing)
                        if s.starts_with('(') && s.ends_with(')') {
                            continue;
                        }
                        if s.starts_with('[') && s.ends_with(']') {
                            segs.push("1".to_string());
                        } else {
                            segs.push(s.to_string());
                        }
                    }
                }
                let route = if segs.is_empty() {
                    "/".to_string()
                } else {
                    format!("/{}", segs.join("/"))
                };
                let rel_file = path
                    .strip_prefix(project_root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((route, rel_file));
            }
        }
    }
}

fn collect_tanstack_routes(
    project_root: &Path,
    routes_root: &Path,
    cur: &Path,
    out: &mut Vec<(String, String)>,
) {
    let Ok(entries) = std::fs::read_dir(cur) else {
        return;
    };
    let mut items: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    items.sort();

    for path in items {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if path.is_dir() {
            if is_ignored_dir_name(name) {
                continue;
            }
            collect_tanstack_routes(project_root, routes_root, &path, out);
        } else if path.is_file() {
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if !is_react_code_ext(ext)
                || name.ends_with(".d.ts")
                || name.contains(".test.")
                || name.contains(".spec.")
                || name.starts_with("__")
                || name.starts_with('-')
            {
                continue;
            }
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if stem == "route" || stem == "__root" || stem.ends_with(".lazy") {
                continue;
            }
            let rel_dir = cur.strip_prefix(routes_root).unwrap_or(Path::new(""));
            let mut segs: Vec<String> = Vec::new();
            for comp in rel_dir.components() {
                if let Component::Normal(os) = comp
                    && let Some(s) = os.to_str()
                {
                    if s.starts_with('_') {
                        continue;
                    }
                    segs.push(normalize_tanstack_seg(s));
                }
            }
            for part in stem.split('.') {
                if part == "index" || part.is_empty() || part.starts_with('_') {
                    continue;
                }
                segs.push(normalize_tanstack_seg(part));
            }
            let route = if segs.is_empty() {
                "/".to_string()
            } else {
                format!("/{}", segs.join("/"))
            };
            let rel_file = path
                .strip_prefix(project_root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push((route, rel_file));
        }
    }
}

fn normalize_tanstack_seg(seg: &str) -> String {
    if seg.starts_with('$') {
        "1".to_string()
    } else {
        seg.to_string()
    }
}

fn collect_pages_routes(
    project_root: &Path,
    pages_root: &Path,
    cur: &Path,
    out: &mut Vec<(String, String)>,
) {
    let Ok(entries) = std::fs::read_dir(cur) else {
        return;
    };
    let mut items: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    items.sort();

    for path in items {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if path.is_dir() {
            if is_ignored_dir_name(name) {
                continue;
            }
            collect_pages_routes(project_root, pages_root, &path, out);
        } else if path.is_file() {
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if !is_react_code_ext(ext)
                || name.ends_with(".d.ts")
                || name.contains(".test.")
                || name.contains(".spec.")
                || name.starts_with('_')
            {
                continue;
            }
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if matches!(stem, "404" | "500") {
                continue;
            }
            let rel_dir = cur.strip_prefix(pages_root).unwrap_or(Path::new(""));
            let mut segs: Vec<String> = Vec::new();
            for comp in rel_dir.components() {
                if let Component::Normal(os) = comp
                    && let Some(s) = os.to_str()
                {
                    segs.push(if s.starts_with('[') && s.ends_with(']') {
                        "1".to_string()
                    } else {
                        s.to_string()
                    });
                }
            }
            if !stem.eq_ignore_ascii_case("index") {
                segs.push(if stem.starts_with('[') && stem.ends_with(']') {
                    "1".to_string()
                } else {
                    stem.to_string()
                });
            }
            let route = if segs.is_empty() {
                "/".to_string()
            } else {
                format!("/{}", segs.join("/"))
            };
            let rel_file = path
                .strip_prefix(project_root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push((route, rel_file));
        }
    }
}

pub fn title_from_path(path: &str) -> String {
    let sanitized = crate::agent::sanitize_url(path);
    let without_scheme = sanitized
        .split_once("://")
        .map(|(_, rest)| rest)
        .or_else(|| sanitized.strip_prefix("//"))
        .unwrap_or(&sanitized);
    let clean = without_scheme.trim_matches('/');
    if clean.is_empty() {
        return "Home".to_string();
    }
    clean
        .split('/')
        .filter(|s| !s.is_empty())
        .map(humanize_segment)
        .collect::<Vec<_>>()
        .join(" / ")
}

pub fn group_from_path(path: &str) -> String {
    let sanitized = crate::agent::sanitize_url(path);
    let without_scheme = sanitized
        .split_once("://")
        .map(|(_, rest)| rest)
        .or_else(|| sanitized.strip_prefix("//"))
        .unwrap_or(&sanitized);
    let clean = without_scheme.trim_matches('/');
    match clean.split('/').next() {
        Some(first) if !first.is_empty() => humanize_segment(first),
        _ => "General".to_string(),
    }
}

fn humanize_segment(seg: &str) -> String {
    seg.split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chs = w.chars();
            match chs.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chs.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in input.chars() {
        let mapped = match ch {
            'ç' | 'Ç' => Some('c'),
            'ğ' | 'Ğ' => Some('g'),
            'ı' | 'İ' => Some('i'),
            'ö' | 'Ö' => Some('o'),
            'ş' | 'Ş' => Some('s'),
            'ü' | 'Ü' => Some('u'),
            c if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
            _ => None,
        };
        if let Some(c) = mapped {
            out.push(c);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

pub fn write_atomic_file(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("sekans");
    let tmp = parent.join(format!(".{file_name}.{}.tmp", uuid::Uuid::new_v4()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .with_context(|| format!("Failed to create temporary file: {}", tmp.display()))?;
    if let Err(err) = file.write_all(data).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(&tmp);
        return Err(err.into());
    }
    drop(file);
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err.into());
    }
    Ok(())
}

pub fn safe_join(root: &Path, rel: &str) -> Result<PathBuf> {
    let p = Path::new(rel);
    if p.is_absolute() {
        bail!("Absolute paths are not allowed: {rel}");
    }
    let mut clean = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::CurDir => {}
            Component::Normal(seg) => clean.push(seg),
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                bail!("Path traversal outside project root blocked: {rel}");
            }
        }
    }
    let canon_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let joined = root.join(&clean);
    if joined.exists() {
        let canon_target = joined.canonicalize()?;
        if !canon_target.starts_with(&canon_root) {
            bail!("Symlink escapes project root: {rel}");
        }
        return Ok(canon_target);
    }
    // Reject pre-existing dangling leaf symlinks (e.g. pointing to a non-existent file outside root)
    if let Ok(meta) = std::fs::symlink_metadata(&joined)
        && meta.file_type().is_symlink()
    {
        bail!("Dangling symlinks are not allowed: {rel}");
    }
    // Check nearest existing ancestor to prevent symlink escapes for not-yet-created files
    for anc in joined.ancestors().skip(1) {
        if anc.exists() {
            let canon_anc = anc.canonicalize()?;
            if !canon_anc.starts_with(&canon_root) {
                bail!("Ancestor symlink escapes project root: {rel}");
            }
            break;
        }
    }
    Ok(joined)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn rejects_parent_traversal() {
        let root = Path::new("/tmp");
        assert!(safe_join(root, "../etc/passwd").is_err());
        assert!(safe_join(root, "/etc/passwd").is_err());
        assert!(safe_join(root, "docs/rehber/ekranlar/cari.png").is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_ancestor_and_dangling_leaf_escapes() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("sekans-sym-test-{}", Uuid::new_v4()));
        let proj = base.join("proj");
        let outside = base.join("outside");
        std::fs::create_dir_all(proj.join(".sekans")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        symlink(&outside, proj.join(".sekans/thumbs")).unwrap();
        // Pre-existing dangling leaf symlink pointing to a non-existent file outside proj
        symlink(outside.join("not-yet-created.png"), proj.join(".sekans/dangling.png")).unwrap();

        assert!(safe_join(&proj, ".sekans/thumbs/escape.png").is_err());
        assert!(safe_join(&proj, ".sekans/dangling.png").is_err());
        assert!(safe_join(&proj, ".sekans/safe/ok.png").is_ok());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn discovers_nextjs_app_routes() {
        let dir = std::env::temp_dir().join(format!("sekans-next-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("src/app/(marketing)/pricing")).unwrap();
        std::fs::create_dir_all(dir.join("src/app/dashboard/settings")).unwrap();
        std::fs::write(
            dir.join("package.json"),
            r#"{"name":"acme-web","dependencies":{"next":"15.0.0","react":"19.0.0"},"scripts":{"dev":"next dev -p 3005"}}"#,
        )
        .unwrap();
        std::fs::write(dir.join("src/app/page.tsx"), "export default function Home() {}").unwrap();
        std::fs::write(
            dir.join("src/app/(marketing)/pricing/page.tsx"),
            "export default function Pricing() {}",
        )
        .unwrap();
        std::fs::write(
            dir.join("src/app/dashboard/settings/page.tsx"),
            "export default function Settings() {}",
        )
        .unwrap();

        let cfg = discover_project(&dir, None, false, None).unwrap();
        assert_eq!(cfg.raw.project.name, "acme-web");
        assert_eq!(cfg.raw.targets["app"].kind, TargetKind::Web);
        assert_eq!(cfg.raw.targets["app"].url, "http://127.0.0.1:3005");
        let paths: Vec<&str> = cfg.raw.screens.iter().map(|s| s.path.as_str()).collect();
        assert_eq!(paths, vec!["/", "/dashboard/settings", "/pricing"]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn discovers_tanstack_routes_and_persists_added_screen() {
        let dir = std::env::temp_dir().join(format!("sekans-tsr-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("src/routes/orders")).unwrap();
        std::fs::write(
            dir.join("package.json"),
            r#"{"name":"tsr-demo","dependencies":{"@tanstack/react-router":"1.0.0","react":"19.0.0"}}"#,
        )
        .unwrap();
        std::fs::write(dir.join("src/routes/__root.tsx"), "").unwrap();
        std::fs::write(dir.join("src/routes/index.tsx"), "").unwrap();
        std::fs::write(dir.join("src/routes/orders/index.tsx"), "").unwrap();
        std::fs::write(dir.join("src/routes/orders/$orderId.tsx"), "").unwrap();

        let mut cfg = discover_project(&dir, Some("http://localhost:5179"), false, None).unwrap();
        assert_eq!(cfg.raw.targets["app"].url, "http://localhost:5179");
        let paths: Vec<&str> = cfg.raw.screens.iter().map(|s| s.path.as_str()).collect();
        assert_eq!(paths, vec!["/", "/orders", "/orders/1"]);

        let added = cfg
            .add_screen(
                ScreenConfig {
                    id: String::new(),
                    group: "Raporlar".into(),
                    title: "Satış Özeti".into(),
                    target: "app".into(),
                    path: "/reports/sales".into(),
                    description: None,
                    thumbnail: None,
                    files: vec![],
                    checklist: vec![],
                    viewport: None,
                    launch_args: vec![],
                },
                true,
            )
            .unwrap();
        assert_eq!(added.id, "satis-ozeti");
        assert!(cfg.config_path.exists());

        let reloaded = ResolvedConfig::load(&cfg.config_path).unwrap();
        assert_eq!(reloaded.raw.screens.len(), 4);
        assert_eq!(reloaded.raw.screens[3].path, "/reports/sales");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn discovers_xcode_swift_project_and_roundtrips_ios_toml() {
        let dir = std::env::temp_dir().join(format!("sekans-ios-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("DemoApp.xcodeproj")).unwrap();
        std::fs::create_dir_all(dir.join("DemoApp/Features/Auth")).unwrap();
        std::fs::create_dir_all(dir.join("DemoApp/Features/Orders")).unwrap();
        std::fs::create_dir_all(dir.join("DemoAppTests")).unwrap();
        std::fs::create_dir_all(dir.join("Packages/SekansKit/Sources")).unwrap();

        // Info.plist with unresolved bundle id macro (should fallback to pbxproj) + real URL scheme
        std::fs::write(
            dir.join("DemoApp/Info.plist"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key>
  <string>$(PRODUCT_BUNDLE_IDENTIFIER)</string>
  <key>CFBundleURLTypes</key>
  <array><dict>
    <key>CFBundleURLSchemes</key>
    <array><string>demoapp</string></array>
  </dict></array>
</dict></plist>"#,
        )
        .unwrap();

        // project.pbxproj with test bundle id first and app bundle id second
        std::fs::write(
            dir.join("DemoApp.xcodeproj/project.pbxproj"),
            r#"
            PRODUCT_BUNDLE_IDENTIFIER = com.acme.DemoAppTests;
            PRODUCT_BUNDLE_IDENTIFIER = "com.acme.demoapp";
            "#,
        )
        .unwrap();

        std::fs::write(dir.join("DemoApp/ContentView.swift"), "struct ContentView {}").unwrap();
        std::fs::write(dir.join("DemoApp/Features/Auth/LoginScreen.swift"), "struct LoginScreen {}").unwrap();
        std::fs::write(dir.join("DemoApp/Features/Orders/OrderDetailView.swift"), "struct OrderDetailView {}").unwrap();
        // Ignored files
        std::fs::write(dir.join("DemoAppTests/LoginView.swift"), "").unwrap();
        std::fs::write(dir.join("Packages/SekansKit/Sources/HelperView.swift"), "").unwrap();

        let mut cfg = discover_project(&dir, None, false, None).unwrap();
        assert_eq!(cfg.raw.project.name, "DemoApp");
        let ios = &cfg.raw.targets["ios"];
        assert_eq!(ios.kind, TargetKind::Ios);
        assert_eq!(ios.bundle_id.as_deref(), Some("com.acme.demoapp"));
        assert_eq!(ios.scheme.as_deref(), Some("demoapp"));
        assert_eq!(ios.xcode_project.as_deref(), Some("DemoApp.xcodeproj"));

        let paths: Vec<&str> = cfg.raw.screens.iter().map(|s| s.path.as_str()).collect();
        assert_eq!(paths, vec!["/", "/login", "/order-detail"]);
        assert!(cfg.raw.screens[0].checklist.len() >= 3);

        // add_screen preserves iOS deep links and launch flags without forcing leading '/'
        let deep = cfg
            .add_screen(
                ScreenConfig {
                    id: String::new(),
                    group: String::new(),
                    title: String::new(),
                    target: "ios".into(),
                    path: "demoapp://checkout/cart".into(),
                    description: None,
                    thumbnail: None,
                    files: vec![],
                    checklist: vec![],
                    viewport: Some("mobile".into()),
                    launch_args: vec!["-debug".into()],
                },
                true,
            )
            .unwrap();
        assert_eq!(deep.path, "demoapp://checkout/cart");
        assert_eq!(deep.title, "Checkout / Cart");

        let reloaded = ResolvedConfig::load(&cfg.config_path).unwrap();
        assert_eq!(reloaded.raw.targets["ios"].kind, TargetKind::Ios);
        assert_eq!(reloaded.raw.targets["ios"].bundle_id.as_deref(), Some("com.acme.demoapp"));
        assert_eq!(reloaded.raw.screens.last().unwrap().path, "demoapp://checkout/cart");
        assert_eq!(reloaded.raw.screens.last().unwrap().launch_args, vec!["-debug"]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_web_toml_remains_100_percent_backwards_compatible() {
        let legacy_toml = r#"
[project]
name = "legacy-web"
root = "."

[targets.web]
url = "http://localhost:5173"
label = "Vite"

[[screens]]
id = "home"
group = "Genel"
title = "Ana Sayfa"
target = "web"
path = "/"
"#;
        let parsed: SekansConfig = toml::from_str(legacy_toml).unwrap();
        assert_eq!(parsed.targets["web"].kind, TargetKind::Web);
        assert_eq!(parsed.targets["web"].url, "http://localhost:5173");
        assert!(parsed.targets["web"].udid.is_none());
        assert!(parsed.screens[0].launch_args.is_empty());

        // Both [agent] and legacy [t3] blocks deserialize into `agent`
        let agent_toml = r#"
[project]
name = "demo"
[agent]
label = "Codex"
command = ["codex", "exec"]
"#;
        let parsed_agent: SekansConfig = toml::from_str(agent_toml).unwrap();
        assert_eq!(parsed_agent.agent.as_ref().unwrap().label.as_deref(), Some("Codex"));
        assert_eq!(parsed_agent.agent.as_ref().unwrap().command, vec!["codex", "exec"]);

        let legacy_t3_toml = r#"
[project]
name = "demo"
[t3]
runtime_mode = "auto"
"#;
        let parsed_legacy: SekansConfig = toml::from_str(legacy_t3_toml).unwrap();
        assert!(parsed_legacy.agent.is_some());
        assert!(parsed_legacy.agent.unwrap().command.is_empty());
    }

    #[test]
    fn rejects_state_file_escaping_project_root_and_honors_persist_false() {
        let dir = std::env::temp_dir().join(format!("sekans-state-escape-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let bad_toml = r#"
[project]
name = "escape"
root = "."
state_file = "../outside.json"
"#;
        let cfg_path = dir.join("sekans.toml");
        std::fs::write(&cfg_path, bad_toml).unwrap();
        assert!(ResolvedConfig::load(&cfg_path).is_err());

        let good_toml = r#"
[project]
name = "good"
root = "."
state_file = ".sekans/custom-state.json"
[targets.app]
url = "http://127.0.0.1:3000"
"#;
        std::fs::write(&cfg_path, good_toml).unwrap();
        let mut loaded = ResolvedConfig::load(&cfg_path).unwrap();
        loaded
            .add_screen(
                ScreenConfig {
                    id: String::new(),
                    group: "Temp".into(),
                    title: "Ephemeral".into(),
                    target: "app".into(),
                    path: "/ephemeral".into(),
                    description: None,
                    thumbnail: None,
                    files: vec![],
                    checklist: vec![],
                    viewport: None,
                    launch_args: vec![],
                },
                false,
            )
            .unwrap();
        let disk = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(!disk.contains("ephemeral"));

        // Subsequent save_toml() must still exclude temporary (persist: false) screens
        loaded.save_toml().unwrap();
        let disk_after = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(!disk_after.contains("ephemeral"));

        // project.root escaping config directory must be rejected
        let escape_root_toml = r#"
[project]
name = "escape-root"
root = "../.."
"#;
        std::fs::write(&cfg_path, escape_root_toml).unwrap();
        assert!(ResolvedConfig::load(&cfg_path).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn zero_config_discovery_blocks_symlinked_sekans_state_dir() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("sekans-zero-sym-{}", Uuid::new_v4()));
        let proj = base.join("proj");
        let outside = base.join("outside");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        symlink(&outside, proj.join(".sekans")).unwrap();
        assert!(discover_project(&proj, Some("http://127.0.0.1:3000"), false, None).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
