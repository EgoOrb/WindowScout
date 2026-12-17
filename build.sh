#!/bin/bash
set -eu
cd "$(dirname "$0")"
app="build/WindowScout.app"
mkdir -p "$app/Contents/MacOS"
cp Info.plist "$app/Contents/"
swiftc -swift-version 5 -target "$(uname -m)-apple-macos13.0" -O *.swift -o "$app/Contents/MacOS/WindowScout"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
