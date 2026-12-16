#!/usr/bin/env bash
# A new user's own files, with the problems real exports have, from init to
# the report. The files are in fixtures/ and every value in them is made up:
#   clientes_erp.csv   Windows-1252, ";", CRLF, NIFs with dashes, postcodes
#                      without their leading zero, a placeholder NIF
#   clientes_crm.xlsx  header in row 3, a #N/A cell, postcodes as numbers
#   ventas.csv         UTF-8 with BOM, columns in English, NIFs with ES
#
#   FITA=path/to/fita acceptance/own-data.sh
set -euo pipefail

fita=${FITA:-fita}
fixtures=$(cd "$(dirname "$0")/fixtures" && pwd)
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
cd "$dir"
start=$(date +%s)

"$fita" init mine --pack es --from "$fixtures/clientes_erp.csv" --yes
cd mine
for attribute in tax_id legal_name postcode email; do
    if ! grep -q "^  $attribute:" sources/clientes_erp.yaml; then
        echo "the suggested mapping of clientes_erp has no $attribute" >&2
        cat sources/clientes_erp.yaml >&2
        exit 1
    fi
done

"$fita" sources add "$fixtures/clientes_crm.xlsx" --yes
"$fita" sources add "$fixtures/ventas.csv" --yes
for source in clientes_erp clientes_crm ventas; do
    "$fita" sources test "$source"
done

"$fita" run customers
"$fita" diagnose customers --out report.html --json report.json
test -s report.html

# Golden records join the three sources, and the placeholder NIF is reported.
"$fita" export customers --format json --out golden.json
jq -e '[.[] | [.members[].source] | unique | length] | max == 3' golden.json
jq -e '[.findings[] | select(.code == "D_PLACEHOLDER_TAX_ID")] | length == 1' report.json

end=$(date +%s)
echo "own data took $((end - start)) s"
test $((end - start)) -lt 30
