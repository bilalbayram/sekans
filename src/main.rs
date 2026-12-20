mod agent;
mod config;
mod forgejo;
mod ios;
mod mcp;
mod proxy;
mod redact;
mod server;
mod state;
mod ui;

use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use config::{IosOverrides, ResolvedConfig, TargetKind, discover_project};
use server::{AppState, StudioPushEvent, build_router};
use state::SekansState;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::{RwLock, broadcast};
use tracing::info;

#[derive(Parser, Debug)]
#[command(
    name = "sekans",
    version,
    about = "Screen sequence reviewer, live React-Grab & native iOS Simulator studio, and bidirectional MCP workbench"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Path to sekans.toml config (searches project directory or auto-discovers if omitted)
    #[arg(short, long, env = "SEKANS_CONFIG")]
    config: Option<PathBuf>,

    /// Target app URL or port (zero-config mode, e.g. http://localhost:5173 or 3000)
    #[arg(short, long, env = "SEKANS_URL")]
    url: Option<String>,

    /// Force or auto-discover a native iOS Simulator / device target
    #[arg(long, default_value_t = false, env = "SEKANS_IOS")]
    ios: bool,

    /// iOS Simulator or physical device UDID
    #[arg(long, env = "SEKANS_IOS_UDID")]
    udid: Option<String>,

    /// iOS app Bundle ID (e.g. com.acme.app)
    #[arg(long, env = "SEKANS_IOS_BUNDLE_ID")]
    bundle_id: Option<String>,

    /// iOS deep link URL scheme (e.g. myapp)
    #[arg(long, env = "SEKANS_IOS_SCHEME")]
    scheme: Option<String>,

    /// Studio UI port (default: 7777; pass 0 for an ephemeral free port)
    #[arg(short, long, default_value_t = 7777, env = "SEKANS_PORT")]
    port: u16,

    /// Trust project-configured outbound agent command and Forgejo export for this session
    #[arg(long, default_value_t = false)]
    trust: bool,

    /// Automatically open Studio in the default browser on startup
    #[arg(long, default_value_t = false)]
    open: bool,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Scan the current project and generate sekans.toml with discovered screens
    Init {
        /// Target app URL or port (auto-detected if omitted)
        #[arg(short, long)]
        url: Option<String>,

        /// Discover as a native iOS / Swift project
        #[arg(long, default_value_t = false)]
        ios: bool,

        /// iOS Simulator or physical device UDID
        #[arg(long)]
        udid: Option<String>,

        /// iOS app Bundle ID
        #[arg(long)]
        bundle_id: Option<String>,

        /// iOS deep link URL scheme
        #[arg(long)]
        scheme: Option<String>,

        /// Output file path (default: ./sekans.toml)
        #[arg(short, long, default_value = "sekans.toml")]
        output: PathBuf,

        /// Overwrite an existing sekans.toml file
        #[arg(short, long, default_value_t = false)]
        force: bool,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "sekans=info,tower_http=warn".into()),
        )
        .init();

    let cli = Cli::parse();
    let cwd = std::env::current_dir()?;

    if let Some(Commands::Init {
        url,
        ios: init_ios,
        udid,
        bundle_id,
        scheme,
        output,
        force,
    }) = cli.command
    {
        let target_path = if output.is_absolute() {
            output
        } else {
            cwd.join(output)
        };
        if target_path.exists() && !force {
            bail!(
                "{} already exists. Pass `--force` to overwrite.",
                target_path.display()
            );
        }
        let overrides = IosOverrides {
            enabled: init_ios,
            udid,
            bundle_id,
            scheme,
        };
        let mut cfg = discover_project(&cwd, url.as_deref(), true, Some(&overrides))?;
        cfg.config_path = target_path.clone();
        cfg.is_ephemeral = false;
        cfg.save_toml()?;

        println!("\n  SEKANS INIT · {}", cfg.raw.project.name);
        println!("  File    : {}", target_path.display());
        for (name, t) in &cfg.raw.targets {
            if t.kind == TargetKind::Ios {
                println!(
                    "  Target  : {name} [iOS] · Bundle: {} · Scheme: {}",
                    t.bundle_id.as_deref().unwrap_or("-"),
                    t.scheme.as_deref().unwrap_or("-")
                );
            } else {
                println!("  Target  : {name} → {}", agent::sanitize_url(&t.url));
            }
        }
        println!("  Screens : {} discovered", cfg.raw.screens.len());
        println!("  Launch  : sekans --open\n");
        return Ok(());
    }

    let ios_overrides = IosOverrides {
        enabled: cli.ios,
        udid: cli.udid.clone(),
        bundle_id: cli.bundle_id.clone(),
        scheme: cli.scheme.clone(),
    };
    let cfg = ResolvedConfig::load_or_discover(
        cli.config.as_deref(),
        cli.url.as_deref(),
        Some(&ios_overrides),
        &cwd,
    )?;
    let saved_state = SekansState::load(&cfg.state_path)?;

    let bind_addr = format!("127.0.0.1:{}", cli.port);
    let listener = TcpListener::bind(&bind_addr).await?;
    let studio_port = listener.local_addr()?.port();

    let mut proxy_ports = HashMap::new();
    let mut target_names: Vec<String> = cfg.raw.targets.keys().cloned().collect();
    target_names.sort();

    let mut next_port = if cli.port == 0 {
        0
    } else {
        studio_port.saturating_add(1)
    };
    let capture_response_body = cfg.raw.project.capture_response_body;
    for name in &target_names {
        let target = &cfg.raw.targets[name];
        if target.kind != TargetKind::Web || target.url.trim().is_empty() {
            continue;
        }
        let assigned = target.proxy_port.unwrap_or_else(|| {
            if next_port == 0 {
                0
            } else {
                let p = next_port;
                next_port = next_port.saturating_add(1);
                p
            }
        });
        let bound = proxy::spawn_target_proxy(
            name.clone(),
            target.url.clone(),
            assigned,
            studio_port,
            capture_response_body,
        )
        .await?;
        proxy_ports.insert(name.clone(), bound);
    }

    let (events_tx, _) = broadcast::channel::<StudioPushEvent>(64);
    let runtime_errors = Arc::new(RwLock::new(Vec::new()));
    let ios_bridge = ios::IosBridgeHub::new();

    let project_name = cfg.raw.project.name.clone();
    let screen_count = cfg.raw.screens.len();
    let is_ephemeral = cfg.is_ephemeral;
    let config_display = cfg.config_path.display().to_string();

    struct IosTargetSummary {
        name: String,
        udid: Option<String>,
        bundle_id: Option<String>,
        scheme: Option<String>,
    }

    let mut web_summary: Vec<(String, String, u16)> = Vec::new();
    let mut ios_summary: Vec<IosTargetSummary> = Vec::new();

    for name in &target_names {
        let target = &cfg.raw.targets[name];
        match target.kind {
            TargetKind::Web => {
                web_summary.push((
                    name.clone(),
                    target.url.clone(),
                    proxy_ports.get(name).copied().unwrap_or(0),
                ));
            }
            TargetKind::Ios => {
                let resolved_udid = ios::resolve_udid(target.udid.as_deref(), None).await;
                if let (Some(u), Some(bid)) = (resolved_udid.clone(), target.bundle_id.clone()) {
                    ios_bridge
                        .restart_log_watcher(
                            name,
                            u,
                            bid,
                            Arc::clone(&runtime_errors),
                            events_tx.clone(),
                        )
                        .await;
                }
                ios_summary.push(IosTargetSummary {
                    name: name.clone(),
                    udid: resolved_udid,
                    bundle_id: target.bundle_id.clone(),
                    scheme: target.scheme.clone(),
                });
            }
        }
    }

    let agent_dispatch =
        agent::ResolvedDispatch::resolve(cfg.raw.agent.as_ref(), &cfg.project_root, cli.trust);
    let agent_bridge = agent_dispatch.status();

    let app_state = AppState {
        config: Arc::new(RwLock::new(cfg)),
        studio_port,
        proxy_ports,
        cli_trusted: cli.trust,
        state: Arc::new(RwLock::new(saved_state)),
        runtime_errors,
        network_log: Arc::new(RwLock::new(Vec::new())),
        breadcrumbs: Arc::new(RwLock::new(Vec::new())),
        mcp_client: Arc::new(RwLock::new(None)),
        events_tx,
        http: reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .build()?,
        ios_bridge,
    };

    let router = build_router(app_state);
    let studio_url = format!("http://127.0.0.1:{studio_port}");
    info!(
        project = %project_name,
        screens = screen_count,
        ephemeral = is_ephemeral,
        url = %studio_url,
        mcp = %format!("{studio_url}/mcp"),
        agent_dispatch = agent_bridge.available,
        agent_mode = %agent_bridge.mode,
        axe = ios::is_axe_available(),
        "Sekans Studio ready"
    );
    println!(
        "\n  SEKANS v{} · {} ({} screens)",
        env!("CARGO_PKG_VERSION"),
        project_name,
        screen_count
    );
    println!(
        "  Source  : {}",
        if is_ephemeral {
            format!("Zero-config auto-discovery (saveable to {config_display})")
        } else {
            config_display
        }
    );
    for (name, upstream, pport) in web_summary {
        let safe_upstream = agent::sanitize_url(&upstream);
        println!("  Proxy   : {name} → http://127.0.0.1:{pport} ⇒ {safe_upstream} (HTTP + WS/HMR + SSE)");
    }
    let axe_label = if ios::is_axe_available() {
        "ready"
    } else {
        "missing (brew install cameroncooke/axe/axe)"
    };
    for item in ios_summary {
        println!(
            "  iOS     : {} · UDID: {} · Bundle: {} · Scheme: {} · AXe: {axe_label}",
            item.name,
            item.udid.as_deref().unwrap_or("auto (waiting for booted simulator)"),
            item.bundle_id.as_deref().unwrap_or("-"),
            item.scheme.as_deref().unwrap_or("-")
        );
    }
    println!("  Studio  : {studio_url}");
    println!("  MCP     : {studio_url}/mcp");
    println!(
        "  Agent   : {}",
        if agent_bridge.available {
            format!("{} dispatch + Streamable HTTP MCP ready", agent_bridge.label)
        } else {
            "Streamable HTTP MCP ready (open Studio → Agent tab to connect any agent)".to_string()
        }
    );
    println!();

    if cli.open {
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&studio_url).spawn();
        #[cfg(target_os = "linux")]
        let _ = std::process::Command::new("xdg-open").arg(&studio_url).spawn();
    }

    axum::serve(listener, router).await?;
    Ok(())
}
