#!/bin/bash
set -eu
cd "$(dirname "$0")"
temp=$(mktemp -d)
trap 'rm -f "$temp/tests"; rmdir "$temp"' EXIT
swiftc -swift-version 5 -D TESTING *.swift -o "$temp/tests"
"$temp/tests"
