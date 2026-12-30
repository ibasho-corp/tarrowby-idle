#!/usr/bin/env bash
# The tests of ci-result.sh: `bash scripts/ci-result.test.sh` (needs jq).
set -euo pipefail
cd "$(dirname "$0")"

bad=0
# want <pass|fail> <NEEDS>
want() {
  local got=fail
  if NEEDS="$2" bash ci-result.sh > /dev/null 2>&1; then got=pass; fi
  if [ "$got" != "$1" ]; then
    echo "::error::ci-result.sh: want $1, got $got for $2"
    bad=1
  fi
}

want pass '{"gates":{"result":"success"},"checks":{"result":"success"}}'
want pass '{"gates":{"result":"success"},"checks":{"result":"skipped"}}'
want fail '{"gates":{"result":"success"},"checks":{"result":"failure"}}'
want fail '{"gates":{"result":"cancelled"},"checks":{"result":"success"}}'
want fail '{"gates":{"result":"cancelled"},"checks":{"result":"cancelled"}}'
want fail '{"gates":{"result":""}}'
want fail '{}'
want fail 'not JSON'

[ "$bad" = 0 ] && echo "ci-result.sh: every verdict is right"
exit "$bad"
