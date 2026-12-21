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
TRACE_ENV_LOG="$TEST_DIR/trace-env"
PREFIX_LOG="$TEST_DIR/prefix"
TRACE_LINE='carina-wasi-http-trace method=POST uri=https://cloudcontrolapi.example.invalid/ status=400 body_out=42'
STDOUT_FILE="$TEST_DIR/helper.stdout"
AWSCC_WASM="$TEST_DIR/carina-provider-awscc.wasm"
touch "$AWSCC_WASM"

cat > "$CARINA_BIN" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$@" > "$CALL_LOG"
printf '%s\n' "${CARINA_WASI_HTTP_TRACE:-unset}" > "$TRACE_ENV_LOG"
if [ "${STUB_TRACE_FIRST:-0}" = 1 ]; then
    printf '%s\n' "$TRACE_LINE" >&2
fi
if [ -n "$STUB_OUTPUT" ]; then
    printf '%s\n' "$STUB_OUTPUT"
fi
if [ "${STUB_TRACE_FIRST:-0}" != 1 ]; then
    printf '%s\n' "$TRACE_LINE" >&2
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
        if [ -n "$STUB_OUTPUT" ]; then
            expected_output+=$'\n    '"$STUB_OUTPUT"
        fi
        expected_output+=$'\n    '"$TRACE_LINE"
    fi
    assert_equal "exit $rc output" "$expected_output" "$(<"$STDOUT_FILE")"
    assert_equal "exit $rc passed count" "$expected_passed" "$TEST_PASSED"
    assert_equal "exit $rc failed count" "$expected_failed" "$TEST_FAILED"
    assert_equal "exit $rc arguments" $'plan\n--detailed-exitcode\n.' "$(<"$CALL_LOG")"
    assert_equal "exit $rc trace enabled" 1 "$(<"$TRACE_ENV_LOG")"
    echo "PASS: plan_verify_step exit $rc"
}

# The top-level runner must be able to load the functions without suite setup.
(
    before_trap=$(trap -p EXIT)
    # shellcheck disable=SC1090
    CARINA_HELPERS_PLAN_ONLY=1 source "$HELPERS_SH"
    assert_equal 'plan-only load preserves EXIT trap' "$before_trap" "$(trap -p EXIT)"
    assert_equal 'plan-only load preserves binary' "$TEST_DIR/carina-stub" "$CARINA_BIN"
    assert_equal 'plan-only load skips suite setup' unset "${ACTIVE_WORK_DIR-unset}"
    declare -F carina_plan_detailed >/dev/null
    declare -F carina_plan_text >/dev/null
)
echo 'PASS: plan-only loading has no suite side effects'

(
    export CARINA_BIN CALL_LOG TRACE_ENV_LOG TRACE_LINE
    export _TEST_AWSCC_WASM="$AWSCC_WASM"
    unset CARINA_ACCEPT_EGRESS CARINA_ACCEPT_CREDENTIALS CARINA_TRUST_LOCAL_PROVIDER
    source "$HELPERS_SH"

    prepare_work_dir() { :; }

    # Direct calls preserve all carina statuses and the merged stream order.
    unset CARINA_WASI_HTTP_TRACE STUB_TRACE_FIRST
    export STUB_OUTPUT='fake plan line'
    for STUB_EXIT_CODE in 0 1 2; do
        export STUB_EXIT_CODE
        rc=0
        output=$(carina_plan_detailed -- .) || rc=$?
        assert_equal 'detailed plan status' "$STUB_EXIT_CODE" "$rc"
        assert_equal 'detailed plan merged output' "$STUB_OUTPUT"$'\n'"$TRACE_LINE" "$output"
        assert_equal 'detailed plan trace enabled' 1 "$(<"$TRACE_ENV_LOG")"
        assert_equal 'detailed plan trace stays scoped' unset "${CARINA_WASI_HTTP_TRACE-unset}"
        echo "PASS: carina_plan_detailed exit $rc, trace env and stdout/stderr order"
    done

    # A prefix function must receive the scoped trace env, followed by the CLI.
    # shellcheck disable=SC2329
    test_prefix() {
        assert_equal 'prefix trace enabled' 1 "${CARINA_WASI_HTTP_TRACE:-unset}"
        printf '%s\n' "$1" > "$PREFIX_LOG"
        shift
        "$@"
    }
    rc=0
    output=$(carina_plan_detailed test_prefix 'prefix argument' -- \
        --out "$TEST_DIR/saved plan.json" "$TEST_DIR/target dir") || rc=$?
    assert_equal 'prefix exit status' 2 "$rc"
    assert_equal 'prefix argument' 'prefix argument' "$(<"$PREFIX_LOG")"
    assert_equal 'extra args and directory' \
        $'plan\n--detailed-exitcode\n--out\n'"$TEST_DIR/saved plan.json"$'\n'"$TEST_DIR/target dir" "$(<"$CALL_LOG")"
    assert_equal 'prefix combined output' "$STUB_OUTPUT"$'\n'"$TRACE_LINE" "$output"
    echo 'PASS: prefix command, extra plan args and target directory with spaces'

    rc=0
    output=$(STUB_TRACE_FIRST=1 carina_plan_detailed -- .) || rc=$?
    assert_equal 'stderr-first exit status' 2 "$rc"
    assert_equal 'stderr-first output stays in order' "$TRACE_LINE"$'\n'"$STUB_OUTPUT" "$output"
    echo 'PASS: stderr-first output retains 2>&1 order'

    plan_text=$'Execution Plan:\n\n  ~ awscc.example.Resource test\n      description: '\''carina-wasi-http-trace is a value'\'
    plan_text+=$'\ntrace [awscc] an ordinary event\nPlan: 0 to add, 1 to change, 0 to destroy.'
    filtered=$(
        {
            printf '%s\n' "$TRACE_LINE"
            printf '%s\n' "$plan_text"
            printf 'trace [awscc] %s\n' "$TRACE_LINE"
            printf '    trace [awscc] read: %s\n' "$TRACE_LINE"
            printf '    %s\n' "$TRACE_LINE"
        } | carina_plan_text
    )
    assert_equal 'plan parser filters raw/prefixed/contextual/indented HTTP events only' "$plan_text" "$filtered"
    assert_equal 'trace-only text filters successfully' '' "$(printf '%s\n' "$TRACE_LINE" | carina_plan_text)"
    echo 'PASS: parser filter keeps plan text and removes raw/prefixed HTTP events'

    TEST_PASSED=3
    TEST_FAILED=5
    check_case 0 'OK' 4 5
    check_case 2 'FAIL (changes remain)' 4 6 'fake plan line'
    check_case 1 'FAIL (plan exited 1)' 4 7
)

echo "plan_verify_step: OK"
