#!/usr/bin/env bash
set -euo pipefail

VERSION="${VERSION:-0.1.0}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DIST="$ROOT/dist"
TARGET="${TARGET:-x86_64-unknown-linux-gnu}"

BIN="$ROOT/target/$TARGET/release/metaclean"
if [ ! -f "$BIN" ]; then
  BIN="$ROOT/target/release/metaclean"
fi
if [ ! -f "$BIN" ]; then
  echo "missing binary: $BIN" >&2
  exit 1
fi

mkdir -p "$DIST" "$ROOT/out/linux"

ICON="$ROOT/crates/metaclean-app/assets/icons/app-icon.png"
DESKTOP="$ROOT/packaging/linux/metaclean.desktop"

stage() {
  local dir="$1"
  mkdir -p "$dir/usr/bin" "$dir/usr/share/applications" "$dir/usr/share/icons/hicolor/256x256/apps"
  install -m 755 "$BIN" "$dir/usr/bin/metaclean"
  install -m 644 "$DESKTOP" "$dir/usr/share/applications/metaclean.desktop"
  install -m 644 "$ICON" "$dir/usr/share/icons/hicolor/256x256/apps/metaclean.png"
}

DEBROOT="$ROOT/out/linux/deb"
rm -rf "$DEBROOT"
stage "$DEBROOT"
mkdir -p "$DEBROOT/DEBIAN"
sed "s/@VERSION@/$VERSION/" "$ROOT/packaging/linux/metaclean.control" > "$DEBROOT/DEBIAN/control"
(cd "$DEBROOT" && find usr -type f -print0 | xargs -0 md5sum) > "$DEBROOT/DEBIAN/md5sums"
dpkg-deb --build --root-owner-group "$DEBROOT" "$DIST/metaclean_${VERSION}_amd64.deb"

APPIMAGE_DIR="$ROOT/out/linux/AppDir"
rm -rf "$APPIMAGE_DIR"
mkdir -p "$APPIMAGE_DIR/usr/bin" "$APPIMAGE_DIR/usr/share/applications" "$APPIMAGE_DIR/usr/share/icons/hicolor/256x256/apps"
install -m 755 "$BIN" "$APPIMAGE_DIR/usr/bin/metaclean"
install -m 644 "$DESKTOP" "$APPIMAGE_DIR/metaclean.desktop"
install -m 644 "$ICON" "$APPIMAGE_DIR/metaclean.png"
install -m 644 "$ICON" "$APPIMAGE_DIR/usr/share/icons/hicolor/256x256/apps/metaclean.png"
cat > "$APPIMAGE_DIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/metaclean" "$@"
EOF
chmod +x "$APPIMAGE_DIR/AppRun"

if [ "${SKIP_APPIMAGE:-0}" != "1" ]; then
  if ! command -v appimagetool >/dev/null 2>&1; then
    curl -fsSL -o "$ROOT/out/linux/appimagetool" "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
    chmod +x "$ROOT/out/linux/appimagetool"
  fi
  APPIMAGETOOL="$(command -v appimagetool || echo "$ROOT/out/linux/appimagetool")"
  export APPIMAGE_EXTRACT_AND_RUN=1
  ARCH=x86_64 "$APPIMAGETOOL" --no-appstream "$APPIMAGE_DIR" "$DIST/Metaclean-${VERSION}-x86_64.AppImage"
fi

RPMTOP="$ROOT/out/linux/rpmbuild"
rm -rf "$RPMTOP"
mkdir -p "$RPMTOP/SOURCES" "$RPMTOP/SPECS" "$RPMTOP/BUILD" "$RPMTOP/RPMS" "$RPMTOP/SRPMS"
cp "$BIN" "$RPMTOP/SOURCES/metaclean"
cp "$DESKTOP" "$RPMTOP/SOURCES/metaclean.desktop"
cp "$ICON" "$RPMTOP/SOURCES/metaclean.png"
cp "$ROOT/packaging/linux/metaclean.spec" "$RPMTOP/SPECS/metaclean.spec"
rpmbuild -bb --define "_topdir $RPMTOP" --define "version $VERSION" --define "_sourcedir $RPMTOP/SOURCES" "$RPMTOP/SPECS/metaclean.spec"
cp "$RPMTOP/RPMS"/*/metaclean-"$VERSION"-*.rpm "$DIST/"
