#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

if [[ -d "$HOME/.cargo/bin" ]]; then
  export PATH="$HOME/.cargo/bin:$PATH"
fi

INSTALL_TO_APPLICATIONS=false
BUILD_DMG=false
SKIP_BUILD=false

for arg in "$@"; do
  case "$arg" in
    --install) INSTALL_TO_APPLICATIONS=true ;;
    --dmg) BUILD_DMG=true ;;
    --skip-build) SKIP_BUILD=true ;;
    -h|--help)
      cat <<'EOF'
Usage: packaging/build-macos-app.sh [options]

Builds a release macOS application bundle at dist/PixSee.app.

Options:
  --install      Copy dist/PixSee.app to /Applications/PixSee.app
  --dmg          Also package a distributable DMG in dist/
  --skip-build   Reuse existing target/release/pixsee binary
  -h, --help     Show this help message
EOF
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 1
      ;;
  esac
done

VERSION="$(awk -F'"' '/^version[[:space:]]*=/ { print $2; exit }' "$ROOT_DIR/Cargo.toml")"
VERSION="${VERSION:-0.1.0}"
ARCH="$(uname -m)"

APP_NAME="PixSee"
BUNDLE_ID="com.pixsee.app"
DIST_DIR="$ROOT_DIR/dist"
APP_DIR="$DIST_DIR/${APP_NAME}.app"
CONTENTS_DIR="$APP_DIR/Contents"
MACOS_DIR="$CONTENTS_DIR/MacOS"
RESOURCES_DIR="$CONTENTS_DIR/Resources"
BINARY_SRC="$ROOT_DIR/target/release/pixsee"
ICON_SRC="$ROOT_DIR/assets/icons/pixsee.png"

echo "==> Building ${APP_NAME} v${VERSION} (${ARCH}) for macOS"
echo "    rustc: $(rustc --version)"

if [[ "$SKIP_BUILD" != "true" ]]; then
  (cd "$ROOT_DIR" && cargo build --release -p pixsee-app)
fi

if [[ ! -f "$BINARY_SRC" ]]; then
  echo "Error: release binary not found at $BINARY_SRC" >&2
  exit 1
fi

echo "==> Assembling $APP_DIR"
rm -rf "$APP_DIR"
mkdir -p "$MACOS_DIR" "$RESOURCES_DIR"

cp "$BINARY_SRC" "$MACOS_DIR/pixsee"
chmod +x "$MACOS_DIR/pixsee"
printf 'APPL????' > "$CONTENTS_DIR/PkgInfo"

TMP_ICON_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_ICON_DIR"' EXIT
ICONSET_DIR="$TMP_ICON_DIR/AppIcon.iconset"
mkdir -p "$ICONSET_DIR"

MASTER_PNG="$TMP_ICON_DIR/master_1024.png"
if [[ -f "$ICON_SRC" ]]; then
  sips -z 1024 1024 "$ICON_SRC" --out "$MASTER_PNG" >/dev/null
  for size in 16 32 128 256 512; do
    double=$((size * 2))
    sips -z "$size" "$size" "$MASTER_PNG" --out "$ICONSET_DIR/icon_${size}x${size}.png" >/dev/null
    sips -z "$double" "$double" "$MASTER_PNG" --out "$ICONSET_DIR/icon_${size}x${size}@2x.png" >/dev/null
  done
  iconutil -c icns "$ICONSET_DIR" -o "$RESOURCES_DIR/AppIcon.icns"
else
  echo "Warning: icon source not found at $ICON_SRC; continuing without AppIcon.icns" >&2
fi

cat > "$CONTENTS_DIR/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleExecutable</key>
    <string>pixsee</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>${BUNDLE_ID}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key>
            <string>Image</string>
            <key>CFBundleTypeRole</key>
            <string>Viewer</string>
            <key>LSHandlerRank</key>
            <string>Alternate</string>
            <key>LSItemContentTypes</key>
            <array>
                <string>public.jpeg</string>
                <string>public.png</string>
                <string>public.tiff</string>
                <string>com.compuserve.gif</string>
                <string>public.heic</string>
                <string>public.svg-image</string>
                <string>public.webp</string>
                <string>com.microsoft.bmp</string>
                <string>public.camera-raw-image</string>
                <string>public.image</string>
            </array>
            <key>CFBundleTypeExtensions</key>
            <array>
                <string>jpg</string>
                <string>jpeg</string>
                <string>png</string>
                <string>gif</string>
                <string>webp</string>
                <string>tif</string>
                <string>tiff</string>
                <string>bmp</string>
                <string>ico</string>
                <string>heic</string>
                <string>heif</string>
                <string>svg</string>
                <string>psd</string>
                <string>avif</string>
                <string>dng</string>
                <string>cr2</string>
                <string>cr3</string>
                <string>nef</string>
                <string>arw</string>
                <string>raf</string>
                <string>orf</string>
                <string>rw2</string>
            </array>
        </dict>
    </array>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.photography</string>
    <key>LSMinimumSystemVersion</key>
    <string>12.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSHumanReadableCopyright</key>
    <string>Copyright © PixSee Contributors</string>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
</dict>
</plist>
EOF

plutil -lint "$CONTENTS_DIR/Info.plist" >/dev/null

SIGN_IDENTITY="${CODESIGN_IDENTITY:--}"
echo "==> Signing $APP_DIR (identity: $SIGN_IDENTITY)"
codesign --force --deep --sign "$SIGN_IDENTITY" "$APP_DIR"
codesign --verify --deep --strict "$APP_DIR"

if [[ "$BUILD_DMG" == "true" ]]; then
  DMG_PATH="$DIST_DIR/${APP_NAME}-${VERSION}-${ARCH}.dmg"
  DMG_STAGE="$TMP_ICON_DIR/dmg-stage"
  mkdir -p "$DMG_STAGE"
  cp -R "$APP_DIR" "$DMG_STAGE/"
  ln -s /Applications "$DMG_STAGE/Applications"
  rm -f "$DMG_PATH"
  echo "==> Creating $DMG_PATH"
  hdiutil create -volname "$APP_NAME" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DMG_PATH" >/dev/null
  echo "    DMG: $DMG_PATH"
fi

if [[ "$INSTALL_TO_APPLICATIONS" == "true" ]]; then
  echo "==> Installing to /Applications/${APP_NAME}.app"
  rm -rf "/Applications/${APP_NAME}.app"
  cp -R "$APP_DIR" "/Applications/${APP_NAME}.app"
fi

APP_SIZE="$(du -sh "$APP_DIR" | awk '{print $1}')"
echo "==> Done! Built $APP_DIR ($APP_SIZE)"
