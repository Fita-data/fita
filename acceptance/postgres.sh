#!/usr/bin/env bash
# A PostgreSQL source from the grant to the run, and the checks that fita
# only reads. Needs psql and a server where PGHOST, PGPORT, PGUSER,
# PGPASSWORD and PGDATABASE give a user that can create roles and tables.
# It loads fixtures/pg/seed.sql (5,000 made-up customers) into that database.
#
#   PGHOST=localhost PGUSER=postgres PGPASSWORD=… PGDATABASE=test \
#     FITA=path/to/fita acceptance/postgres.sh
set -euo pipefail

fita=${FITA:-fita}
: "${PGHOST:?set PGHOST}" "${PGUSER:?set PGUSER}" "${PGDATABASE:?set PGDATABASE}"
port=${PGPORT:-5432}
fixtures=$(cd "$(dirname "$0")/fixtures" && pwd)
role="fita_acceptance_$$"
password="clave-de-prueba-$$"
dir=$(mktemp -d)
cleanup() {
    psql -q -c "drop owned by $role; drop role if exists $role" > /dev/null 2>&1 || true
    rm -rf "$dir"
}
trap cleanup EXIT
cd "$dir"
admin() { psql -v ON_ERROR_STOP=1 -q "$@"; }

admin -f "$fixtures/pg/seed.sql"

# The role is made with the SQL fita prints, as the guide says.
"$fita" sources grant --engine postgres --role "$role" > grant.sql
sed "s/<set-a-password>/$password/" grant.sql > grant-with-password.sql
admin -f grant-with-password.sql

"$fita" init pg --pack es
cd pg
url="postgres://$role:$password@$PGHOST:$port/$PGDATABASE"
"$fita" sources add "$url?table=public.clientes" --yes > add.txt
cat add.txt
# shellcheck disable=SC2016 # the variable is written, not expanded
grep -q 'url: "${FITA_CLIENTES_URL}"' sources/clientes.yaml
if grep -rq "$password" sources fita.yaml domains; then
    echo "the password was written into the project" >&2
    exit 1
fi

export FITA_CLIENTES_URL="$url"
"$fita" sources test clientes
"$fita" run customers --output json > run.json
# 5,000 rows of 4,000 companies.
jq -e '.source_records == 5000 and .master_records == 4000' run.json

# A query that writes is refused when the project loads.
sed 's/^  table: .*/  query: "insert into public.clientes (id, razon_social, actualizado) values (0, $$x$$, now()) returning *"/' \
    sources/clientes.yaml > sources/escribe.yaml
sed -i.bak 's/^name: clientes$/name: escribe/' sources/escribe.yaml && rm sources/escribe.yaml.bak
if "$fita" validate 2> validate.err; then
    echo "a source with an insert was accepted" >&2
    exit 1
fi
cat validate.err
rm sources/escribe.yaml

# The role cannot write, even outside fita.
if PGUSER=$role PGPASSWORD=$password psql -q -c "insert into public.clientes (id, razon_social, actualizado) values (0, 'x', now())" 2> insert.err; then
    echo "the role of fita could write" >&2
    exit 1
fi
cat insert.err
test "$(admin -At -c 'select count(*) from public.clientes')" = 5000
echo "postgres: ok"
