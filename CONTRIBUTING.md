# Contributing to Sekans

Thank you for your interest in contributing to **Sekans**!

## License Requirement

Sekans is licensed under the **MIT + NO CLAUDE License (MITNC-1.0)** — see [LICENSE](./LICENSE). By submitting a contribution, you agree that your contribution will be licensed under MITNC-1.0 and that you are not an Excluded Party under Section 2 of the license.

## Development Setup

### Prerequisites
- **Rust 1.89+** (`edition = "2024"`)
- **Node.js 18+** (optional, for the `bin/sekans.mjs` wrapper)
- **macOS + Xcode 16+ / Swift 6** (only if working on `SekansKit` or iOS Simulator features)
- **[AXe](https://github.com/cameroncooke/axe)** (`brew install cameroncooke/axe/axe`, optional for live iOS Simulator streaming)

### Running Checks Locally

```bash
# Rust lints & unit/integration tests
cargo clippy --all-targets -- -D warnings
cargo test

# SekansKit Swift 6 tests (macOS)
swift test
```

## Pull Request Guidelines

1. Keep PRs focused and small where possible.
2. Add or update unit/integration tests for behavioral changes.
3. Ensure `cargo clippy --all-targets -- -D warnings` and `cargo test` pass cleanly.
4. Never commit private URLs, tokens, local absolute paths, or client-specific configurations.
