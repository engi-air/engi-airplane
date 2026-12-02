#!/bin/sh
# Run isolated SwiftUI fixtures through the production actor boundary. No monitor restart or install.
set -eu
cd "$(dirname "$0")/.."
if [ "${1:-}" = "--check" ]; then
  cargo test --release --offline --locked --test swiftui_frontend
else
  cargo test --release --offline --locked --test swiftui_frontend -- --show
fi
