#!/usr/bin/env bash
set -euo pipefail
BASE_URL="${BASE_URL:-http://127.0.0.1:8000/api/practices}"
N="${N:-20}"
QUERY="${QUERY:-song_name=Black&note=metronome&limit=500}"

echo "Measuring ${N} requests to ${BASE_URL}?${QUERY}"
for _ in $(seq 1 "$N"); do
  curl -s -o /dev/null -w "%{time_total}\n" "${BASE_URL}?${QUERY}"
done | sort -n | awk '
  { a[NR]=$1; sum+=$1 }
  END {
    if (NR==0) exit 1
    p50=a[int((NR+1)/2)]
    p95=a[int(NR*0.95)]
    printf "samples=%d median=%.3fs p95=%.3fs mean=%.3fs\n", NR, p50, p95, sum/NR
  }'