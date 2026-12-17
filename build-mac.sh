#!/bin/bash
set -eu
cd "$(dirname "$0")"
export MACOSX_DEPLOYMENT_TARGET=13.0
cargo build --locked --release
app="dist/WindowScout.app"
mkdir -p "$app/Contents/MacOS"
cp Info.plist "$app/Contents/"
cp "${CARGO_TARGET_DIR:-target}/release/windowscout" "$app/Contents/MacOS/WindowScout"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
