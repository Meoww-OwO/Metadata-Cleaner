#!/usr/bin/env bash
set -euo pipefail

VERSION="${VERSION:-0.1.0}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DIST="$ROOT/dist"

main() {
  local arch="${1:?usage: package_macos.sh <x86_64|aarch64> [target-triple]}"
  local target="${2:-}"
  local label
  case "$arch" in
    x86_64) label="x64" ;;
    aarch64) label="arm64" ;;
    *) echo "unknown arch: $arch" >&2; exit 1 ;;
  esac
  local bin
  if [ -n "$target" ]; then
    bin="$ROOT/target/$target/release/metaclean"
  else
    bin="$ROOT/target/release/metaclean"
  fi
  if [ ! -f "$bin" ]; then
    echo "missing binary: $bin" >&2
    exit 1
  fi
  mkdir -p "$DIST" "$ROOT/out/macos"
  local app="$ROOT/out/macos/Metaclean.app"
  rm -rf "$app"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  install -m 755 "$bin" "$app/Contents/MacOS/metaclean"
  local icon="$ROOT/crates/metaclean-app/assets/icons/app-icon.png"
  local icns="$ROOT/crates/metaclean-app/assets/icons/app-icon.icns"
  if [ -f "$icns" ]; then
    cp "$icns" "$app/Contents/Resources/AppIcon.icns"
  else
    cp "$icon" "$app/Contents/Resources/AppIcon.png"
  fi
  cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Metaclean</string>
  <key>CFBundleDisplayName</key><string>Metaclean</string>
  <key>CFBundleIdentifier</key><string>com.metaclean.app</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleExecutable</key><string>metaclean</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
EOF
  local dmg="$DIST/Metaclean-${VERSION}-macos-${label}.dmg"
  rm -f "$dmg"
  local staging="$ROOT/out/macos/dmg"
  rm -rf "$staging"
  mkdir -p "$staging"
  cp -R "$app" "$staging/Metaclean.app"
  ln -s /Applications "$staging/Applications"
  hdiutil create -volname "Metaclean ${VERSION}" -srcfolder "$staging" -ov -format UDZO "$dmg"
}

main "$@"
