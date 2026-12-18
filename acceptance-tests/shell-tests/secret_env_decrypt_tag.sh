#!/bin/bash
# Test decrypt_tag preflight and provider injection without real carina or AWS.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DECRYPT_TAG_TEST="$SCRIPT_DIR/../secret_env/tests/decrypt_tag.sh"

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
if [ "${1:-}" = init ]; then
    cat ./*.crn > "$CARINA_LOG.crn"
    printf '%s\n' "$CARINA_ACCEPT_CREDENTIALS" "$CARINA_ACCEPT_EGRESS" >> "$CARINA_LOG.env"
fi
exit 1
STUB
chmod +x "$WORK_DIR/bin/carina"

cat > "$WORK_DIR/bin/aws" <<'STUB'
#!/bin/bash
if [ "$#" -eq 6 ] && [ "$1 $2 $3" = 'configure export-credentials --profile' ] && \
    [ "$5 $6" = '--format env' ]; then
    printf '%s\n' 'export AWS_ACCESS_KEY_ID=ASIAFAKEFAKEFAKEFAKE' \
        'export AWS_SECRET_ACCESS_KEY=FAKESECRETVALUE0123456789' \
        'export AWS_SESSION_TOKEN=FAKESESSIONTOKEN'
elif [ "$#" -ge 2 ] && [ "$1 $2" = 'kms encrypt' ]; then
    echo "kms" >> "$AWS_STUB_LOG"
    if [ -f "$AWS_KMS_STUB_FAIL" ]; then
        echo 'An error occurred (AccessDeniedException) when calling the Encrypt operation: access denied' >&2
        exit 254
    fi
    [ "${AWS_PROFILE:-}" = carina-test-003 ] || exit 65
    printf '%s\n' 'RkFLRUNJUEhFUlRFWFQ='
else
    exit 64
fi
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
export _TEST_AWS_WASM="$WORK_DIR/aws.wasm"
touch "$_TEST_AWSCC_WASM" "$_TEST_AWS_WASM"
RESOLVED_AWSCC_WASM="$(cd "$(dirname "$_TEST_AWSCC_WASM")" && pwd -P)/awscc.wasm"
RESOLVED_AWS_WASM="$(cd "$(dirname "$_TEST_AWS_WASM")" && pwd -P)/aws.wasm"
export AWS_KMS_STUB_FAIL="$WORK_DIR/kms-fail"
export CARINA_ACCEPTANCE_REPO="carina-provider-awscc"
unset CARINA_PREVIOUS_PROVIDER_WASM CARINA_PREVIOUS_RELEASE
unset CARINA_TRUST_LOCAL_PROVIDER CARINA_ACCEPT_CREDENTIALS CARINA_ACCEPT_EGRESS

run_case() {
    local name="$1"
    shift

    export CARINA_ACCEPTANCE_HOME="$WORK_DIR/$name/registry"
    export CARINA_LOG="$WORK_DIR/$name/carina.log"
    export AWS_STUB_LOG="$WORK_DIR/$name/aws.log"
    mkdir -p "$CARINA_ACCEPTANCE_HOME"
    : > "$CARINA_LOG"
    : > "$AWS_STUB_LOG"

    CASE_STATUS=0
    CASE_OUTPUT="$(
        unset AWS_PROFILE SCRIPT_DIR SIBLING_BASE
        if [ "$name" = missing-aws-wasm ]; then
            unset _TEST_AWS_WASM
            export SIBLING_BASE="$WORK_DIR/empty-siblings"
            mkdir -p "$SIBLING_BASE"
        fi
        if [ "$#" -gt 0 ]; then
            export AWS_PROFILE="$1"
        fi
        bash "$DECRYPT_TAG_TEST" 2>&1
    )" || CASE_STATUS=$?
}

assert_rejected() {
    local description="$1"

    [ "$CASE_STATUS" -ne 0 ] || fail "$description unexpectedly succeeded"
    [ ! -s "$CARINA_LOG" ] || fail "$description invoked carina"
    if [ -n "$(find "$CARINA_ACCEPTANCE_HOME" -type d -name 'test_*' -print)" ]; then
        fail "$description created a registry entry"
    fi
}

run_case unset-profile
assert_rejected "unset AWS_PROFILE"

run_case missing-aws-wasm carina-test-003
assert_rejected "missing aws provider WASM"
[[ "$CASE_OUTPUT" == *"ERROR: configured provider WASM does not exist (_TEST_AWS_WASM):"* ]] || \
    fail "missing aws provider WASM did not report the missing build: $CASE_OUTPUT"
[ ! -s "$AWS_STUB_LOG" ] || fail "missing aws provider WASM invoked kms encrypt"

touch "$AWS_KMS_STUB_FAIL"
run_case kms-failure carina-test-003
assert_rejected "KMS encryption failure"
[[ "$CASE_OUTPUT" == *"ERROR: KMS encryption failed"* ]] || \
    fail "KMS failure did not report the encryption error: $CASE_OUTPUT"
rm -f "$AWS_KMS_STUB_FAIL"

run_case kms-success carina-test-003
[ -s "$CARINA_LOG" ] || fail "KMS success never invoked carina: $CASE_OUTPUT"
grep -Fq "secret(aws.kms.decrypt('RkFLRUNJUEhFUlRFWFQ='))" "$CARINA_LOG.crn" || \
    fail "rendered fixture does not contain the runtime ciphertext"
grep -A1 '^provider aws {' "$CARINA_LOG.crn" | \
    grep -Fxq "  source = \"file://$RESOLVED_AWS_WASM\"" || \
    fail "aws provider source was not injected after its block header"
grep -A1 '^provider awscc {' "$CARINA_LOG.crn" | \
    grep -Fxq "  source = \"file://$RESOLVED_AWSCC_WASM\"" || \
    fail "awscc provider source was not injected after its block header"
[ "$(grep -Fc -- "file://$RESOLVED_AWS_WASM" "$CARINA_LOG.env")" -eq 2 ] || \
    fail "aws provider source is missing from credential or egress consent"

echo "PASS: secret_env_decrypt_tag"
