<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./docs/media/sekans-logo-dark.svg" />
  <source media="(prefers-color-scheme: light)" srcset="./docs/media/sekans-logo-light.svg" />
  <img alt="Sekans" src="./docs/media/sekans-logo-light.svg" height="44" />
</picture>

<br />

**Click what looks wrong in your running app. Send it straight to a coding agent with the screenshot, component tree, and source line attached.**

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-111113.svg)](./LICENSE)
[![Blood 0.0.19](https://img.shields.io/badge/Blood-0.0.19-DC2626.svg)](https://github.com/anomalyco/blood)
[![Swift 6](https://img.shields.io/badge/SekansKit-Swift%206-F05138.svg)](./Package.swift)
[![MCP](https://img.shields.io/badge/MCP-Streamable%20HTTP-2563EB.svg)](#connecting-an-agent)

<br />

<img src="./docs/media/sekans-workflow.png" alt="Sekans workflow: Gallery, Sequence, Pin feedback, Source context, Agent handoff, and Live review" width="100%" />

</div>

Reviewing UI with a coding agent usually sucks: you take a screenshot, describe which button on which page you meant, copy a console error, paste it into chat, wait, refresh, repeat.

**Sekans** sits in front of your local web app (React 18/19, Next.js, Vite, TanStack Router) or **iOS Simulator** as a single native binary. You step through your screens, click or right-click any element to drop a pin, and Sekans quietly packs everything the agent actually needs — a **cropped screenshot of the component**, React/SwiftUI component stack, `file:line`, props, selector, recent clicks, and failed HTTP calls — then lets you **spawn or continue a thread right from the studio**.

---

## Install

### Homebrew (macOS Apple Silicon & Linux)

```bash
brew install bilalbayram/tap/sekans

# Optional (macOS iOS Simulator streaming):
brew install cameroncooke/axe/axe
```

### Build from source

Requires **[Blood](https://github.com/anomalyco/blood) `v0.0.19`**. On macOS, if you also want live iOS Simulator streaming without Homebrew AXe, run `./scripts/build-axe.sh` (builds [`cameroncooke/AXe`](https://github.com/cameroncooke/AXe) `v2.4.1`).

```bash
git clone https://github.com/bilalbayram/sekans.git
cd sekans
(cd blood && blood pkg fetch && blood build --release -o sekans)
npm link

# Optional (macOS iOS Simulator):
./scripts/build-axe.sh
```

> [`bin/sekans.mjs`](./bin/sekans.mjs) is a tiny wrapper so `sekans` works globally after `npm link` (launches `blood/sekans`, falls back to `PATH`, or compiles on the fly).

## Run it

```bash
# Auto-discovers screens in any Next.js, Vite, TanStack, or SwiftUI project
cd ~/Developer/my-app
sekans --open

# Or point directly at an already-running dev server
sekans --url http://localhost:5173 --open
```

Want a config file to edit or check in? Run `sekans init`.

---

## How it works

1. **Step through screens** with `[` / `]`, jump with `⌘K`, or hit `G` to scan everything in **Gallery** view.
2. **Grab anything** (`P`, `Option+Click`, or **Right-Click**; `Shift+Right-Click` keeps the normal browser menu). Sekans captures a cropped PNG of the element (or you can `⌘V` any image) along with its React/SwiftUI source context.
3. **Review across screens** — switch the Pins tray between `This` and `All`, select one or more pins, and hit **`Send to Thread`** (`⌘↵` continues your active thread, `⇧⌘↵` or `▾` spawns a fresh one with your chosen runner/model).
4. **Two-way pin threads** — pins aren't dead sticky notes. Ask `"should we even keep this tab? wdyt?"` and the agent can reply directly inside the pin with a 1-click action chip, or edit the code, reload the stage, and mark the pin **`Needs Review`** for you to verify.

![Sekans Gallery overview inspecting Northwall screens](./docs/media/sekans-gallery.png)

---

## Connecting an agent

Sekans works in two complementary ways:

- **Direct thread spawning (built-in):** If you have **T3 Code** (`t3`), **Codex** (`codex`), or **OpenCode** (`opencode`) installed locally, Sekans auto-detects them. Pick a runner and model in the topbar `▾` menu to spawn a new thread or continue a live project thread — no copy-paste needed. *(If no runner is installed, it cleanly falls back to 1-click `Copy Handoff`.)*
- **Bidirectional MCP:** Sekans exposes a local **Streamable HTTP MCP** server at `http://127.0.0.1:7777/mcp` so your agent can inspect pins, view cropped screenshots as native image blocks, reply inline, reload the preview, and resolve pins live.

<details>
<summary><strong>Generic MCP setup guide</strong></summary>

Point any Streamable HTTP MCP client at:

```text
http://127.0.0.1:7777/mcp
```

Generic config snippet:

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

Reload MCP in your client. Once it makes its first call, the topbar pill turns green and shows live tool activity.

> **Custom CLI runner:** You can also define an `[agent]` command in `sekans.toml` (`command = ["..."]`) to pipe formatted handoffs over stdin. Repo-defined commands and Forgejo exports require explicit local trust approval in Studio (or `--trust` on the CLI).

</details>

---

## What's under the hood

- **Single native Blood binary** — Fast loopback HTTP/SSE/WebSocket proxy (`:7778+`) that keeps Vite/Next HMR and SSE streams intact without touching your app's code.
- **Automatic component screenshots** — Zero-dependency DOM crop on web and canvas crop on iOS Simulator, stored cleanly in `.sekans/pins/<id>.png` (never bloating state JSON) and exposed to multimodal agents via MCP.
- **Native iOS Simulator studio** — Live MJPEG stream via AXe, touch/drag/typing, Light/Dark & Dynamic Type switches, freeze-on-grab, accessibility tree hit-testing, and optional `SekansKit` for SwiftUI `file:line` mapping.
- **Privacy by default** — Form values, passwords, typed native text, URL query strings/credentials, and HTTP error bodies are excluded or redacted by default (`capture_response_body = true` is opt-in).
- **Loopback-only security** — Strict `127.0.0.1` binding, `Host`/`Origin` enforcement, and local trust stored outside the repo (`~/.config/sekans/trust.json`).

---

## MCP Tools

| Tool | What it does |
| :--- | :--- |
| `sekans_list_screens` | List screens, status, checklist progress, open pin counts, and related files |
| `sekans_list_pins` | Read pins with status, replies, component/AX stack, props, `file:line`, `screenshot_path`, breadcrumbs, and failed HTTP calls |
| `sekans_get_pin_screenshot` | Return a pin's cropped component PNG as a native MCP `image` block plus metadata |
| `sekans_reply_pin` | Post a reply inside a pin thread, optionally transition status (`needs_review`, `in_progress`, etc.), or attach a 1-click `action_label` |
| `sekans_update_pin` | Update pin status, note, or linked coding thread (`thread_id`, `thread_url`, `thread_title`) |
| `sekans_resolve_pin` | Mark a pin resolved (or reopen it) and push the update live to Studio |
| `sekans_navigate` | Switch Studio (and iOS Simulator / `SekansKit`) to a screen, change viewport, or reload |
| `sekans_update_review` | Update screen status (`pending`, `flagged`, `approved`) or checklist items |
| `sekans_get_errors` | Recent JS, broken asset, HTTP, and iOS errors |
| `sekans_get_network` | Recent `fetch`/`XHR` or `URLSession` calls (filterable by `only_errors` and `screen_id`) |
| `sekans_get_breadcrumbs` | Recent clicks, route changes, and iOS inputs leading up to a bug |
| `sekans_ios_devices` | Available/booted iOS Simulators, physical devices, AXe status, and `SekansKit` clients |
| `sekans_ios_inspect` | Logical screen size, accessibility tree (with Swift `file:line`), point hit-test, and screenshots |

---

## Native iOS & `SekansKit` (Optional)

Zero-SDK mode works out of the box with **Xcode Simulator** and **AXe**. If you also want SwiftUI `file:line` source mapping, route sync, and `URLSession` telemetry, add the root Swift package (zero dependencies; compiles out completely outside `#if DEBUG`):

```swift
// Package.swift
.package(url: "https://github.com/bilalbayram/sekans.git", branch: "main")
```

```swift
import SekansKit

// App.init() or SceneDelegate:
Sekans.start(studioURL: URL(string: "http://127.0.0.1:7777")!)
Sekans.onNavigate { path in router.navigate(to: path) }

// SwiftUI view:
CheckoutView()
    .sekansScreen("/checkout", id: "checkout")
    .sekansSource(id: "checkout.payBtn", props: ["style": "primary"])
```

---

## Config (`sekans.toml`)

Optional — run `sekans init` or copy [`examples/sekans.example.toml`](./examples/sekans.example.toml):

```toml
[project]
name = "Acme Storefront"
root = "."
# state_file = ".sekans/state.json"
# capture_response_body = false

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
  "Zero console or network errors",
  "No horizontal overflow on 390px mobile",
]
```

---

## Shortcuts

| Key | Action |
| :--- | :--- |
| <kbd>⌘K</kbd> | Jump to screen or run command |
| <kbd>[</kbd> / <kbd>]</kbd> | Previous / next screen |
| <kbd>P</kbd> / Right-Click | Grab component & drop pin |
| <kbd>G</kbd> | Sequence ↔ Gallery |
| <kbd>I</kbd> | Toggle Pins tray |
| <kbd>B</kbd> | Screen menu |
| <kbd>F</kbd> | Focus mode (hide chrome) |
| <kbd>R</kbd> | Reload preview / relaunch iOS app |
| <kbd>⌘↵</kbd> | Send pins to active thread (or spawn new) |
| <kbd>⇧⌘↵</kbd> | Spawn a fresh new thread |

---

## License

Copyright (c) 2026 Bilal Bayram.

Sekans is source-available software licensed under the **MIT + NO CLAUDE License (MITNC-1.0)** from [`the-shop/mitnc`](https://github.com/the-shop/mitnc). See [`LICENSE`](./LICENSE) for full terms.

> **Note:** MITNC-1.0 grants permissive MIT-style rights to everyone **except** Anthropic, PBC, its affiliates, crawlers, training pipelines, and products (Section 2 of [`LICENSE`](./LICENSE)). Because of that restriction, it is a source-available license rather than an OSI-approved open-source license.
