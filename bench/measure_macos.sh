#!/usr/bin/env bash
# macOS measurements for the web app and the GPUI app.
# Does not print secrets. Run from anywhere.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
GPUI_BIN="${GPUI_BIN:-$ROOT/gpui/target/release/guitar-practice-gpui}"

echo "== distribution size =="
if [[ -x "$GPUI_BIN" ]]; then
  du -sh "$GPUI_BIN"
else
  echo "gpui binary missing. Build with: (cd $ROOT/gpui && cargo build --release)"
fi
if [[ -d "$ROOT/web/frontend/.next" ]]; then
  du -sh "$ROOT/web/frontend/.next"
else
  echo "web .next missing. Build with: (cd $ROOT/web/frontend && npm run build)"
fi

echo
echo "== lines of code =="
find "$ROOT/gpui/src" -name '*.rs' -print0 | xargs -0 wc -l | tail -1
find "$ROOT/web/backend/app" "$ROOT/web/frontend/src" "$ROOT/scripts" -name '*.py' -o -name '*.ts' -o -name '*.tsx' | xargs wc -l | tail -1

if [[ ! -x "$GPUI_BIN" ]]; then
  exit 0
fi

echo
echo "== GPUI filter (10k, song name + note) =="
"$GPUI_BIN" --bench-filter

echo
echo "== GPUI startup to first frame =="
/usr/bin/time -l "$GPUI_BIN" --bench-startup

echo
echo "== GPUI headless recording (5s). Grant microphone to this terminal if it fails. =="
sample_pid=""
"$GPUI_BIN" --bench-record-headless 5 &
sample_pid=$!
echo "pid=$sample_pid"
for _ in 1 2 3 4 5; do
  ps -p "$sample_pid" -o %cpu=,rss= || true
  sleep 1
done
wait "$sample_pid"

echo
echo "Web filter: start the API, then run bench/measure_filter.sh"
echo "Web startup: bench/measure_web_startup.sh"