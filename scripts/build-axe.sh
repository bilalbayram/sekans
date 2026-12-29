#!/usr/bin/env bash
set -euo pipefail

# Build and install Sekans's managed AXe sidecar from upstream cameroncooke/AXe
# (v2.4.1 includes the leak-free stream-video fix, Mini device geometry fix, and reliable taps).

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

AXE_REPO="${SEKANS_AXE_REPO:-https://github.com/cameroncooke/AXe.git}"
AXE_BRANCH="${SEKANS_AXE_BRANCH:-main}"
AXE_REF="${SEKANS_AXE_REF:-v2.4.1}"
AXE_BASE_VERSION="${SEKANS_AXE_BASE_VERSION:-v2.4.1}"
DEFAULT_DEST="${XDG_DATA_HOME:-$HOME/.local/share}/sekans/axe"
CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/sekans/axe-src"

DEST="$DEFAULT_DEST"
FORCE=0

usage() {
  cat <<EOF
Usage: $(basename "$0") [OPTIONS]

Build and install the pinned AXe sidecar bundle for Sekans (macOS only; default cameroncooke/AXe v2.4.1).

Options:
  --dest <DIR>  Install bundle into DIR (default: \$XDG_DATA_HOME/sekans/axe or ~/.local/share/sekans/axe)
  --in-tree     Install into <sekans-repo>/blood/libexec/axe
  --force       Rebuild even if the pinned revision is already installed
  -h, --help    Show this help

Environment overrides:
  SEKANS_AXE_REPO    Git URL (default: $AXE_REPO)
  SEKANS_AXE_BRANCH  Branch to fetch (default: $AXE_BRANCH)
  SEKANS_AXE_REF     Commit/tag to check out (default: $AXE_REF)
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --dest)
      [[ $# -ge 2 ]] || { echo "error: --dest requires a directory path" >&2; exit 2; }
      DEST="$2"
      shift 2
      ;;
    --in-tree)
      DEST="$REPO_ROOT/blood/libexec/axe"
      shift
      ;;
    --force)
      FORCE=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "error: unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "error: AXe is only supported on macOS (detected $(uname -s))." >&2
  exit 1
fi

command -v git >/dev/null 2>&1 || { echo "error: git is required." >&2; exit 1; }
command -v swift >/dev/null 2>&1 || { echo "error: Swift / Xcode Command Line Tools are required." >&2; exit 1; }

if [[ "$FORCE" -eq 0 && -x "$DEST/axe" && -f "$DEST/REVISION" ]]; then
  INSTALLED_REV="$(tr -d '[:space:]' < "$DEST/REVISION")"
  if [[ "$INSTALLED_REV" == "$AXE_REF" ]]; then
    INSTALLED_VER="$("$DEST/axe" --version 2>/dev/null || echo unknown)"
    echo "AXe sidecar already up to date at $DEST/axe ($INSTALLED_VER, rev $INSTALLED_REV)."
    exit 0
  fi
fi

mkdir -p "$(dirname "$CACHE_DIR")" "$(dirname "$DEST")"

if [[ ! -d "$CACHE_DIR/.git" ]]; then
  echo "==> Cloning $AXE_REPO ($AXE_BRANCH) into $CACHE_DIR..."
  git clone --filter=blob:none --branch "$AXE_BRANCH" "$AXE_REPO" "$CACHE_DIR"
else
  echo "==> Updating $CACHE_DIR from $AXE_REPO..."
  git -C "$CACHE_DIR" remote set-url origin "$AXE_REPO"
  git -C "$CACHE_DIR" fetch origin "$AXE_BRANCH"
fi

# Fetch tags so AXe's build plugin embeds semver (e.g., v2.4.1) into `axe --version`.
git -C "$CACHE_DIR" fetch --tags --force origin

if ! git -C "$CACHE_DIR" cat-file -e "${AXE_REF}^{commit}" 2>/dev/null; then
  git -C "$CACHE_DIR" fetch origin "$AXE_REF"
fi

git -C "$CACHE_DIR" checkout --force --detach "${AXE_REF}^{commit}"
RESOLVED_SHA="$(git -C "$CACHE_DIR" rev-parse --short=7 HEAD)"
DESCRIBE_VER="$(git -C "$CACHE_DIR" describe --tags --match 'v[0-9]*' 2>/dev/null || true)"
BUILD_AXE_VERSION="${AXE_VERSION:-${DESCRIBE_VER:-${AXE_BASE_VERSION}-sekans-${RESOLVED_SHA}}}"

if [[ -x "$CACHE_DIR/scripts/build.sh" ]]; then
  echo "==> Building IDBKit XCFrameworks (skipped automatically if up to date)..."
  (cd "$CACHE_DIR" && scripts/build.sh frameworks-if-needed)
fi

echo "==> Building AXe ($BUILD_AXE_VERSION, rev $RESOLVED_SHA) with swift build -c release..."
(cd "$CACHE_DIR" && swift build -c release)
BIN_DIR="$(cd "$CACHE_DIR" && swift build -c release --show-bin-path)"

if [[ ! -x "$BIN_DIR/axe" ]]; then
  echo "error: built binary not found at $BIN_DIR/axe" >&2
  exit 1
fi

STAGING="${DEST}.staging.$$"
BACKUP="${DEST}.prev.$$"
cleanup() {
  rm -rf "$STAGING" "$BACKUP"
}
trap cleanup EXIT

rm -rf "$STAGING"
mkdir -p "$STAGING"
cp "$BIN_DIR/axe" "$STAGING/axe"
chmod 755 "$STAGING/axe"

shopt -s nullglob
for item in "$BIN_DIR"/*.framework "$BIN_DIR"/*.bundle; do
  cp -R "$item" "$STAGING/"
done
shopt -u nullglob

BUILT_VER="$("$STAGING/axe" --version 2>/dev/null | head -n 1 | tr -d '\r')"
if [[ -z "$BUILT_VER" ]]; then
  echo "error: staged AXe binary failed --version smoke check." >&2
  exit 1
fi

STAMP_VER="$BUILT_VER"
if [[ ! "$STAMP_VER" =~ [0-9]+\.[0-9]+\.[0-9]+ ]]; then
  STAMP_VER="$BUILD_AXE_VERSION"
fi

printf '%s\n' "$AXE_REF" > "$STAGING/REVISION"
printf '%s\n' "$STAMP_VER" > "$STAGING/VERSION"

if [[ -e "$DEST" ]]; then
  mv "$DEST" "$BACKUP"
fi
mv "$STAGING" "$DEST"
rm -rf "$BACKUP"

echo "==> Installed AXe sidecar: $DEST/axe ($STAMP_VER, rev $RESOLVED_SHA)"
echo "    Sekans picks up this sidecar automatically (no SEKANS_AXE_BIN required)."
