# Changelog

All notable changes to **Sekans** are documented in this file.

## [0.5.0] - 2026-12-30

### Changed
- **Blood Native Binary Rewrite:** Ported the Sekans server, proxy, MCP endpoint, and iOS Simulator controller to a single native [Blood](https://github.com/anomalyco/blood) (`v0.0.19`) binary.
- **Sekans Canvas Studio Redesign:** Redesigned Studio UI with smoother motion, Focus Mode, and updated AXe `v2.4.1` iOS Simulator streaming support.

### Added
- **Component Screenshots & Pin-to-Thread UX:** Automatic cropped DOM/canvas component screenshots saved to `.sekans/pins/<id>.png`, exposed via `sekans_get_pin_screenshot`, plus direct thread spawning/continuation for T3 Code, Codex, and OpenCode.
- **Prebuilt Releases & Homebrew Tap:** Added GitHub Release builds for macOS Apple Silicon (`darwin-arm64`), Linux `x86_64`, and Linux `arm64`, with automated updates to `bilalbayram/homebrew-tap` (`brew install bilalbayram/tap/sekans`).

## [0.4.0] - 2026-12-20

### Added
- **Native Swift / iOS Simulator Studio:** Zero-SDK live MJPEG video streaming via [AXe](https://github.com/cameroncooke/axe), interactive tap/swipe/text/Home controls, Light/Dark appearance toggle, Dynamic Type presets (`L`–`AX-XL`), clean status bar (`9:41`), gallery screenshot capture, and accessibility tree (`axe describe-ui`) grab & right-click pinning.
- **`SekansKit` Swift 6 Package:** Optional zero-dependency `#if DEBUG` Swift package (`Package.swift` & `packages/SekansKit`) providing SwiftUI `file:line` source mapping (`.sekansSource()`), bidirectional route synchronization (`.sekansScreen()`), `URLProtocol` network telemetry with secret redaction, and crash/breadcrumb reporting.
- **Zero-Config Auto-Discovery & `sekans init`:** Automatically detects `package.json`, active local dev ports, Next.js / TanStack Router / Pages routes, and Xcode / SwiftPM SwiftUI screens.
- **Transparent WebSocket (HMR) + SSE Reverse Proxy:** Unbuffered streaming for Vite, Next.js, and TanStack HMR sockets (`Sec-WebSocket-Protocol` preserved) and Server-Sent Events.
- **React 18/19 Fiber Grab & Telemetry:** Right-click or `P` component picker with React Fiber stack, sanitized props summary, `_debugSource`/`_debugStack`, stable CSS selectors (`data-testid`/`name`/`aria-label`), failed HTTP capture, and action breadcrumbs.
- **Expanded MCP Tools:** Added `sekans_get_network`, `sekans_get_breadcrumbs`, `sekans_ios_devices`, and `sekans_ios_inspect`.

### Security
- Enforced strict loopback `Host` and browser `Origin` validation (HTTP 403 on untrusted origins/hosts) and restricted Studio CORS strictly to Studio's own origin (no proxy-origin API access).
- Hardened iframe `postMessage` verification (`event.source` + exact proxy origin) and limited outgoing pin payloads to render-only coordinates/selectors.
- Added an out-of-repo local trust store (`~/.config/sekans/trust.json` / `--trust`) for repository-configured `[agent].command` executables and `[forgejo]` export targets, with sanitized subprocess environments, bounded output, and timeout enforcement.
- Excluded form input values, native typed text, URL query/fragment/userinfo, and failed HTTP response bodies by default (`capture_response_body = true` is opt-in), with shared secret redaction before persistence and export.
- Hardened project-root path traversal, symlink-escape, and atomic exclusive-temp-file checks across thumbnails, config, and state files.

## [0.3.0] - 2026-12-18

### Changed
- Complete Linear / Vercel Geist-inspired Studio UI & UX overhaul with Focus Mode (`F`), Quick Screen Search (`⌘K`), and polished Sequence / Gallery views.

## [0.2.0] - 2026-12-18

### Changed
- **Breaking:** Removed embedded agent loop (`CLIProxyAPI`) in favor of a pure, bidirectional Streamable HTTP MCP (`/mcp`) + SSE (`/api/events`) + pluggable agent dispatch architecture.

## [0.1.0] - 2026-12-18

### Added
- Initial Rust single-binary Screen Sequence Studio (`1/N → N/N` + Gallery view), per-target reverse proxy with DOM pin bridge, and optional Forgejo issue export.
