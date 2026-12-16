#!/usr/bin/env bash
# The exports of the demo are the same byte for byte with one thread or
# many, and on every system. Writes their hashes to the file given (or
# hashes.txt), for CI to compare the hashes of each system.
#
#   FITA=path/to/fita acceptance/determinism.sh [hashes.txt]
set -euo pipefail

fita=${FITA:-fita}
out=$(cd "$(dirname "${1:-hashes.txt}")" && pwd)/$(basename "${1:-hashes.txt}")
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
cd "$dir"

hash() {
    if command -v sha256sum > /dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi
}

# CSV, JSON and JSON Lines hold no run dates, so they can be compared.
exports() {
    for format in csv json jsonl; do
        "$fita" --quiet export customers --format "$format" --out "$1.$format"
    done
}

"$fita" --quiet init demo --demo
cd demo
"$fita" --quiet run customers --threads 1
exports one
rm -rf .fita
"$fita" --quiet run customers
exports many

for format in csv json jsonl; do
    if ! cmp -s "one.$format" "many.$format"; then
        echo "the $format export changes with the number of threads" >&2
        diff "one.$format" "many.$format" >&2 || true
        exit 1
    fi
done
hash many.csv many.json many.jsonl | sed 's/many\./customers./' > "$out"
cat "$out"
