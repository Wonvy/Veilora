#!/bin/sh
cd "$(dirname "$0")" || exit 1
command -v node >/dev/null || { echo "Node.js 24 or newer is required: https://nodejs.org"; exit 1; }
[ -d node_modules ] || npm ci || exit 1
[ -d web/dist ] || npm run build || exit 1
(sleep 3; open http://localhost:5210) &
exec node server/src/main.ts
