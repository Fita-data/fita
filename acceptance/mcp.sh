#!/usr/bin/env bash
# The MCP server over stdio on the demo: the handshake, the nine tools, a
# search by tax id, a record, an explanation, and personal values masked.
#
#   FITA=path/to/fita acceptance/mcp.sh
set -euo pipefail

fita=${FITA:-fita}
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
cd "$dir"

"$fita" --quiet init demo --demo
(cd demo && "$fita" --quiet run customers)

# cus_00019 is ALUMINIOS MONTANETA SLU, in billing and crm, with an email.
call() {
    printf '{"jsonrpc":"2.0","id":%s,"method":"tools/call","params":{"name":"%s","arguments":%s}}\n' "$1" "$2" "$3"
}
{
    echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"acceptance","version":"0"}}}'
    echo '{"jsonrpc":"2.0","method":"notifications/initialized"}'
    echo '{"jsonrpc":"2.0","id":2,"method":"tools/list"}'
    call 3 search_records '{"domain":"customers","query":"B00007666"}'
    call 4 get_record '{"domain":"customers","master_id":"cus_00019"}'
    call 5 explain '{"domain":"customers","master_id":"cus_00019"}'
} > requests.jsonl
"$fita" mcp --project demo < requests.jsonl > responses.jsonl

answer() { jq -c "select(.id == $1)" responses.jsonl; }

answer 1 | jq -e '.result.serverInfo.name and .result.capabilities.tools'
answer 2 | jq -e '[.result.tools[].name] | sort == ["check_tax_id","explain","find_by_source_id","get_record","get_source_ids","list_domains","list_review_items","search_records","stats"]'
answer 3 | jq -e '.result.isError != true and (.result.structuredContent | tostring | contains("cus_00019"))'
answer 4 | jq -e '.result.isError != true and (.result.structuredContent | tostring | contains("ALUMINIOS MONTANETA"))'
answer 5 | jq -e '.result.isError != true and (.result.structuredContent | tostring | contains("same_tax_id"))'

# The demo emails are personal: never shown, only masked.
if grep -q 'administracion@montaneta18.example' responses.jsonl; then
    echo "an email was sent unmasked" >&2
    exit 1
fi
grep -q '\*\*\*@' <<< "$(answer 4)"
echo "mcp: ok"
