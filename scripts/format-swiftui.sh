#!/bin/sh
# Keep the native SwiftUI sources consistently formatted.
set -eu
cd "$(dirname "$0")/.."
case "${1:-}" in
  "") exec xcrun swift-format format --in-place --recursive src/macos/swiftui ;;
  --check) exec xcrun swift-format lint --strict --recursive src/macos/swiftui ;;
  *) echo "Usage: scripts/format-swiftui.sh [--check]" >&2; exit 2 ;;
esac
