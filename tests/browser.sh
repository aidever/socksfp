#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
port=$(python3 -c 'import socket; s=socket.socket();s.bind(("127.0.0.1",0));print(s.getsockname()[1])')
export ORIGIN="http://127.0.0.1:$port"
"${SOCKSFP_BIN:-target/debug/socksfp}" demo --port "$port" &
pid=$!
cleanup() {
    kill -TERM "$pid" 2>/dev/null || true
    wait "$pid" || true
}
trap cleanup EXIT
for _ in {1..100}; do
    if curl -fs "$ORIGIN/mode.json" >/dev/null; then break; fi
    kill -0 "$pid"
    sleep 0.1
done
curl -fsS "$ORIGIN/mode.json"
cd web && npm test
