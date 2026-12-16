#!/usr/bin/env sh
# A tour of rule checks and run reports, as a user sees them.
#
#   examples/rules-tour/tour.sh [path/to/fita]
#
# It creates a project in $TMPDIR/fita-rules-tour with the Spain pack and
# runs three versions of the rules. Synthetic data only.
set -u
FITA=${1:-fita}
HERE=$(cd "$(dirname "$0")" && pwd)
WORK=${TMPDIR:-/tmp}/fita-rules-tour
PROJECT=$WORK/suppliers-tour

rm -rf "$WORK"
mkdir -p "$WORK"
"$FITA" init "$PROJECT" --pack es >/dev/null || exit 1
rm "$PROJECT/domains/customers.yaml" "$PROJECT/rules/customers.yaml"
cp "$HERE/domains/suppliers.yaml" "$PROJECT/domains/"
cp "$HERE/sources/"*.yaml "$PROJECT/sources/"
mkdir -p "$PROJECT/data"
cp "$HERE/data/"*.csv "$PROJECT/data/"

# Runs fita with the arguments given, showing the command as a user types it.
show() {
    echo "\$ fita $*" | sed "s|$PROJECT|suppliers-tour|g"
    "$FITA" "$@" 2>&1 | sed "s|$PROJECT|suppliers-tour|g"
    echo
}

for step in "$HERE"/steps/*.yaml; do
    name=$(basename "$step" .yaml)
    echo "================ $name ================"
    echo
    cp "$step" "$PROJECT/rules/suppliers.yaml"
    # A step can bring its own domain file; the others use the default one.
    domain="$HERE/steps/domains/$name.yaml"
    [ -f "$domain" ] || domain="$HERE/domains/suppliers.yaml"
    cp "$domain" "$PROJECT/domains/suppliers.yaml"
    show validate --project "$PROJECT"
    if "$FITA" validate --project "$PROJECT" >/dev/null 2>&1; then
        show run suppliers --project "$PROJECT"
        show export suppliers --project "$PROJECT" --format csv
    fi
done
