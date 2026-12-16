#!/usr/bin/env bash
# Performance check: fita run on the large dataset of fita-bench (1,000,000
# records in four sources) with the starting rules. Prints seconds and peak
# memory and fails above the limits of the machine profile:
#   PERF_PROFILE=ci      150 s and 2.5 GB (GitHub ubuntu-latest, 4 cores)
#   PERF_PROFILE=laptop   60 s and 2 GB   (8 cores, the target of spec 07)
# Needs FITA (the fita binary) and FITA_BENCH (a checkout of fita-bench).
# DATASET overrides the dataset, for a quick try with small.
set -euo pipefail
export LC_ALL=C

: "${FITA:?set FITA to the fita binary}"
: "${FITA_BENCH:?set FITA_BENCH to a checkout of fita-bench}"
profile="${PERF_PROFILE:-laptop}"
dataset="${DATASET:-large}"
case "$profile" in
  ci) max_seconds=150; max_bytes=$((2500 * 1024 * 1024)) ;;
  laptop) max_seconds=60; max_bytes=$((2048 * 1024 * 1024)) ;;
  *) echo "PERF_PROFILE is ci or laptop, not $profile" >&2; exit 2 ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
FITA="$(cd "$(dirname "$FITA")" && pwd)/$(basename "$FITA")"

(cd "$FITA_BENCH" && cargo run --quiet --release -p fita-bench-gen -- \
  --dataset "$dataset" --out "$work/data") > /dev/null
"$FITA" init "$work/project" --pack es --yes --no-copy \
  --from "$work/data/erp.csv" --from "$work/data/crm.xlsx" \
  --from "$work/data/ecommerce.csv" --from "$work/data/billing.csv" > /dev/null
cp "$FITA_BENCH/projects/default/rules.yaml" "$work/project/rules/customers.yaml"

# GNU time says "Maximum resident set size (kbytes)" and the wall clock as
# [h:]m:ss.cc; BSD time on macOS says "maximum resident set size" in bytes
# and "N real".
if /usr/bin/time -v true > /dev/null 2>&1; then
  (cd "$work/project" && /usr/bin/time -v "$FITA" run customers > /dev/null 2> "$work/time.txt")
  bytes=$(awk -F: '/Maximum resident set size/ {gsub(/ /, "", $2); print $2 * 1024}' "$work/time.txt")
  seconds=$(awk '/Elapsed \(wall clock\)/ {
    n = split($NF, part, ":"); s = 0
    for (i = 1; i <= n; i++) s = s * 60 + part[i]
    printf "%.2f", s }' "$work/time.txt")
else
  (cd "$work/project" && /usr/bin/time -l "$FITA" run customers > /dev/null 2> "$work/time.txt")
  bytes=$(awk '/maximum resident set size/ {print $1}' "$work/time.txt")
  seconds=$(awk '/ real / {printf "%.2f", $1}' "$work/time.txt")
fi
mib=$(awk -v b="$bytes" 'BEGIN {printf "%.0f", b / 1048576}')

echo "perf $dataset ($profile): ${seconds} s, ${mib} MiB peak memory"
printf '{"dataset":"%s","profile":"%s","seconds":%s,"peak_memory_bytes":%s}\n' \
  "$dataset" "$profile" "$seconds" "$bytes" > "${PERF_OUT:-perf.json}"

failed=0
if awk -v s="$seconds" -v m="$max_seconds" 'BEGIN {exit !(s > m)}'; then
  echo "too slow: more than $max_seconds s" >&2
  failed=1
fi
if [ "$bytes" -gt "$max_bytes" ]; then
  echo "too much memory: more than $((max_bytes / 1048576)) MiB" >&2
  failed=1
fi
exit "$failed"
