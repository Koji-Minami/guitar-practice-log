#!/usr/bin/env bash
# Time Next.js production server until the first HTTP 200. macOS.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PORT="${PORT:-3000}"
URL="http://127.0.0.1:${PORT}/"

cd "$ROOT/web/frontend"
if [[ ! -d .next ]]; then
  npm run build
fi

npx next start -p "$PORT" > /tmp/guitar-web-start.log 2>&1 &
pid=$!
cleanup() { kill "$pid" 2>/dev/null || true; }
trap cleanup EXIT

start=$(python3 -c 'import time; print(time.time())')
for _ in $(seq 1 120); do
  if curl -sf -o /dev/null "$URL"; then
    python3 -c 'import time,os; print("web_first_http_ms %.0f" % ((time.time()-float(os.environ["T0"]))*1000))' T0="$start"
    ps -p "$pid" -o rss= | awk '{printf "web_rss_kb %s\n", $1}'
    exit 0
  fi
  sleep 0.25
done
echo "web server did not respond. log: /tmp/guitar-web-start.log" >&2
exit 1