# Contributing to Sekans

Thank you for your interest in contributing to **Sekans**!

## License Requirement

Sekans is licensed under the **MIT + NO CLAUDE License (MITNC-1.0)** — see [LICENSE](./LICENSE). By submitting a contribution, you agree that your contribution will be licensed under MITNC-1.0 and that you are not an Excluded Party under Section 2 of the license.

## Development Setup

### Prerequisites
- **[Blood](https://github.com/anomalyco/blood) `v0.0.19`**
- **Node.js 18+** (for `bin/sekans.mjs`, JS redaction parity, and live E2E suites)
- **macOS + Xcode 16+ / Swift 6** (only if working on `SekansKit` or iOS Simulator features)
- **Managed AXe sidecar** (`./scripts/build-axe.sh`, optional for live iOS Simulator streaming on macOS)

### Running Checks Locally

```bash
# Blood packages, typecheck, unit/integration tests, and release build
(cd blood && blood pkg fetch && blood check && blood test && blood build --release -o sekans)

# CLI wrapper, JS redaction parity, and live E2E suite
node --check bin/sekans.mjs
node scripts/test-redact-parity.mjs
node scripts/test-blood-e2e.mjs

# SekansKit Swift 6 tests (macOS)
swift test
```

## Pull Request Guidelines

1. Keep PRs focused and small where possible.
2. Add or update unit/integration tests for behavioral changes.
3. Ensure `blood check`, `blood test`, `scripts/test-redact-parity.mjs`, and `scripts/test-blood-e2e.mjs` pass cleanly.
4. Never commit private URLs, tokens, local absolute paths, or client-specific configurations.

## Releasing & Homebrew Tap

Pushing a semver tag (`vX.Y.Z`) triggers [`.github/workflows/release.yml`](./.github/workflows/release.yml), which verifies that `package.json`, `blood/package.blood`, and `blood/main.blood` all match `X.Y.Z`, builds release tarballs for `darwin-arm64`, `linux-x86_64`, and `linux-arm64`, publishes the GitHub Release + `SHA256SUMS.txt`, and renders `Formula/sekans.rb`.

To enable automatic Homebrew tap updates:
1. Create a public GitHub repository named `bilalbayram/homebrew-tap`.
2. Add either a repo-scoped write deploy key on `bilalbayram/homebrew-tap` saved as `HOMEBREW_TAP_DEPLOY_KEY` (preferred) or a fine-grained PAT (`Contents: Read and write`) saved as `HOMEBREW_TAP_TOKEN` in `bilalbayram/sekans` Actions secrets.
3. Push a tag (e.g. `git tag v0.5.0 && git push origin v0.5.0`), or run the `Release` workflow manually via **Actions → Release → Run workflow**.
