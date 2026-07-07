#!/usr/bin/env bash
# Install FinSnap's Android launcher icon and app name into the generated project.
#
# Why this exists: Dioxus 0.7's `dx` hardcodes both the Android launcher icon and
# the app name. On every build it writes the *default* `ic_launcher` resources
# and a `strings.xml` with app_name derived from the crate ("FinsnapUi") into
# `.../android/app/app/src/main/res`, and never reads `[bundle].icon` or
# `[application].name` for Android. So no Dioxus.toml setting changes them.
#
# Workaround: drop our icons into the Gradle `debug` source set
# (`src/debug/res`). AGP merges that source set *over* `src/main` for
# `assembleDebug`, and `dx` only ever writes `src/main`, so this override
# survives rebuilds. It lives under `target/`, so re-run this after a
# `cargo clean` or after deleting `target/dx`.
#
# Usage:
#   1. Run the Android app once so dx scaffolds the project:
#        dx serve --platform android          (or ./serve.sh --platform android)
#   2. Run this script:  ./scripts/apply-android-icon.sh
#   3. Rebuild (press `r` in dx serve, or re-run the serve command).
set -euo pipefail
cd "$(dirname "$0")/.."

SRC="assets/app"
# Cargo workspace: the build dir is `target/` at the repo root (../../ from here).
PROJ="../../target/dx/finsnap-ui/debug/android/app/app/src"

if [ ! -d "$PROJ/main" ]; then
  echo "error: Android project not generated yet ($PROJ/main missing)." >&2
  echo "       Run 'dx serve --platform android' once, then re-run this script." >&2
  exit 1
fi

# AGP merges a build-type source set (src/<debug|release>/res) *over* src/main.
# dx only ever writes src/main, so populating both variant source sets makes the
# icon stick for `dx serve` (debug) and `dx bundle --release` (release) alike.
install_into() {
  local dest="$1"
  mkdir -p "$dest/drawable" "$dest/mipmap-anydpi-v26" "$dest/mipmap-xxxhdpi" "$dest/values"
  # App display name (home screen / launcher). Merges over src/main's app_name.
  cat > "$dest/values/strings.xml" <<'XML'
<?xml version="1.0" encoding="utf-8"?>
<resources>
    <string name="app_name">FinSnap</string>
</resources>
XML
  # Adaptive icon layers (API 26+): our vector background + PNG foreground.
  cp "$SRC/ic_launcher_background.xml" "$dest/drawable/ic_launcher_background.xml"
  cp "$SRC/ic_launcher.xml"            "$dest/mipmap-anydpi-v26/ic_launcher.xml"
  cp "$SRC/ic_launcher_round.xml"      "$dest/mipmap-anydpi-v26/ic_launcher_round.xml"
  # Raster icons (foreground 432px, legacy/round 192px are all xxxhdpi-sized;
  # Android downscales them for lower-density devices).
  cp "$SRC/ic_launcher_foreground.png" "$dest/mipmap-xxxhdpi/ic_launcher_foreground.png"
  cp "$SRC/ic_launcher.png"            "$dest/mipmap-xxxhdpi/ic_launcher.png"
  cp "$SRC/ic_launcher_round.png"      "$dest/mipmap-xxxhdpi/ic_launcher_round.png"
  echo "  installed launcher icons into $dest"
}

install_into "$PROJ/debug/res"
install_into "$PROJ/release/res"

echo "Done. Now rebuild the Android app so gradle bakes the icons in:"
echo "  dx serve --platform android      (or ./serve.sh --platform android)"
echo "and reinstall on the device/emulator (delete the old install first — launchers cache icons)."
