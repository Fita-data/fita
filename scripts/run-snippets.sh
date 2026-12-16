#!/usr/bin/env bash
# Runs the ```sh blocks of Markdown files, so that what the README promises
# keeps working. Each block runs with bash -eu -o pipefail in one scratch
# folder, in the order of the files. The folder starts as a copy of
# SNIPPETS_FROM (examples/excel-and-csv unless set).
#
#   FITA=target/release/fita scripts/run-snippets.sh README.md
#   SNIPPETS_FROM=examples/demo scripts/run-snippets.sh examples/demo/README.md
#
# Lines that match SNIPPETS_SKIP, an extended regular expression, are left
# out. By default those are the lines that install fita (brew, curl, cargo
# install, docker, powershell) and the ones with a postgres:// URL, which the
# acceptance tests cover.
set -euo pipefail
export LC_ALL=C NO_COLOR=1

repo=$(cd "$(dirname "$0")/.." && pwd)
fita=${FITA:-fita}
case $fita in
  */*) fita=$(cd "$(dirname "$fita")" && pwd)/$(basename "$fita") ;;
  *) fita=$(command -v "$fita") ;;
esac
bin=$(mktemp -d)
ln -s "$fita" "$bin/fita"
export PATH="$bin:$PATH"

work=$(mktemp -d)
trap 'rm -rf "$work" "$bin"' EXIT
from=${SNIPPETS_FROM:-$repo/examples/excel-and-csv}
cp -R "$from"/. "$work"/

skip=${SNIPPETS_SKIP:-'^[[:space:]]*(brew|curl|cargo install|docker|powershell)[[:space:]]|postgres://'}
blocks=0
for doc in "$@"; do
  doc=$(cd "$(dirname "$doc")" && pwd)/$(basename "$doc")
  # One file per block, with the lines that are skipped left out.
  split=$(mktemp -d)
  awk -v dir="$split" -v skip="$skip" '
    /^```sh([[:space:]].*)?$/ { n++; inside = 1; next }
    inside && /^```[[:space:]]*$/ { inside = 0; next }
    inside && $0 !~ skip { print > (dir "/" sprintf("%03d", n) ".sh") }
  ' "$doc"
  for block in "$split"/*.sh; do
    [ -e "$block" ] || continue
    blocks=$((blocks + 1))
    echo "== $(basename "$doc"), block $(basename "$block" .sh)"
    sed 's/^/$ /' "$block"
    (cd "$work" && bash -eu -o pipefail "$block" </dev/null) || {
      echo "error: a block of $doc failed" >&2
      exit 1
    }
  done
  rm -rf "$split"
done
echo "Ran $blocks block(s)"
