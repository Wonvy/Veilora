#!/bin/sh
cd "$(dirname "$0")" || exit 1
command -v node >/dev/null || { echo "Node.js 24 or newer is required: https://nodejs.org"; exit 1; }
command -v cargo >/dev/null || { echo "Rust is required: https://rustup.rs"; exit 1; }
[ -d node_modules ] || npm ci || exit 1
[ -f web/dist/index.html ] || npm run build || exit 1
cargo build --release -p veilora-server || exit 1
(sleep 2; open http://localhost:5210) &
exec target/release/veilora-server
