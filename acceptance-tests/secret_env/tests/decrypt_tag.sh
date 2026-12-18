#!/bin/bash
# Test: secret(aws.kms.decrypt(...)) on an awscc resource — plaintext never reaches output or state
# Needs the aws provider WASM (_TEST_AWS_WASM, default: sibling carina-provider-aws release build)
# and a pool account with the alias/carina-test KMS key in ap-northeast-1.
source "$(dirname "$0")/../../shared/_helpers.sh"

acceptance_registry_account > /dev/null
# Resolve the aws WASM before KMS and registration so a missing build leaves no registry entry.
ensure_aws_wasm || exit 1

echo "Test: secret(aws.kms.decrypt(...)) with KMS"
echo ""

REGION="ap-northeast-1"
SUFFIX="$(uuidgen | tr -d - | tr 'A-Z' 'a-z' | head -c 8)"
PLAINTEXT="carina-decrypt-tag-${SUFFIX}"
TEMP_DIR=$(mktemp -d)

cleanup_test() {
    local exit_status=$?
    local log

    cleanup > "$TEMP_DIR/cleanup.log" 2>&1 || true
    if [ "$exit_status" -ne 0 ] || [ "$TEST_FAILED" -gt 0 ]; then
        for log in "$TEMP_DIR"/*.log; do
            [ -f "$log" ] || continue
            printf '\n--- %s ---\n' "$(basename "$log")"
            sed "s/$PLAINTEXT/<plaintext>/g" "$log"
        done
    fi
    rm -rf "$TEMP_DIR"
    return "$exit_status"
}
trap cleanup_test EXIT

# AWS CLI v2 treats a bare --plaintext as base64; fileb:// supplies raw bytes.
printf '%s' "$PLAINTEXT" > "$TEMP_DIR/plaintext"
if ! CIPHERTEXT=$(with_account_profile "$AWS_PROFILE" aws kms encrypt --region "$REGION" \
    --key-id alias/carina-test --plaintext "fileb://$TEMP_DIR/plaintext" \
    --query CiphertextBlob --output text 2>/dev/null) || \
    [ -z "$CIPHERTEXT" ] || [ "$CIPHERTEXT" = "None" ]; then
    echo "ERROR: KMS encryption failed. decrypt_tag needs a pool account with the alias/carina-test key in $REGION (carina-test-000 has it). Select it with AWS_PROFILE." >&2
    exit 1
fi
rm -f "$TEMP_DIR/plaintext"
export CIPHERTEXT
envsubst '${CIPHERTEXT}' < "$SCRIPT_DIR/decrypt_tag.crn" > "$TEMP_DIR/main.crn"

register_acceptance_work_dir "secret_env/decrypt_tag.crn" "$TEMP_DIR/main.crn" WORK_DIR
ACTIVE_WORK_DIR="$WORK_DIR"
cd "$WORK_DIR"

capture_output() {
    local output_file="$1"
    shift
    "$@" > "$output_file" 2>&1
}

assert_no_plaintext() {
    local description="$1"
    local file="$2"
    local rc=0

    printf "  %-50s" "$description"
    LC_ALL=C grep -Fq -- "$PLAINTEXT" "$file" 2>/dev/null || rc=$?
    case "$rc" in
        0)
            echo "FAIL (plaintext found)"
            TEST_FAILED=$((TEST_FAILED + 1))
            ;;
        1)
            echo "OK"
            TEST_PASSED=$((TEST_PASSED + 1))
            ;;
        *)
            echo "FAIL (could not inspect file)"
            TEST_FAILED=$((TEST_FAILED + 1))
            ;;
    esac
}

run_step "step1: apply" capture_output "$TEMP_DIR/apply.log" "$CARINA_BIN" apply --auto-approve .
plan_verify_step "step2: plan-verify" > "$TEMP_DIR/plan-verify.log"
sed "s/$PLAINTEXT/<plaintext>/g" "$TEMP_DIR/plan-verify.log"
assert_no_plaintext "assert: plan-verify output excludes plaintext" "$TEMP_DIR/plan-verify.log"

assert_state_resource_count "assert: 1 resource created" "1" "$WORK_DIR"
assert_no_plaintext "assert: apply output excludes plaintext" "$TEMP_DIR/apply.log"

# Read raw state on purpose: this checks bytes at rest; state show re-serializes.
assert_no_plaintext "assert: raw state excludes plaintext" "$WORK_DIR/carina.state.json"

# Public state must expose only the schema-v1 redaction marker.
assert_state_value "assert: decrypted tag is redacted" \
    '.resources[0].current.attributes.tags.DecryptedTag == {"redacted": true}' \
    'true' "$WORK_DIR"

# Verify the actual AWS resource has the decrypted value
# (plan idempotency confirms the value was sent correctly)
plan_verify_step "step3: plan still idempotent" > "$TEMP_DIR/plan-verify-again.log"
sed "s/$PLAINTEXT/<plaintext>/g" "$TEMP_DIR/plan-verify-again.log"
assert_no_plaintext "assert: second plan-verify output excludes plaintext" "$TEMP_DIR/plan-verify-again.log"

run_step "step4: destroy" capture_output "$TEMP_DIR/destroy.log" "$CARINA_BIN" destroy --auto-approve .
assert_no_plaintext "assert: destroy output excludes plaintext" "$TEMP_DIR/destroy.log"

if release_acceptance_work_dir "$WORK_DIR"; then
    ACTIVE_WORK_DIR=""
else
    TEST_FAILED=$((TEST_FAILED + 1))
fi

finish_test
