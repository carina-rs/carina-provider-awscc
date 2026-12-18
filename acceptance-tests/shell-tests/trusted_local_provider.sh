#!/bin/bash
# Test local-provider credential and egress consent setup without invoking carina or AWS.

set -euo pipefail
unset AWS_PROFILE AWS_DEFAULT_PROFILE

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
HELPERS_FILE="$SCRIPT_DIR/../shared/_helpers.sh"
PROVIDER_ENV_FILE="$SCRIPT_DIR/../shared/_provider_env.sh"
EXPECTED_PROVIDER_VERSION=$(grep '^version = ' "$PROJECT_ROOT/Cargo.toml" | head -1 | sed 's/version = "\(.*\)"/\1/')

WORK_DIR="$(mktemp -d)"
cleanup() {
    rm -rf "$WORK_DIR"
}
trap cleanup EXIT

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

assert_equal() {
    local description="$1"
    local expected="$2"
    local actual="$3"

    if [ "$actual" != "$expected" ]; then
        fail "$description: expected '$expected', got '$actual'"
    fi
}

absolute_file_path() {
    local path="$1"
    local directory
    directory="$(cd "$(dirname "$path")" && pwd -P)"
    printf '%s/%s\n' "$directory" "${path##*/}"
}

file_mode() {
    local path="$1"
    local mode

    if mode=$(stat -f '%Lp' "$path" 2>/dev/null) && [[ "$mode" =~ ^[0-7]+$ ]]; then
        printf '%s\n' "$mode"
    else
        stat -c '%a' "$path"
    fi
}

run_helpers_case() {
    local working_dir="$1"
    local awscc_wasm="$2"
    local operator_credentials="$3"
    local operator_acceptance="$4"
    local aws_wasm="${5:-}"

    (
        cd "$working_dir"
        env \
            AWS_PROFILE="registry-account" \
            AWS_ACCESS_KEY_ID="inherited-access-key" \
            AWS_SECRET_ACCESS_KEY="inherited-secret-key" \
            AWS_SESSION_TOKEN="inherited-session-token" \
            AWS_SECURITY_TOKEN="inherited-security-token" \
            CARINA_BIN="$CARINA_STUB" \
            _TEST_AWSCC_WASM="$awscc_wasm" \
            _TEST_AWS_WASM="$aws_wasm" \
            HELPERS_FILE="$HELPERS_FILE" \
            TEST_OPERATOR_ACCEPTANCE="$operator_acceptance" \
            TEST_OPERATOR_CREDENTIALS="$operator_credentials" \
            TEST_SCRIPT_DIR="$SCRIPT_DIR" \
            /bin/bash -c '
                SCRIPT_DIR="$TEST_SCRIPT_DIR"
                unset CARINA_TRUST_LOCAL_PROVIDER CARINA_PREVIOUS_PROVIDER_WASM CARINA_PREVIOUS_AWSCC_WASM
                if [ -n "$TEST_OPERATOR_CREDENTIALS" ]; then
                    CARINA_ACCEPT_CREDENTIALS="$TEST_OPERATOR_CREDENTIALS"
                else
                    unset CARINA_ACCEPT_CREDENTIALS
                fi
                if [ -n "$TEST_OPERATOR_ACCEPTANCE" ]; then
                    CARINA_ACCEPT_EGRESS="$TEST_OPERATOR_ACCEPTANCE"
                else
                    unset CARINA_ACCEPT_EGRESS
                fi
                source "$HELPERS_FILE"
                # All shared-helper suites, including direct cleanup commands,
                # must use the same profile that they register for cleanup.
                for key in AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY AWS_SESSION_TOKEN AWS_SECURITY_TOKEN; do
                    if [ -n "${!key+x}" ]; then
                        echo "FAIL: shared helpers retained $key" >&2
                        exit 1
                    fi
                done
                [ "$AWS_PROFILE" = registry-account ] || exit 1
                [ "$(acceptance_registry_account)" = "$AWS_PROFILE" ] || exit 1
                [ -z "${CARINA_TRUST_LOCAL_PROVIDER:-}" ] || {
                    echo "current providers must not receive legacy trust grants" >&2
                    exit 1
                }
                export_local_provider_trust
                printenv CARINA_ACCEPT_CREDENTIALS
                printenv CARINA_ACCEPT_EGRESS
            '
    )
}

assert_rejected_provider_path() {
    local description="$1"
    local provider_path="$2"
    local expected_fragment="$3"
    local output=""
    local status=0

    output="$(run_helpers_case "$WORK_DIR" "$provider_path" "" "" 2>&1)" || status=$?
    if [ "$status" -eq 0 ]; then
        fail "$description unexpectedly succeeded"
    fi
    if [[ "$output" != *"$expected_fragment"* ]]; then
        fail "$description did not produce the expected error: $output"
    fi
}

mkdir -p "$WORK_DIR/bin" "$WORK_DIR/providers" "$WORK_DIR/relative"
CARINA_STUB="$WORK_DIR/bin/carina"
AWSCC_WASM="$WORK_DIR/providers/awscc.wasm"
AWS_WASM="$WORK_DIR/providers/aws.wasm"
OPERATOR_WASM="$WORK_DIR/providers/operator.wasm"
RELATIVE_WASM="$WORK_DIR/relative/awscc.wasm"
COLON_WASM="$WORK_DIR/providers/colon:awscc.wasm"
COMMA_WASM="$WORK_DIR/providers/comma,awscc.wasm"
COLON_TARGET_DIR="$WORK_DIR/provider:target"
COMMA_TARGET_DIR="$WORK_DIR/provider,target"
COLON_LINK_DIR="$WORK_DIR/colon-link"
COMMA_LINK_DIR="$WORK_DIR/comma-link"
COLON_LINK_WASM="$COLON_LINK_DIR/awscc.wasm"
COMMA_LINK_WASM="$COMMA_LINK_DIR/awscc.wasm"
INJECTION_SOURCE="$WORK_DIR/injection.crn"
mkdir -p "$COLON_TARGET_DIR" "$COMMA_TARGET_DIR"
touch "$CARINA_STUB" "$AWSCC_WASM" "$AWS_WASM" "$OPERATOR_WASM" \
    "$RELATIVE_WASM" "$COLON_WASM" "$COMMA_WASM" \
    "$COLON_TARGET_DIR/awscc.wasm" "$COMMA_TARGET_DIR/awscc.wasm"
ln -s "$COLON_TARGET_DIR" "$COLON_LINK_DIR"
ln -s "$COMMA_TARGET_DIR" "$COMMA_LINK_DIR"

cat > "$INJECTION_SOURCE" <<'CRN'
provider awscc {
  region = awscc.Region.ap_northeast_1
}

provider aws {
  region = aws.Region.ap_northeast_1
}
CRN

AWSCC_WASM_ABS="$(absolute_file_path "$AWSCC_WASM")"
AWS_WASM_ABS="$(absolute_file_path "$AWS_WASM")"
OPERATOR_WASM_ABS="$(absolute_file_path "$OPERATOR_WASM")"
RELATIVE_WASM_ABS="$(absolute_file_path "$RELATIVE_WASM")"

actual="$(run_helpers_case "$WORK_DIR" "$AWSCC_WASM" "" "")"
expected="file://$AWSCC_WASM_ABS"$'\n'"file://$AWSCC_WASM_ABS"
assert_equal "single provider access" "$expected" "$actual"

actual="$(run_helpers_case "$WORK_DIR" "$AWSCC_WASM" "" "" "$AWS_WASM")"
expected="file://$AWSCC_WASM_ABS,file://$AWS_WASM_ABS"$'\n'"file://$AWSCC_WASM_ABS,file://$AWS_WASM_ABS"
assert_equal "awscc and aws provider access" "$expected" "$actual"

actual="$(run_helpers_case "$WORK_DIR" "relative/awscc.wasm" "" "")"
expected="file://$RELATIVE_WASM_ABS"$'\n'"file://$RELATIVE_WASM_ABS"
assert_equal "relative provider path" "$expected" "$actual"

operator_credentials="file://$OPERATOR_WASM_ABS"
operator_acceptance="github.com/example/provider"
actual="$(run_helpers_case \
    "$WORK_DIR" "$AWSCC_WASM" "$operator_credentials" "$operator_acceptance")"
expected="$operator_credentials,file://$AWSCC_WASM_ABS"$'\n'\
"$operator_acceptance,file://$AWSCC_WASM_ABS"
assert_equal "operator preset values" "$expected" "$actual"

for provider_path in "$COLON_WASM" "$COLON_LINK_WASM"; do
    actual="$(run_helpers_case "$WORK_DIR" "$provider_path" "" "")"
    canonical_path="$(absolute_file_path "$provider_path")"
    expected="file://$canonical_path"$'\n'"file://$canonical_path"
    assert_equal "current provider path containing ':'" "$expected" "$actual"
done
assert_rejected_provider_path \
    "provider path containing ','" "$COMMA_WASM" \
    "ERROR: _TEST_AWSCC_WASM provider WASM path contains ',' and cannot be used in CARINA_ACCEPT_CREDENTIALS or CARINA_ACCEPT_EGRESS:"
assert_rejected_provider_path \
    "canonical symlink target containing ','" "$COMMA_LINK_WASM" \
    "ERROR: _TEST_AWSCC_WASM provider WASM path contains ',' and cannot be used in CARINA_ACCEPT_CREDENTIALS or CARINA_ACCEPT_EGRESS:"

MISSING_OUTPUT="$WORK_DIR/missing-output"
if run_helpers_case "$WORK_DIR" "missing/awscc.wasm" "" "" >"$MISSING_OUTPUT" 2>&1; then
    fail "missing provider WASM unexpectedly succeeded"
fi
if ! grep -F "ERROR: configured provider WASM does not exist (_TEST_AWSCC_WASM):" "$MISSING_OUTPUT" >/dev/null; then
    fail "missing provider WASM did not produce the expected error"
fi

INJECTED_DIR="$(env \
    PROJECT_ROOT="$PROJECT_ROOT" \
    _TEST_AWSCC_WASM="$AWSCC_WASM" \
    _TEST_AWS_WASM="$AWS_WASM" \
    PROVIDER_ENV_FILE="$PROVIDER_ENV_FILE" \
    INJECTION_SOURCE="$INJECTION_SOURCE" \
    /bin/bash -c '
        source "$PROVIDER_ENV_FILE"
        injected_dir=""
        inject_provider_source "$INJECTION_SOURCE" injected_dir
        printf "%s\n" "$injected_dir"
    ')"

AWSCC_BLOCK="$(sed -n '/^provider awscc {/,/^}/p' "$INJECTED_DIR/main.crn")"
AWS_BLOCK="$(sed -n '/^provider aws {/,/^}/p' "$INJECTED_DIR/main.crn")"
grep -F "source = \"file://$AWSCC_WASM_ABS\"" <<< "$AWSCC_BLOCK" >/dev/null || \
    fail "awscc provider source was not injected"
grep -F "version = \"$EXPECTED_PROVIDER_VERSION\"" <<< "$AWSCC_BLOCK" >/dev/null || \
    fail "awscc provider version was not injected"
grep -F "source = \"file://$AWS_WASM_ABS\"" <<< "$AWS_BLOCK" >/dev/null || \
    fail "aws provider source was not injected"
if grep -q '^  version = ' <<< "$AWS_BLOCK"; then
    fail "aws provider block received a version"
fi
if grep -F "$AWSCC_WASM_ABS" <<< "$AWS_BLOCK" >/dev/null; then
    fail "aws provider block received the awscc source"
fi
rm -rf "$INJECTED_DIR"

IN_PLACE_DIR="$WORK_DIR/in-place"
mkdir -p "$IN_PLACE_DIR"
cp "$INJECTION_SOURCE" "$IN_PLACE_DIR/main.crn"
chmod 640 "$IN_PLACE_DIR/main.crn"
MODE_BEFORE="$(file_mode "$IN_PLACE_DIR/main.crn")"
env \
    CARINA_BIN="$CARINA_STUB" \
    _TEST_AWSCC_WASM="$AWSCC_WASM" \
    _TEST_AWS_WASM="$AWS_WASM" \
    HELPERS_FILE="$HELPERS_FILE" \
    TEST_SCRIPT_DIR="$SCRIPT_DIR" \
    IN_PLACE_DIR="$IN_PLACE_DIR" \
    /bin/bash -c '
        SCRIPT_DIR="$TEST_SCRIPT_DIR"
        source "$HELPERS_FILE"
        inject_provider_source_dir "$IN_PLACE_DIR"
    '
MODE_AFTER="$(file_mode "$IN_PLACE_DIR/main.crn")"
assert_equal "in-place injection preserves mode" "$MODE_BEFORE" "$MODE_AFTER"
grep -F "source = \"file://$AWSCC_WASM_ABS\"" "$IN_PLACE_DIR/main.crn" >/dev/null || \
    fail "in-place injector did not use the shared provider filter"
grep -F "source = \"file://$AWS_WASM_ABS\"" "$IN_PLACE_DIR/main.crn" >/dev/null || \
    fail "in-place injector did not inject the aws provider source"

if env \
    CARINA_BIN="$CARINA_STUB" \
    _TEST_AWSCC_WASM="$AWSCC_WASM" \
    _TEST_AWS_WASM="$AWS_WASM" \
    HELPERS_FILE="$HELPERS_FILE" \
    TEST_SCRIPT_DIR="$SCRIPT_DIR" \
    IN_PLACE_DIR="$IN_PLACE_DIR" \
    /bin/bash -c '
        SCRIPT_DIR="$TEST_SCRIPT_DIR"
        source "$HELPERS_FILE"
        inject_provider_source_dir() { return 23; }
        carina_work_dir_initialized() { return 0; }
        prepare_work_dir "$IN_PLACE_DIR"
    '; then
    fail "prepare_work_dir did not propagate provider-injection failure"
fi

echo "trusted_local_provider: credential and egress consent OK"
