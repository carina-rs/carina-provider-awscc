#!/usr/bin/env bash
# Exercise the real plan verification helper with a local stub binary.
set -euo pipefail
unset AWS_PROFILE AWS_DEFAULT_PROFILE

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
HELPERS_SH="$SCRIPT_DIR/../shared/_helpers.sh"
TEST_DIR="$(mktemp -d)"
TEST_DIR="$(cd "$TEST_DIR" && pwd -P)"
trap 'rm -rf "$TEST_DIR"' EXIT

CARINA_BIN="$TEST_DIR/carina-stub"
CALL_LOG="$TEST_DIR/arguments"
STDOUT_FILE="$TEST_DIR/helper.stdout"
AWSCC_WASM="$TEST_DIR/carina-provider-awscc.wasm"
touch "$AWSCC_WASM"

cat > "$CARINA_BIN" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$@" > "$CALL_LOG"
if [ -n "$STUB_OUTPUT" ]; then
    printf '%s\n' "$STUB_OUTPUT"
fi
exit "$STUB_EXIT_CODE"
STUB
chmod +x "$CARINA_BIN"

assert_equal() {
    local description="$1"
    local expected="$2"
    local actual="$3"

    if [ "$actual" != "$expected" ]; then
        echo "FAIL: $description: expected '$expected', got '$actual'" >&2
        exit 1
    fi
}

check_case() {
    local rc="$1"
    local expected_result="$2"
    local expected_passed="$3"
    local expected_failed="$4"
    local description="plan verify (exit $rc)"
    local expected_output

    export STUB_EXIT_CODE="$rc"
    export STUB_OUTPUT="${5:-}"
    : > "$CALL_LOG"

    # Call directly under errexit so a nonzero helper return fails the test.
    plan_verify_step "$description" > "$STDOUT_FILE"

    printf -v expected_output '  %-50s%s' "$description" "$expected_result"
    if [ "$rc" -ne 0 ]; then
        expected_output+=$'\n    '"$STUB_OUTPUT"
    fi
    assert_equal "exit $rc output" "$expected_output" "$(<"$STDOUT_FILE")"
    assert_equal "exit $rc passed count" "$expected_passed" "$TEST_PASSED"
    assert_equal "exit $rc failed count" "$expected_failed" "$TEST_FAILED"
    assert_equal "exit $rc arguments" $'plan\n--detailed-exitcode\n.' "$(<"$CALL_LOG")"
    echo "PASS: plan_verify_step exit $rc"
}

(
    export CARINA_BIN CALL_LOG
    export _TEST_AWSCC_WASM="$AWSCC_WASM"
    unset CARINA_ACCEPT_EGRESS CARINA_ACCEPT_CREDENTIALS CARINA_TRUST_LOCAL_PROVIDER
    source "$HELPERS_SH"

    prepare_work_dir() { :; }

    TEST_PASSED=3
    TEST_FAILED=5
    check_case 0 'OK' 4 5
    check_case 2 'FAIL (changes remain)' 4 6 'fake plan line'
    check_case 1 'FAIL (plan exited 1)' 4 7
)

echo "plan_verify_step: OK"
