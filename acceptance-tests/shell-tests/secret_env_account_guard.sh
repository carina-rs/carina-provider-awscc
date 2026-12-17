#!/bin/bash
# Test the decrypt_tag account guard without invoking real carina or AWS.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DECRYPT_TAG_TEST="$SCRIPT_DIR/../secret_env/tests/decrypt_tag.sh"
GUARD_ERROR="ERROR: decrypt_tag requires AWS_PROFILE=carina-test-000"

WORK_DIR="$(mktemp -d)"
cleanup() {
    rm -rf "$WORK_DIR"
}
trap cleanup EXIT

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

mkdir -p "$WORK_DIR/bin"
cat > "$WORK_DIR/bin/carina" <<'STUB'
#!/bin/bash
[ -z "${AWS_PROFILE+x}${AWS_DEFAULT_PROFILE+x}" ] || exit 80
[ "${AWS_ACCESS_KEY_ID:-}" = ASIAFAKEFAKEFAKEFAKE ] || exit 81
[ "${AWS_SECRET_ACCESS_KEY:-}" = FAKESECRETVALUE0123456789 ] || exit 81
[ "${AWS_SESSION_TOKEN:-}" = FAKESESSIONTOKEN ] || exit 81
printf '%s\n' "$*" >> "$CARINA_LOG"
exit 1
STUB
chmod +x "$WORK_DIR/bin/carina"

cat > "$WORK_DIR/bin/aws" <<'STUB'
#!/bin/bash
[ "$*" = 'configure export-credentials --profile carina-test-000 --format env' ] || exit 64
printf '%s\n' 'export AWS_ACCESS_KEY_ID=ASIAFAKEFAKEFAKEFAKE' \
    'export AWS_SECRET_ACCESS_KEY=FAKESECRETVALUE0123456789' \
    'export AWS_SESSION_TOKEN=FAKESESSIONTOKEN'
STUB
chmod +x "$WORK_DIR/bin/aws"
# Registry metadata needs a process start time; keep this test independent of ps access.
cat > "$WORK_DIR/bin/ps" <<'STUB'
#!/bin/bash
[ "$#" -eq 4 ] && [ "$1 $2 $3" = '-o lstart= -p' ] && [[ "$4" =~ ^[0-9]+$ ]] || exit 64
printf '%s\n' ' Fri Oct 30 05:00:00 2026 '
STUB
chmod +x "$WORK_DIR/bin/ps"
export PATH="$WORK_DIR/bin:$PATH"

export CARINA_BIN="$WORK_DIR/bin/carina"
export _TEST_AWSCC_WASM="$WORK_DIR/awscc.wasm"
touch "$_TEST_AWSCC_WASM"
export CARINA_ACCEPTANCE_REPO="carina-provider-awscc"
unset CARINA_PREVIOUS_PROVIDER_WASM CARINA_PREVIOUS_RELEASE
unset CARINA_TRUST_LOCAL_PROVIDER CARINA_ACCEPT_CREDENTIALS CARINA_ACCEPT_EGRESS

run_case() {
    local name="$1"
    shift

    export CARINA_ACCEPTANCE_HOME="$WORK_DIR/$name/registry"
    export CARINA_LOG="$WORK_DIR/$name/carina.log"
    mkdir -p "$CARINA_ACCEPTANCE_HOME"
    : > "$CARINA_LOG"

    CASE_STATUS=0
    CASE_OUTPUT="$(
        unset AWS_PROFILE SCRIPT_DIR
        if [ "$#" -gt 0 ]; then
            export AWS_PROFILE="$1"
        fi
        bash "$DECRYPT_TAG_TEST" 2>&1
    )" || CASE_STATUS=$?
}

assert_rejected() {
    local description="$1"

    [ "$CASE_STATUS" -ne 0 ] || fail "$description unexpectedly succeeded"
    [[ "$CASE_OUTPUT" == *"$GUARD_ERROR"* ]] || \
        fail "$description did not report the account guard: $CASE_OUTPUT"
    [ ! -s "$CARINA_LOG" ] || fail "$description invoked carina"
    if [ -n "$(find "$CARINA_ACCEPTANCE_HOME" -type d -name 'test_*' -print)" ]; then
        fail "$description created a registry entry"
    fi
}

run_case wrong-profile carina-test-007
assert_rejected "AWS_PROFILE=carina-test-007"

run_case unset-profile
assert_rejected "unset AWS_PROFILE"

run_case empty-profile ""
assert_rejected "empty AWS_PROFILE"

run_case required-profile carina-test-000
[[ "$CASE_OUTPUT" != *"$GUARD_ERROR"* ]] || \
    fail "AWS_PROFILE=carina-test-000 was rejected: $CASE_OUTPUT"
# Any carina call (init comes first) shows the test went past the guard.
[ -s "$CARINA_LOG" ] || \
    fail "AWS_PROFILE=carina-test-000 never invoked carina: $CASE_OUTPUT"

echo "PASS: secret_env_account_guard"
