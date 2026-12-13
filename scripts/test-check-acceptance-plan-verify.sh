#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CHECKER="$SCRIPT_DIR/check-acceptance-plan-verify.sh"
TEST_DIR=$(mktemp -d)
trap 'rm -rf "$TEST_DIR"' EXIT
failures=0

check_case() {
    local name="$1"
    local expected_rc="$2"
    local fixture="$3"
    local case_dir="$TEST_DIR/$name"
    local rc=0

    mkdir -p "$case_dir"
    printf '%s\n' "$fixture" > "$case_dir/fixture.sh"
    bash "$CHECKER" "$case_dir" > "$TEST_DIR/output" 2>&1 || rc=$?
    if [ "$rc" -eq "$expected_rc" ]; then
        echo "PASS: $name"
    else
        echo "FAIL: $name (expected exit $expected_rc, got $rc)" >&2
        cat "$TEST_DIR/output" >&2
        failures=$((failures + 1))
    fi
}

check_case run-step-plain-plan 1 'run_step "step2: plan-verify" "$CARINA_BIN" plan .'
check_case run-step-detailed-plan 1 'run_step "x" "$CARINA_BIN" plan --detailed-exitcode .'
check_case captured-plain-plan 1 'out=$("$CARINA_BIN" plan . 2>&1) || true'
check_case wrapped-unquoted-plan 1 'out=$(cd "$d" && with_account_creds $CARINA_BIN plan "$d" 2>&1)'
check_case cascade-run-step-plan 1 'run_step "plan step" "$STEP1" plan'
check_case plan-verify-helper 0 'plan_verify_step "step2: plan-verify"'
check_case captured-detailed-plan 0 'output=$(cd "$w" && "$CARINA_BIN" plan --detailed-exitcode . 2>&1) || rc=$?'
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
