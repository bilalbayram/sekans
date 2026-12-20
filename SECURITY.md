# Security Policy

## Scope & Architecture Notes

Sekans is a **local developer workstation tool**. By default:
- Studio and target reverse proxies bind strictly to loopback (`127.0.0.1`).
- Middleware enforces loopback `Host` header validation and restricts browser `Origin` access and CORS on `/api/*`, `/mcp`, and WebSocket upgrades strictly to Studio's own origin (proxied apps communicate solely via origin-verified `postMessage`).
- Repository-configured `[agent].command` executables and `[forgejo]` export targets require explicit local trust approval stored outside the repository (`~/.config/sekans/trust.json`) or `--trust`.
- Project file access (thumbnails, state files, config writes) enforces project-root canonical path & symlink boundary checks with exclusive temporary files.
- Form input values, native typed text, URL query strings/credentials, and failed HTTP response bodies are excluded or redacted by default.
- `SekansKit` is guarded by `#if DEBUG` (complete no-op in Release builds) and automatically redacts sensitive query parameters and credentials in network telemetry.

Do **not** expose Sekans Studio (`127.0.0.1:7777`) or its `/mcp` endpoint to untrusted networks.

## Reporting a Vulnerability

If you discover a security vulnerability (for example, CORS bypass, path traversal, command injection in iOS/AXe wrappers, or secret leakage), please report it privately via GitHub Security Advisories on `bilalbayram/sekans` rather than opening a public issue.

Please include:
- A concise description of the issue and affected file/endpoint
- Steps to reproduce or a minimal proof of concept
- Any suggested remediation if known
