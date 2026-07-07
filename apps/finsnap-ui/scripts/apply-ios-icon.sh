#!/usr/bin/env bash
# Install FinSnap's iOS app icon into the generated .app bundle.
#
# Why this exists: like Android, Dioxus 0.7's `dx` does not wire an iOS app icon.
# It builds the `.app` with no AppIcon/Assets.car and an icon-less Info.plist, and
# never reads `[bundle].icon` for iOS — so the app shows a blank icon on the
# simulator/device. (dx's apple.rs has no actool/asset-catalog step at all.)
#
# This compiles an asset catalog from `assets/app/icon-ios-1024x1024.png` with
# `actool` (needs full Xcode), then injects the resulting `Assets.car` + fallback
# PNGs into the built `.app` and merges the `CFBundleIcons` keys into its
# Info.plist. dx rewrites the `.app` and Info.plist on every build, so re-run this
# after each `dx serve/build --platform ios`.
#
# Usage:
#   1. Build once:            dx serve --platform ios      (or ./serve.sh --platform ios)
#   2. Apply the icon:        ./scripts/apply-ios-icon.sh
#      (for a device build:   ./scripts/apply-ios-icon.sh iphoneos)
#   3. In the simulator, delete the existing (icon-less) install and reinstall —
#      iOS caches home-screen icons, so an in-place reinstall may keep the blank one.
set -euo pipefail
cd "$(dirname "$0")/.."

SRC_ICON="assets/app/icon-ios-1024x1024.png"
IOS_DIR="../../target/dx/finsnap-ui/debug/ios"       # cargo workspace: target/ is at repo root
PLATFORM="${1:-iphonesimulator}"                     # pass 'iphoneos' for device builds

[ -f "$SRC_ICON" ] || { echo "error: $SRC_ICON not found." >&2; exit 1; }
command -v xcrun >/dev/null || { echo "error: xcrun/Xcode not found." >&2; exit 1; }

APP=$(find "$IOS_DIR" -maxdepth 1 -name '*.app' -type d 2>/dev/null | head -1)
[ -n "$APP" ] || {
  echo "error: no .app found in $IOS_DIR." >&2
  echo "       Run 'dx serve --platform ios' once, then re-run this script." >&2
  exit 1
}

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

# Build a minimal asset catalog: one 1024px universal icon; actool downsamples
# every runtime size (60x60@2x/@3x, 76x76@2x~ipad, …) from it.
mkdir -p "$TMP/AppIcon.xcassets/AppIcon.appiconset" "$TMP/out"
cp "$SRC_ICON" "$TMP/AppIcon.xcassets/AppIcon.appiconset/icon-1024.png"
printf '{ "info": { "author": "xcode", "version": 1 } }\n' > "$TMP/AppIcon.xcassets/Contents.json"
cat > "$TMP/AppIcon.xcassets/AppIcon.appiconset/Contents.json" <<'JSON'
{
  "images": [
    { "idiom": "universal", "platform": "ios", "size": "1024x1024", "filename": "icon-1024.png" }
  ],
  "info": { "author": "xcode", "version": 1 }
}
JSON

xcrun actool "$TMP/AppIcon.xcassets" \
  --compile "$TMP/out" \
  --platform "$PLATFORM" \
  --minimum-deployment-target 13.0 \
  --app-icon AppIcon \
  --output-partial-info-plist "$TMP/partial.plist" \
  --output-format human-readable-text >/dev/null

# Inject the compiled icon assets into the app bundle root, then merge the
# CFBundleIcons keys actool emitted into the app's Info.plist.
cp "$TMP/out/Assets.car" "$APP/Assets.car"
cp "$TMP/out/"AppIcon*.png "$APP/" 2>/dev/null || true
/usr/libexec/PlistBuddy -c "Merge $TMP/partial.plist" "$APP/Info.plist" >/dev/null

# Home-screen name. dx derives it from the crate ("FinsnapUi"); set it to FinSnap.
/usr/libexec/PlistBuddy -c "Set :CFBundleDisplayName FinSnap" "$APP/Info.plist" >/dev/null 2>&1 \
  || /usr/libexec/PlistBuddy -c "Add :CFBundleDisplayName string FinSnap" "$APP/Info.plist" >/dev/null
/usr/libexec/PlistBuddy -c "Set :CFBundleName FinSnap" "$APP/Info.plist" >/dev/null 2>&1 || true

echo "Installed iOS app icon + name into $APP"

# If a simulator is booted, reinstall the patched .app so the icon actually
# reaches the home screen (dx already installed the icon-less build). We
# uninstall first because iOS caches the home-screen icon for an existing id.
if [ "$PLATFORM" = "iphonesimulator" ] && xcrun simctl list devices booted 2>/dev/null | grep -q Booted; then
  BUNDLE_ID=$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$APP/Info.plist" 2>/dev/null || true)
  [ -n "$BUNDLE_ID" ] && xcrun simctl uninstall booted "$BUNDLE_ID" >/dev/null 2>&1 || true
  xcrun simctl install booted "$APP"
  echo "Reinstalled on the booted simulator${BUNDLE_ID:+ ($BUNDLE_ID)}. Check the home screen."
else
  echo "For a device build, reinstall the app manually (icons are cached)."
fi
