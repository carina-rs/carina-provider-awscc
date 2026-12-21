#!/usr/bin/env bash
# Fixture commands must retain literal variable references.
# shellcheck disable=SC2016
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CHECKER="$SCRIPT_DIR/check-acceptance-plan-verify.sh"
TEST_DIR=$(mktemp -d)
trap 'rm -rf "$TEST_DIR"' EXIT
failures=0
detailed_plan_message='detailed carina plan outside carina_plan_detailed (drops the HTTP trace); use carina_plan_detailed or plan_verify_step'
helper_status_message='carina_plan_detailed exit status discarded; check the status'
helper_separator_message='carina_plan_detailed without -- argument; use [prefix...] -- [plan args...] <directory>'

check_case() {
    local name="$1"
    local expected_rc="$2"
    local fixture="$3"
    local expected_message="${4:-}"
    local case_dir="$TEST_DIR/$name"
    local fixture_path="$case_dir/${5:-fixture.sh}"
    local rc=0

    mkdir -p "$(dirname "$fixture_path")"
    printf '%s\n' "$fixture" > "$fixture_path"
    bash "$CHECKER" "$case_dir" > "$TEST_DIR/output" 2>&1 || rc=$?
    if [ "$rc" -eq "$expected_rc" ] &&
       { [ -z "$expected_message" ] || grep -Fq -- "$expected_message" "$TEST_DIR/output"; }; then
        echo "PASS: $name"
    else
        echo "FAIL: $name (expected exit $expected_rc, got $rc; expected message: $expected_message)" >&2
        cat "$TEST_DIR/output" >&2
        failures=$((failures + 1))
    fi
}

check_case run-step-plain-plan 1 'run_step "step2: plan-verify" "$CARINA_BIN" plan .'
check_case run-step-detailed-plan 1 'run_step "x" "$CARINA_BIN" plan --detailed-exitcode .' \
    'run_step cannot verify a plan; use plan_verify_step'
check_case captured-plain-plan 1 'out=$("$CARINA_BIN" plan . 2>&1) || true'
check_case double-quoted-command-substitution 1 'echo "$("$CARINA_BIN" plan .)"' \
    'carina plan without --detailed-exitcode'
check_case wrapped-unquoted-plan 1 'out=$(cd "$d" && with_account_creds $CARINA_BIN plan "$d" 2>&1)'
check_case cascade-run-step-plan 1 'run_step "plan step" "$STEP1" plan'
check_case global-flag-plain-plan 1 '"$CARINA_BIN" --color never plan .'
check_case later-echo-flag 1 'out=$("$CARINA_BIN" plan . 2>&1) || true; echo --detailed-exitcode'
check_case later-quoted-echo-flag 1 '"$CARINA_BIN" plan .; echo "--detailed-exitcode"'
check_case continued-plain-plan 1 'out=$("$CARINA_BIN" \
  plan . 2>&1)' 'fixture.sh:1: carina plan without --detailed-exitcode'
check_case discarded-detailed-plan 1 '"$CARINA_BIN" plan --detailed-exitcode . || true' \
    'carina plan exit status discarded; use plan_verify_step or check the status'
check_case discarded-detailed-plan-colon 1 '"$CARINA_BIN" plan --detailed-exitcode . || :' \
    'carina plan exit status discarded; use plan_verify_step or check the status'
check_case discarded-captured-detailed-plan 1 'out=$("${CARINA_BIN}" plan --detailed-exitcode . 2>&1) || true' \
    'carina plan exit status discarded; use plan_verify_step or check the status'
check_case single-quoted-run-step-plan 1 "run_step 'x' \"\$CARINA_BIN\" plan ." \
    'run_step cannot verify a plan; use plan_verify_step'
check_case continued-run-step-plan 1 'run_step "x" \
    "$CARINA_BIN" plan --detailed-exitcode .' 'fixture.sh:1: run_step cannot verify a plan'
check_case plan-verify-helper 0 'plan_verify_step "step2: plan-verify"'
check_case bare-detailed-plan 1 '"$CARINA_BIN" plan --detailed-exitcode .' "$detailed_plan_message"
check_case captured-detailed-plan 1 'output=$(cd "$w" && "$CARINA_BIN" plan --detailed-exitcode . 2>&1) || rc=$?' \
    "$detailed_plan_message"
check_case continued-captured-detailed-plan 1 'output=$(cd "$w" && with_account_creds run_with_timeout 600 "$CARINA_BIN" \
    plan --detailed-exitcode . 2>&1) || rc=$?' "fixture.sh:1: $detailed_plan_message"
check_case global-flag-detailed-plan 1 '"${CARINA_BIN}" --color never plan --detailed-exitcode .' \
    "$detailed_plan_message"
check_case manually-traced-plan 1 'CARINA_WASI_HTTP_TRACE=1 "$CARINA_BIN" plan --detailed-exitcode .' \
    "$detailed_plan_message"
check_case detailed-plan-helper 0 'carina_plan_detailed -- .'
check_case detailed-plan-prefix 0 'carina_plan_detailed run_with_timeout 600 -- .'
check_case captured-helper-plan 0 'output=$(cd "$w" && carina_plan_detailed -- .) || rc=$?'
check_case continued-captured-helper-plan 0 'output=$(cd "$w" && carina_plan_detailed \
    run_with_timeout 600 -- .) || rc=$?'
check_case helper-quoted-separator 0 'carina_plan_detailed "--" .'
check_case discarded-helper-status 1 'carina_plan_detailed -- . || true' "$helper_status_message"
check_case discarded-helper-status-colon 1 'carina_plan_detailed run_with_timeout 600 -- . || :' "$helper_status_message"
check_case discarded-captured-helper-status 1 'output=$(carina_plan_detailed -- .) || true' "$helper_status_message"
check_case discarded-captured-helper-status-colon 1 'output=$(carina_plan_detailed -- .) || :' "$helper_status_message"
check_case helper-without-separator 1 'carina_plan_detailed .' "$helper_separator_message"
check_case captured-helper-without-separator 1 'output=$(carina_plan_detailed .) || rc=$?' "$helper_separator_message"
check_case prefixed-helper-without-separator 1 'carina_plan_detailed run_with_timeout 600 .' "$helper_separator_message"
check_case helper-without-arguments 1 'carina_plan_detailed' "$helper_separator_message"
check_case captured-helper-without-arguments 1 'output=$(carina_plan_detailed) || rc=$?' "$helper_separator_message"
check_case helper-later-separator 1 'carina_plan_detailed .; echo --' "$helper_separator_message"
check_case continued-helper-without-separator 1 'output=$(carina_plan_detailed \
    run_with_timeout 600 .) || rc=$?' "fixture.sh:1: $helper_separator_message"
check_case helper-function-definition 0 'carina_plan_detailed() { :; }'
check_case helper-spaced-function-definition 0 'carina_plan_detailed () { :; }'
check_case helper-function-keyword-definition 0 'function carina_plan_detailed { :; }'
check_case helper-function-lookup 0 'declare -F carina_plan_detailed >/dev/null'
check_case quoted-helper-description 0 'echo "carina_plan_detailed . || true"'
check_case helper-name-in-awk-pattern 0 "awk '
    /^(carina_plan_detailed|carina_plan_text)\(\) \{/ { copying = 1 }
'"
check_case shared-helper-definition 0 'carina_plan_detailed() {
    local prefix=()
    prefix+=("$CARINA_BIN" plan --detailed-exitcode)
    CARINA_WASI_HTTP_TRACE=1 "${prefix[@]}" "$@" 2>&1
}' '' shared/_helpers.sh
check_case outside-helper-definition 1 'carina_plan_detailed() {
    :
}
"$CARINA_BIN" plan --detailed-exitcode .' "_helpers.sh:4: $detailed_plan_message" shared/_helpers.sh
check_case helper-in-other-path 1 'carina_plan_detailed() {
    "$CARINA_BIN" plan --detailed-exitcode .
}' "$detailed_plan_message"
check_case other-shared-helper 1 'other_helper() {
    "$CARINA_BIN" plan --detailed-exitcode .
}' "$detailed_plan_message" shared/_helpers.sh
for fixture_path in shell-tests/account_creds.sh shell-tests/previous_release.sh \
                    shell-tests/carina_invocation_guard_test.sh; do
    check_case "exempt-${fixture_path##*/}" 0 '"$CARINA_BIN" plan --detailed-exitcode .' '' "$fixture_path"
done
check_case exempt-plain-plan 1 '"$CARINA_BIN" plan .' \
    'carina plan without --detailed-exitcode' shell-tests/account_creds.sh
check_case exempt-discarded-status 1 '"$CARINA_BIN" plan --detailed-exitcode . || true' \
    'carina plan exit status discarded' shell-tests/account_creds.sh
check_case unlisted-shell-test 1 '"$CARINA_BIN" plan --detailed-exitcode .' \
    "$detailed_plan_message" shell-tests/other.sh
check_case unlisted-shared-test 1 '"$CARINA_BIN" plan --detailed-exitcode .' \
    "$detailed_plan_message" shared/tests/other.sh
check_case quoted-plan-description 0 'echo "run carina plan to see the diff"'
check_case double-quoted-plan-argument 0 '"$CARINA_BIN" apply "plan"'
check_case single-quoted-plan-argument 0 "\"\$CARINA_BIN\" apply 'plan'"
check_case run-step-apply 0 'run_step "step1: apply" "$CARINA_BIN" apply --auto-approve .'
check_case plan-in-description 0 'run_step "apply step2 (replace, then plan)" "$STEP2" apply --auto-approve'
check_case commented-plan 0 '# run_step "x" "$CARINA_BIN" plan .'

if bash "$CHECKER" "$SCRIPT_DIR/../acceptance-tests" > "$TEST_DIR/output" 2>&1; then
    echo "PASS: repository acceptance-tests"
else
    echo "FAIL: repository acceptance-tests" >&2
    cat "$TEST_DIR/output" >&2
    failures=$((failures + 1))
fi

[ "$failures" -eq 0 ]
