#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCAN_ROOT="${1:-$(cd "$SCRIPT_DIR/../acceptance-tests" && pwd)}"
failed=0

while IFS= read -r -d '' script; do
    if ! awk '
        function report(message) {
            printf "%s:%d: %s\n", FILENAME, FNR, message
            failed = 1
        }
        /^[[:space:]]*#/ { next }
        {
            if ($0 ~ /\$(\{CARINA_BIN\}|CARINA_BIN)["\047]?[[:space:]]+plan([[:space:];|&()<>]|$)/ &&
                index($0, "--detailed-exitcode") == 0) {
                report("carina plan without --detailed-exitcode (exits 0 even with changes); use plan_verify_step")
            }

            command = $0
            if (sub(/^[[:space:]]*run_step[[:space:]]+"([^"\\]|\\.)*"/, "", command)) {
                gsub(/"([^"\\]|\\.)*"|\047[^\047]*\047|\\./, "_", command)
                if (command ~ /(^|[[:space:];|&()<>])plan([[:space:];|&()<>]|$)/) {
                    report("run_step cannot verify a plan; use plan_verify_step")
                }
            }
        }
        END { exit failed }
    ' "$script" >&2; then
        failed=1
    fi
done < <(find "$SCAN_ROOT" -name '*.sh' -print0)

if [ "$failed" -ne 0 ]; then
    echo "Use plan_verify_step from acceptance-tests/shared/_helpers.sh for plan-verify steps." >&2
    exit 1
fi

echo "OK: every acceptance plan uses --detailed-exitcode"
