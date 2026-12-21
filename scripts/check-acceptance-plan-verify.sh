#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCAN_ROOT="$(cd "${1:-$SCRIPT_DIR/../acceptance-tests}" && pwd)"
failed=0

while IFS= read -r -d '' script; do
    if ! awk -v path="${script#"$SCAN_ROOT/"}" '
        BEGIN {
            # These fixtures intentionally exercise direct CLI invocations.
            direct_plan_fixture = path == "shell-tests/account_creds.sh" ||
                path == "shell-tests/previous_release.sh" ||
                path == "shell-tests/carina_invocation_guard_test.sh"
        }
        function report(message) {
            printf "%s:%d: %s\n", FILENAME, line_number, message
            failed = 1
        }
        function mask_quotes(text,    masked, token) {
            while (match(text, /"([^"\\]|\\.)*"|\047[^\047]*\047|\\./)) {
                masked = masked substr(text, 1, RSTART - 1)
                token = substr(text, RSTART, RLENGTH)
                if (token ~ /^["\047]\$(\{CARINA_BIN\}|CARINA_BIN)["\047]$/ ||
                    token ~ /^["\047]--["\047]$/) {
                    masked = masked substr(token, 2, length(token) - 2)
                } else {
                    masked = masked "_"
                }
                text = substr(text, RSTART + RLENGTH)
            }
            return masked text
        }
        function check_line(line,    command, arguments, status_command, plan_reported, before) {
            if (path == "shared/_helpers.sh" && line ~ /^carina_plan_detailed\(\) \{$/) {
                in_plan_helper = 1
            }
            plan_reported = 0
            command = mask_quotes(line)
            while (match(command, /(^|[[:space:];|&()<>])\$(\{CARINA_BIN\}|CARINA_BIN)[[:space:]]+/)) {
                command = substr(command, RSTART + RLENGTH)
                arguments = command
                sub(/[);|&].*$/, "", arguments)
                if (arguments ~ /(^|[[:space:]<>])plan([[:space:]<>]|$)/) {
                    if (arguments !~ /(^|[[:space:]<>])--detailed-exitcode([[:space:]<>]|$)/) {
                        if (!plan_reported) {
                            report("carina plan without --detailed-exitcode (exits 0 even with changes); use plan_verify_step")
                            plan_reported = 1
                        }
                    } else {
                        if (!direct_plan_fixture && !in_plan_helper) {
                            report("detailed carina plan outside carina_plan_detailed (drops the HTTP trace); use carina_plan_detailed or plan_verify_step")
                        }
                        status_command = command
                        sub(/;.*$/, "", status_command)
                        if (status_command ~ /\|\|[[:space:]]*(true|:)([[:space:];|&()<>]|$)/) {
                            report("carina plan exit status discarded; use plan_verify_step or check the status")
                        }
                    }
                }
            }

            # Quoted command substitutions may be hidden by mask_quotes.
            if (!plan_reported &&
                line ~ /\$(\{CARINA_BIN\}|CARINA_BIN)["\047]?[[:space:]]+plan([[:space:];|&()<>]|$)/ &&
                line !~ /--detailed-exitcode/) {
                report("carina plan without --detailed-exitcode (exits 0 even with changes); use plan_verify_step")
            }

            command = mask_quotes(line)
            while (match(command, /(^|[[:space:];|&()<>])carina_plan_detailed/)) {
                before = substr(command, 1, RSTART - 1)
                command = substr(command, RSTART + RLENGTH)
                # Ignore longer names, function definitions, and function lookups.
                if (command !~ /^([[:space:]]|\)|$)/ ||
                    command ~ /^[[:space:]]*\([[:space:]]*\)/ ||
                    before ~ /(^|[;|&()])[[:space:]]*function[[:space:]]*$/ ||
                    before ~ /(^|[;|&()])[[:space:]]*(declare|typeset)[[:space:]]+-[fF][[:space:]]*$/) {
                    continue
                }
                arguments = command
                sub(/[);|&].*$/, "", arguments)
                if (arguments !~ /(^|[[:space:]<>])--([[:space:]<>]|$)/) {
                    report("carina_plan_detailed without -- argument; use [prefix...] -- [plan args...] <directory>")
                }
                status_command = command
                sub(/;.*$/, "", status_command)
                if (status_command ~ /\|\|[[:space:]]*(true|:)([[:space:];|&()<>]|$)/) {
                    report("carina_plan_detailed exit status discarded; check the status")
                }
            }

            command = line
            if (sub(/^[[:space:]]*run_step[[:space:]]+("([^"\\]|\\.)*"|\047[^\047]*\047)/, "", command)) {
                command = mask_quotes(command)
                if (command ~ /(^|[[:space:];|&()<>])plan([[:space:];|&()<>]|$)/) {
                    report("run_step cannot verify a plan; use plan_verify_step")
                }
            }
            if (line ~ /^\}[[:space:]]*$/) {
                in_plan_helper = 0
            }
        }
        /^[[:space:]]*#/ { next }
        {
            if (!continued) {
                line_number = FNR
            }
            logical_line = logical_line $0
            continued = sub(/\\$/, "", logical_line)
            if (continued) {
                next
            }

            check_line(logical_line)
            logical_line = ""
        }
        END {
            if (continued) {
                check_line(logical_line)
            }
            exit failed
        }
    ' "$script" >&2; then
        failed=1
    fi
done < <(find "$SCAN_ROOT" -name '*.sh' -print0)

if [ "$failed" -ne 0 ]; then
    echo "Use carina_plan_detailed or plan_verify_step from acceptance-tests/shared/_helpers.sh for plan-verify steps." >&2
    exit 1
fi

echo "OK: acceptance plans use carina_plan_detailed or plan_verify_step"
