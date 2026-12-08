#!/usr/bin/env bash
# Surface a build log in the GitHub UI. Job logs live behind a signed URL that
# a restricted sandbox cannot fetch, but check-run annotations are readable
# through the API, so when a job fails the tail of the build log is re-emitted
# as annotations.
set -euo pipefail
log=${1:-}
[[ -s $log ]] || { printf 'No log to report\n'; exit 0; }
tail -c 4000 "$log" | python3 -c '
import sys
data = sys.stdin.read()
data = data.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")
print(f"::error title=Build log tail::{data}")
'
