#!/bin/sh
# Builds dist/Followgrid_<version>_aarch64.dmg on an Apple silicon Mac.
# APPLE_SIGNING_IDENTITY names the certificate; without it the app is signed ad hoc.
set -eu
cd "$(dirname "$0")/.."

sherpa=$(sed -n '/^name = "sherpa-onnx-sys"$/{n;s/^version = "\(.*\)"$/\1/p;}' Cargo.lock)
archive="sherpa-onnx-v$sherpa-osx-arm64-static-lib.tar.bz2"
# Update with the crate: the build refuses any other file.
checksum=c86468ad8f79b679550f0865cc1a67747f58b8cc8780623ed7d8367fd4b541a3

# Cargo must not reuse a native library that was never checked.
export CARGO_TARGET_DIR="$PWD/target/release-build"
rm -rf "$CARGO_TARGET_DIR/sherpa-onnx-prebuilt" dist
mkdir -p dist "$CARGO_TARGET_DIR/native"

curl -fsSL -o "$CARGO_TARGET_DIR/native/$archive" \
  "https://github.com/k2-fsa/sherpa-onnx/releases/download/v$sherpa/$archive"
echo "$checksum  $CARGO_TARGET_DIR/native/$archive" | shasum -a 256 -c -
export SHERPA_ONNX_ARCHIVE_DIR="$CARGO_TARGET_DIR/native"

python3 scripts/third-party-licenses.py > dist/THIRD-PARTY-LICENSES.txt

export APPLE_SIGNING_IDENTITY="${APPLE_SIGNING_IDENTITY:--}"
# CI=true skips the Finder script that lays out the disk image window.
CI=true pnpm --filter desktop tauri build --bundles app,dmg \
  --config src-tauri/tauri.release.conf.json -- --locked

app="$CARGO_TARGET_DIR/release/bundle/macos/Followgrid.app"
codesign --verify --deep --strict "$app"
codesign -d --entitlements - "$app" 2>/dev/null | grep -q com.apple.security.device.audio-input
for file in LICENSE NOTICE THIRD-PARTY-LICENSES; do test -s "$app/Contents/Resources/$file.txt"; done

cp "$CARGO_TARGET_DIR/release/bundle/dmg/"Followgrid_*_aarch64.dmg dist/
rm dist/THIRD-PARTY-LICENSES.txt
cd dist && shasum -a 256 -- *.dmg > SHA256SUMS.txt && cat SHA256SUMS.txt
