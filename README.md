<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/media/sekans-logo-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="./docs/media/sekans-logo-light.svg" />
  <img alt="Sekans" src="./docs/media/sekans-logo-light.svg" height="44" />
</picture>

<br />

**Live screen-sequence review studio, React-Grab & native iOS Simulator inspector, and bidirectional MCP workbench — shipped as a single Blood native binary.**

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-111113.svg)](./LICENSE)
[![Blood 0.0.19](https://img.shields.io/badge/Blood-0.0.19-DC2626.svg)](https://github.com/anomalyco/blood)
[![Swift 6](https://img.shields.io/badge/SekansKit-Swift%206-F05138.svg)](./Package.swift)
[![MCP](https://img.shields.io/badge/MCP-Streamable%20HTTP-2563EB.svg)](#3-connect-your-agent-30-second-onboarding)

<br />

<img src="./docs/media/sekans-workflow.png" alt="Sekans 6-step workflow: Gallery, Sequence, Pin feedback, Source context, Agent handoff, and Live review" width="100%" />

</div>

**Sekans** turns multi-screen web (React 18/19, Next.js, TanStack Router, Vite) and **native Swift / iOS Simulator** apps into a structured, live review workspace. Step through screens (`1/N → N/N`) or scan every screen in **Gallery** view, right-click any UI element to pin feedback with component, source, network, and breadcrumb context, and let any MCP coding agent resolve pins and reload the live preview over **Streamable HTTP MCP** (`http://127.0.0.1:7777/mcp`).

---

## Quick Start

### 1. Install

Requires **[Blood](https://github.com/anomalyco/blood) `v0.0.19`**. For native iOS Simulator streaming on macOS, build Sekans's managed AXe sidecar (`./scripts/build-axe.sh`, pinned to [`bilalbayram/AXe`](https://github.com/bilalbayram/AXe) direct-CGImage build) or install [AXe](https://github.com/cameroncooke/axe).

```bash
git clone https://github.com/bilalbayram/sekans.git
cd sekans
(cd blood && blood pkg fetch && blood build --release -o sekans)
npm link

# Optional (macOS iOS Simulator): build managed leak-free AXe sidecar
./scripts/build-axe.sh
```

> **Node wrapper:** A thin CLI wrapper ([`bin/sekans.mjs`](./bin/sekans.mjs)) is included (`npm link`); it launches `blood/sekans`, falls back to `PATH`, or compiles from source via `blood build --release -o sekans`.

### 2. Launch

```bash
# Zero-config in any React / Next.js / Vite / TanStack or Xcode / SwiftPM project
cd ~/Developer/my-app
sekans --open

# Or point directly at a running dev server URL / port
sekans --url http://localhost:5173 --open
```

### 3. Connect Your Agent (30-Second Onboarding)

Sekans serves a standard **Streamable HTTP MCP** endpoint on loopback:

```text
http://127.0.0.1:7777/mcp
```

Open Studio's **Agent** tab (or click **Connect Agent** in the footer) to copy the endpoint or client recipe, then restart or reload MCP in your agent:

<details open>
<summary><strong>Client setup recipes</strong></summary>

- **Codex CLI**
  ```bash
  codex mcp add sekans --url http://127.0.0.1:7777/mcp
  ```
- **Cursor** (`.cursor/mcp.json`)
  ```json
  {
    "mcpServers": {
      "sekans": {
        "url": "http://127.0.0.1:7777/mcp"
      }
    }
  }
  ```
- **Windsurf** (`~/.codeium/windsurf/mcp_config.json`)
  ```json
  {
    "mcpServers": {
      "sekans": {
        "serverUrl": "http://127.0.0.1:7777/mcp"
      }
    }
  }
  ```
- **Example JSON for other Streamable HTTP MCP clients**
  ```json
  {
    "mcpServers": {
      "sekans": {
        "type": "http",
        "url": "http://127.0.0.1:7777/mcp"
      }
    }
  }
  ```

</details>

Once your agent makes its first MCP call, Studio's footer updates automatically to `MCP · <Your Agent>`. Drop a pin on any element, click **Copy Open Pins Prompt** (or **Starter**), and paste it into your agent.

> **Optional CLI dispatch:** You can configure an `[agent]` command in `sekans.toml` (`label = "Codex"`, `command = ["codex", "exec"]`) to pipe formatted prompts over stdin. Repository-defined commands and Forgejo targets require explicit local trust approval in Studio (or `--trust` on the CLI) before running.

---

## Inside Sekans Studio

![Sekans Gallery overview inspecting Northwall screens](./docs/media/sekans-gallery.png)

*Sekans Gallery view inspecting **Northwall** screens — filter by `Pending`, `Flagged`, or `Approved`, track open pin counts, and jump directly into Sequence mode.*

## Key Capabilities

- **Zero-Config Discovery & `sekans init`** — Loads `./sekans.toml` when present, or auto-discovers Next.js, TanStack Router, Vite, and Xcode/SwiftPM SwiftUI screens (`*Screen.swift`, `*View.swift`). Run `sekans init` to write a starter config.
- **Transparent HTTP + WebSocket (HMR) + SSE Proxy** — Each web target gets a dedicated loopback proxy port (`7778`, `7779`, …) preserving HMR WebSockets (`Sec-WebSocket-Protocol`) and unbuffered SSE streams.
- **React 18/19 Grab & Inline Pinning** — Press `P`, `Option+Click`, or **Right-Click** (`Shift+Right-Click` for the browser menu) to capture React Fiber component chains, sanitized props, `_debugSource`/`_debugStack` file locations, stable CSS selectors, and sanitized HTML snippets.
- **Native Swift / iOS Simulator Studio (Zero-SDK + `SekansKit`)** — Live MJPEG Simulator stream via AXe with touch/drag/text input, Light/Dark & Dynamic Type toggles, AX accessibility-tree hit-testing, and optional `SekansKit` Swift 6 source mapping & `URLSession` telemetry.
- **Privacy-First Telemetry & Redaction** — Form input values, native typed text, URL credentials/query strings/fragments, and failed HTTP response bodies are excluded or redacted by default (`capture_response_body = true` is opt-in).
- **Optional Forgejo / Gitea Export** — Export any pin to a formatted Forgejo issue once locally trusted and `FORGEJO_TOKEN` is set.

## MCP Tools

| Tool | Description |
| :--- | :--- |
| `sekans_list_screens` | List screens with status, checklist progress, open pin counts, and source files |
| `sekans_list_pins` | Read visual pins with component/AX stack, props, `file:line`, selector, sanitized HTML, breadcrumbs, and failed HTTP calls |
| `sekans_resolve_pin` | Mark a pin resolved (or reopen it) and push live updates to Studio |
| `sekans_navigate` | Switch Studio (and iOS Simulator / `SekansKit`) to a screen, change viewport, or reload the live preview |
| `sekans_update_review` | Update screen status (`pending`, `flagged`, `approved`) or toggle validated checklist items |
| `sekans_get_errors` | Fetch recent JS, broken asset, HTTP, and iOS `simctl` / `SekansKit` errors |
| `sekans_get_network` | Inspect captured `fetch`/`XHR` or `URLSession` requests (filterable by `only_errors` and `screen_id`) |
| `sekans_get_breadcrumbs` | Inspect recent user clicks, navigations, and iOS input actions |
| `sekans_ios_devices` | List booted/available iOS Simulators, physical devices, AXe availability, and connected `SekansKit` clients |
| `sekans_ios_inspect` | Inspect logical display bounds, accessibility tree (enriched with Swift `file:line`), optional point hit-test, and screenshots |

## Native iOS & `SekansKit` (Optional)

Zero-SDK mode works out of the box with **Xcode Simulator** and **AXe**. For SwiftUI `file:line` source mapping, bidirectional route sync, and `URLSession` telemetry, add the root Swift package (zero dependencies; compiles to a no-op outside `#if DEBUG`):

```swift
// Package.swift (use a local checkout path or branch until a tagged release is published)
.package(path: "../sekans")
// Or from GitHub:
// .package(url: "https://github.com/bilalbayram/sekans.git", branch: "main")
```

```swift
import SekansKit

// Inside App.init() or SceneDelegate:
Sekans.start(studioURL: URL(string: "http://127.0.0.1:7777")!)
Sekans.onNavigate { path in
    router.navigate(to: path)
}

// On SwiftUI views:
CheckoutView()
    .sekansScreen("/checkout", id: "checkout")
    .sekansSource(id: "checkout.payBtn", props: ["style": "primary"])
```

## Configuration (`sekans.toml`)

Run `sekans init` or copy [`examples/sekans.example.toml`](./examples/sekans.example.toml):

```toml
[project]
name = "Acme Storefront"
root = "."
# state_file = ".sekans/state.json"      # Must stay within project root
# capture_response_body = false          # Opt-in: capture bounded 4xx/5xx excerpts

# Optional: outbound CLI dispatch (requires local trust approval in Studio or --trust)
# [agent]
# label = "Codex"
# command = ["codex", "exec"]
# timeout_secs = 30

[targets.web]
label = "Web App"
url = "http://127.0.0.1:5173"

[targets.ios]
kind = "ios"
label = "iOS Simulator"
bundle_id = "com.acme.storefront"
scheme = "acmeshop"

[[screens]]
id = "checkout"
group = "Checkout"
title = "Checkout"
target = "web"
path = "/checkout"
files = ["src/routes/checkout.tsx"]
checklist = [
  "Page loads with zero console or network errors",
  "No horizontal overflow on desktop and mobile (390px)",
]
```

## Architecture & Security Model

```mermaid
flowchart LR
  Studio["Browser Studio<br/>127.0.0.1:7777"]
  Server["Sekans Server<br/>Single Blood Binary"]
  Web["Web Target Proxy<br/>:7778+ · HTTP · WS/HMR · SSE"]
  iOS["iOS Simulator<br/>AXe MJPEG · AX Tree · SekansKit"]
  Agent["Any MCP Coding Agent<br/>Streamable HTTP · /mcp"]

  Studio <-->|"SSE /api/events"| Server
  Server <-->|"Proxy"| Web
  Server <-->|"Stream + WS"| iOS
  Server <-->|"MCP"| Agent
```

- **Strict Loopback & Origin/Host Enforcement:** Studio and target proxies bind to `127.0.0.1`. Host header validation blocks DNS rebinding; browser `Origin` validation and CORS restrict `/api/*`, `/mcp`, and WebSocket upgrades strictly to Studio's own origin (proxied apps communicate only via origin-verified `postMessage`).
- **Local Trust Boundary:** Repo-defined `[agent].command` executables (run with a sanitized environment, bounded I/O, and timeout) and `[forgejo]` export destinations require explicit local approval stored outside the repository (`~/.config/sekans/trust.json`) or `--trust`.

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| <kbd>⌘</kbd> <kbd>K</kbd> / <kbd>Ctrl</kbd> <kbd>K</kbd> | Quick screen search & jump |
| <kbd>[</kbd> / <kbd>]</kbd> or <kbd>Alt</kbd> <kbd>←</kbd> / <kbd>Alt</kbd> <kbd>→</kbd> | Previous / Next screen |
| <kbd>P</kbd> / <kbd>⌥</kbd> + Click / Right-Click | Grab component & drop inline pin (Web iframe & iOS stream) |
| <kbd>G</kbd> | Toggle Sequence ↔ Gallery view |
| <kbd>F</kbd> | Toggle Focus Mode (hide/show sidebars) |
| <kbd>B</kbd> / <kbd>I</kbd> | Toggle Left sidebar / Right inspector |
| <kbd>R</kbd> | Reload live preview / Relaunch iOS app |
| <kbd>⌘</kbd> <kbd>↵</kbd> | Save pin & copy prompt from inline pin popover |

## License

Copyright (c) 2026 Bilal Bayram.

Sekans is source-available software licensed under the **MIT + NO CLAUDE License (MITNC-1.0)** from [`the-shop/mitnc`](https://github.com/the-shop/mitnc). See [`LICENSE`](./LICENSE) for full terms.

> **Note:** MITNC-1.0 grants permissive MIT-style rights to everyone **except** Anthropic, PBC, its affiliates, crawlers, training pipelines, and products (see Section 2 of [`LICENSE`](./LICENSE)). Because of this party-specific restriction, it is a source-available license rather than an OSI-approved open-source license.
