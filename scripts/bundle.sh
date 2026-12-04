#!/bin/zsh
# Builds a release binary and assembles "dist/Dockyard.app" (macOS).
#
# Usage: scripts/bundle.sh [--install]
#   --install  copy the app to /Applications (or ~/Applications if not writable)
# Env:
#   TARGET     Rust target triple, e.g. x86_64-apple-darwin (default: host)
#   SKIP_BUILD=1 reuse an existing build
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
APP="$ROOT/dist/Dockyard.app"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)

if [[ -n "${TARGET:-}" ]]; then
  BIN="target/$TARGET/release/dockyard"
  [[ -n "${SKIP_BUILD:-}" ]] || cargo build --release --target "$TARGET"
else
  BIN="target/release/dockyard"
  [[ -n "${SKIP_BUILD:-}" ]] || cargo build --release
fi

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/dockyard"
sed "s/__VERSION__/$VERSION/g" packaging/Info.plist > "$APP/Contents/Info.plist"
cp packaging/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"

codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true
echo "Built: $APP ($VERSION)"

if [[ "${1:-}" == "--install" ]]; then
  DEST=/Applications
  [[ -w "$DEST" ]] || { DEST="$HOME/Applications"; mkdir -p "$DEST"; }
  pkill -x dockyard 2>/dev/null || true
  rm -rf "$DEST/Dockyard.app"
  ditto "$APP" "$DEST/Dockyard.app"
  echo "Installed: $DEST/Dockyard.app"
fi
