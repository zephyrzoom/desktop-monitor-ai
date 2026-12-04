#!/usr/bin/env bash
# 把 release 二进制打包成 macOS .app（带图标、正确的应用名与 bundle id）。
#
# 用法：scripts/bundle-macos.sh [--release|--debug]
# 产物：target/<profile>/Desktop Monitor.app
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

PROFILE="release"
CARGO_FLAGS=(--release)
if [[ "${1:-}" == "--debug" ]]; then
  PROFILE="debug"
  CARGO_FLAGS=()
fi

APP_NAME="Desktop Monitor"
BUNDLE_ID="com.desktop-monitor.app"
VERSION="$(grep -m1 '^version = ' Cargo.toml | sed 's/.*"\(.*\)".*/\1/')"
BIN="target/$PROFILE/desktop-monitor"
APP_DIR="target/$PROFILE/$APP_NAME.app"

echo "[bundle] 构建 $PROFILE 版本"
cargo build -p dm-app "${CARGO_FLAGS[@]}"

if [[ ! -f "$BIN" ]]; then
  echo "[bundle] 找不到二进制：$BIN" >&2
  exit 1
fi

echo "[bundle] 组装 $APP_DIR"
rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"

cp "$BIN" "$APP_DIR/Contents/MacOS/desktop-monitor"
chmod +x "$APP_DIR/Contents/MacOS/desktop-monitor"

# 图标沿用旧版（Tauri 那边同一套）
if [[ -f "src-tauri/icons/icon.icns" ]]; then
  cp "src-tauri/icons/icon.icns" "$APP_DIR/Contents/Resources/icon.icns"
fi

cat > "$APP_DIR/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>${BUNDLE_ID}</string>
  <key>CFBundleName</key><string>${APP_NAME}</string>
  <key>CFBundleDisplayName</key><string>${APP_NAME}</string>
  <key>CFBundleExecutable</key><string>desktop-monitor</string>
  <key>CFBundleIconFile</key><string>icon.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# 本地 ad-hoc 签名，避免首次打开被 Gatekeeper 直接拦下（正式分发仍需开发者证书）
if command -v codesign >/dev/null 2>&1; then
  codesign --force --deep --sign - "$APP_DIR" >/dev/null 2>&1 || \
    echo "[bundle] 警告：ad-hoc 签名失败，首次运行可能需要在系统设置里放行"
fi

echo "[bundle] 完成：${APP_DIR}（v${VERSION}）"
