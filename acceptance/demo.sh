#!/usr/bin/env bash
# The demo from install to every export, as a new user would run it.
#
#   FITA=path/to/fita acceptance/demo.sh
set -euo pipefail

fita=${FITA:-fita}
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
cd "$dir"
start=$(date +%s)

"$fita" --version
"$fita" init demo --demo
cd demo
"$fita" validate

"$fita" run customers --output json > run.json
jq -e '.schema_version == 1 and .master_records > 0 and .ids.new == .master_records' run.json

"$fita" explain customers cus_00001 > explain.txt
grep -q 'equal(tax_id)' explain.txt

"$fita" diagnose customers --out report.html --json report.json
jq -e '.schema_version == 1' report.json
# The report works offline: no stylesheet, script or font from the network.
if grep -Eq '(src|href)="https?://[^"]+\.(css|js|woff2?)"' report.html; then
    echo "report.html loads files from the network" >&2
    exit 1
fi

"$fita" review list customers --output json | jq -e '.schema_version == 1'

for format in csv json jsonl parquet xlsx; do
    "$fita" export customers --format "$format" --out "out.$format"
    test -s "out.$format"
done
"$fita" export customers --format dbt --out dbt
for table in customers_master customers_crossref master_redirect; do
    test -f "dbt/$table.parquet"
done

# A closed pipe ends the export quietly and with success.
if ! "$fita" export customers --format csv 2> pipe.err | head -1 > /dev/null; then
    echo "export failed when its reader closed the pipe" >&2
    exit 1
fi
test ! -s pipe.err

# A second run over the same data keeps every id.
"$fita" run customers --output json | jq -e '.ids.kept == .master_records and .ids.new == 0'

end=$(date +%s)
echo "demo took $((end - start)) s"
test $((end - start)) -lt 60
