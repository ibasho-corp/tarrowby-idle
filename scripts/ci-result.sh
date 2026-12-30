#!/usr/bin/env bash
# The verdict of a workflow's one required check (`ci-result`,
# `codeql-result`) from the results of the jobs it needs.
#
# It passes only when each of them succeeded or was skipped. A cancelled job
# fails it, also when a newer push cancelled the run: a commit that wasn't
# checked is never green, and the newer commit has a run of its own.
#
# Env: NEEDS (`toJSON(needs)`). Its tests: scripts/ci-result.test.sh.
set -euo pipefail

jq -r 'to_entries[] | "\(.key): \(.value.result)"' <<< "$NEEDS"

if jq -e 'length > 0 and all(.[]; .result == "success" or .result == "skipped")' <<< "$NEEDS" > /dev/null; then
  exit 0
fi
echo "::error::A required job failed or was cancelled. If a newer push cancelled it, the newer commit's run is the one that counts."
exit 1
