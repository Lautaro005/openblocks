#!/usr/bin/env bash
# Try this branch in the browser: the app (with a sample vault) and the website.
#
#   scripts/preview.sh            app at http://127.0.0.1:1440, site at http://127.0.0.1:1441
#   scripts/preview.sh --reset    start again with a fresh sample vault
#
# It never touches your own vaults or settings: everything lives in .preview/ inside this repo.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
DATA="$ROOT/.preview"
API_PORT="${OPENBLOCKS_PREVIEW_PORT:-47981}"
export OPENBLOCKS_HOME="$DATA/home"
export OPENBLOCKS_API="http://127.0.0.1:$API_PORT"

command -v node >/dev/null || { echo "Node.js is needed: https://nodejs.org"; exit 1; }
[ "${1:-}" = "--reset" ] && rm -rf "$DATA"
FRESH=0
if [ ! -d "$DATA/vault" ]; then
  FRESH=1
  mkdir -p "$DATA"
  cp -R "$ROOT/scripts/sample-vault" "$DATA/vault"
fi

PIDS=()
cleanup() { for p in "${PIDS[@]:-}"; do kill "$p" 2>/dev/null || true; done; }
trap cleanup EXIT INT TERM

# The server: the installed app's own command, or the one in this repo (needs Rust).
if command -v openblocks >/dev/null; then
  openblocks serve --port "$API_PORT" >"$DATA/server.log" 2>&1 &
else
  echo "Building the local server (the first time takes a few minutes)…"
  cargo build -q -p openblocks-core --example serve
  target/debug/examples/serve "$API_PORT" >"$DATA/server.log" 2>&1 &
fi
PIDS+=($!)
for _ in $(seq 60); do curl -fs "$OPENBLOCKS_API/api/status" >/dev/null 2>&1 && break; sleep 0.5; done
curl -fs "$OPENBLOCKS_API/api/status" >/dev/null || { echo "The server did not start:"; cat "$DATA/server.log"; exit 1; }

if [ "$FRESH" = 1 ]; then
  curl -fsS -X POST "$OPENBLOCKS_API/api/vault/open" -H 'X-OpenBlocks: 1' -H 'Content-Type: application/json' \
    -d "{\"path\":\"$DATA/vault\",\"name\":\"Estudio\",\"guide\":false}" >/dev/null
  # Show the tasks folder as a board, like someone who already uses it.
  curl -fsS -X PUT "$OPENBLOCKS_API/api/database" -H 'X-OpenBlocks: 1' -H 'Content-Type: application/json' \
    -d '{"folder":"Tareas","view":{"layout":"board"}}' >/dev/null
fi

[ -d apps/desktop/node_modules ] || (cd apps/desktop && npm ci --no-audit --no-fund)
(cd apps/desktop && exec node node_modules/vite/bin/vite.js --host 127.0.0.1) >"$DATA/ui.log" 2>&1 &
PIDS+=($!)
node scripts/serve-site.mjs 1441 >"$DATA/site.log" 2>&1 &
PIDS+=($!)
for _ in $(seq 60); do curl -fs http://127.0.0.1:1440 >/dev/null 2>&1 && break; sleep 0.5; done
curl -fs http://127.0.0.1:1440 >/dev/null || { echo "The app did not start:"; cat "$DATA/ui.log"; exit 1; }

echo
echo "  App      http://127.0.0.1:1440"
echo "  Website  http://127.0.0.1:1441"
echo
echo "  Ctrl+C stops everything."
wait
