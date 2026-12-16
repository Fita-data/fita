#!/usr/bin/env bash
# The dbt export of this fita, read by the fita-dbt package: its integration
# tests run on a copy of fita-dbt, with the export written by this binary.
# Needs dbt with DuckDB (pip install -r acceptance/requirements.txt).
#
#   FITA=path/to/fita FITA_DBT=path/to/fita-dbt acceptance/dbt.sh
set -euo pipefail

fita=${FITA:-fita}
: "${FITA_DBT:?set FITA_DBT to a checkout of fita-dbt}"
fita=$(command -v "$fita")
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT

cp -R "$FITA_DBT" "$dir/fita-dbt"
rm -rf "$dir/fita-dbt/integration_tests/fita_export" "$dir/fita-dbt/.git"
cd "$dir/fita-dbt/integration_tests"
./make_fixture.sh "$fita"

cat > profiles.yml <<'YAML'
fita_dbt_integration_tests:
  target: duckdb
  outputs:
    duckdb:
      type: duckdb
      path: fita_dbt_integration_tests.duckdb
      threads: 4
YAML
dbt deps --profiles-dir .
dbt build --profiles-dir .
echo "dbt: ok"
