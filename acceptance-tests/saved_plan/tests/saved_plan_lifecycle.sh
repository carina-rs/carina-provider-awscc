#!/bin/bash
# Test: saved plan lifecycle against a CloudWatch Logs log group
# 1. Create, verify retention 7, check state redaction, and inspect state/plans for plaintext.
# 2. Assert an in-place update to retention 14.
# 3. Replace the log group by changing its name.
# 4. Reject a saved plan after its environment secret changes.
# 5. Reject a lineage mismatch, verify state is untouched, then restore retention 14.
# 6. Warn after state serial changes, then apply retention 30.
# 7. Destroy the log group and release its registered work directory.
# Messages below are from carina v0.19.0:
# - "the secret changed since the plan was created"
#   carina-cli/src/error.rs: SavedPlanSecretVerificationError::HashMismatch
# - "State lineage mismatch"
# - "Warning: state serial has changed since plan was created"
#   carina-cli/src/commands/apply/mod.rs: lineage and serial checks
source "$(dirname "$0")/../../shared/_helpers.sh"

install_step() {
    local crn="$1"
    cp "$SCRIPT_DIR/$crn" "$WORK_DIR/main.crn" || return 1
    prepare_work_dir "$WORK_DIR"
}

save_plan_step() {
    local description="$1"
    local plan_file="$2"
    local pattern="${3:-}"
    local output
    local rc=0

    printf "  %-50s" "$description"
    output=$("$CARINA_BIN" plan --detailed-exitcode --out "$plan_file" . 2>&1) || rc=$?
    if [ "$rc" -eq 2 ] && [ -f "$plan_file" ] &&
       { [ -z "$pattern" ] || printf '%s\n' "$output" | grep -Eq -- "$pattern"; }; then
        echo "OK"
        TEST_PASSED=$((TEST_PASSED + 1))
    else
        echo "FAIL (plan exited $rc)"
        printf '%s\n' "$output" | sed 's/^/    /'
        TEST_FAILED=$((TEST_FAILED + 1))
    fi
    return 0
}

apply_saved_plan_step() {
    local description="$1"
    local plan_file="$2"
    local pattern="${3:-}"
    local output
    local rc=0

    printf "  %-50s" "$description"
    output=$("$CARINA_BIN" apply --auto-approve "$plan_file" 2>&1) || rc=$?
    if [ "$rc" -eq 0 ] &&
       { [ -z "$pattern" ] || printf '%s\n' "$output" | grep -Fq -- "$pattern"; }; then
        echo "OK"
        TEST_PASSED=$((TEST_PASSED + 1))
    else
        echo "FAIL (apply exited $rc)"
        printf '%s\n' "$output" | sed 's/^/    /'
        TEST_FAILED=$((TEST_FAILED + 1))
    fi
    return 0
}

apply_saved_plan_rejected_step() {
    local description="$1"
    local plan_file="$2"
    local message="$3"
    local output
    local rc=0

    printf "  %-50s" "$description"
    output=$("$CARINA_BIN" apply --auto-approve "$plan_file" 2>&1) || rc=$?
    if [ "$rc" -ne 0 ] && printf '%s\n' "$output" | grep -Fq -- "$message"; then
        echo "OK"
        TEST_PASSED=$((TEST_PASSED + 1))
    else
        echo "FAIL (apply exited $rc; expected rejection)"
        printf '%s\n' "$output" | sed 's/^/    /'
        TEST_FAILED=$((TEST_FAILED + 1))
    fi
    return 0
}

restore_state_backup() {
    if ! cp "$WORK_DIR/state-backup.json" "$WORK_DIR/carina.state.json"; then
        printf "  %-50s%s\n" "assert: restore state backup" "FAIL"
        TEST_FAILED=$((TEST_FAILED + 1))
        # A failed copy may have truncated the state. Try an atomic rename,
        # and skip the remaining metadata checks even if that succeeds.
        mv "$WORK_DIR/state-backup.json" "$WORK_DIR/carina.state.json" || return 1
        return 1
    fi
    return 0
}

check_state_metadata_steps() {
    local state_file="$WORK_DIR/carina.state.json"
    local tmp_file="$WORK_DIR/state-temp.json"

    # Step 5: Preserve the real state before deliberately changing its lineage.
    if ! cp "$state_file" "$WORK_DIR/state-backup.json"; then
        printf "  %-50s%s\n" "step5: back up state" "FAIL"
        TEST_FAILED=$((TEST_FAILED + 1))
        return 0
    fi
    if ! jq '.lineage = "acceptance-recreated-state"' "$state_file" > "$tmp_file" ||
       ! mv "$tmp_file" "$state_file"; then
        printf "  %-50s%s\n" "step5: rewrite state lineage" "FAIL"
        TEST_FAILED=$((TEST_FAILED + 1))
        restore_state_backup || return 0
        return 0
    fi
    if ! cp "$state_file" "$WORK_DIR/state-edited.json"; then
        printf "  %-50s%s\n" "step5: copy edited state" "FAIL"
        TEST_FAILED=$((TEST_FAILED + 1))
        restore_state_backup || return 0
        return 0
    fi
    apply_saved_plan_rejected_step "step5: apply refuses lineage mismatch" plan4.json \
        "State lineage mismatch"
    printf "  %-50s" "assert: rejected apply left state untouched"
    if cmp -s "$WORK_DIR/state-edited.json" "$state_file"; then
        echo "OK"
        TEST_PASSED=$((TEST_PASSED + 1))
    else
        echo "FAIL"
        TEST_FAILED=$((TEST_FAILED + 1))
    fi
    restore_state_backup || return 0
    assert_state_value "assert: restored state has retention 14" \
        "$retention_query" '14' "$WORK_DIR"

    # Step 6: A serial change warns but still permits the original saved plan.
    if ! jq '.serial = .serial + 1' "$state_file" > "$tmp_file" ||
       ! mv "$tmp_file" "$state_file"; then
        printf "  %-50s%s\n" "step6: rewrite state serial" "FAIL"
        TEST_FAILED=$((TEST_FAILED + 1))
        restore_state_backup || return 0
        return 0
    fi
    apply_saved_plan_step "step6: apply warns on serial change" plan4.json \
        "Warning: state serial has changed since plan was created"
    plan_verify_step "step6: plan-verify"
    assert_state_value "assert: retention is 30" "$retention_query" '30' "$WORK_DIR"
}

retention_query='.resources[] | select(.resource_type == "logs.LogGroup") | .current.attributes.retention_in_days'
name_query='.resources[] | select(.resource_type == "logs.LogGroup") | .current.attributes.log_group_name'
identifier_query='.resources[] | select(.resource_type == "logs.LogGroup") | .current.identifier'

echo "Test: saved plan lifecycle"
echo ""

export CARINA_TEST_SAVED_PLAN_SECRET=saved-plan-secret-v1
register_acceptance_work_dir "saved_plan" "$SCRIPT_DIR/step1.crn" WORK_DIR
ACTIVE_WORK_DIR="$WORK_DIR"
cd "$WORK_DIR"
prepare_work_dir "$WORK_DIR"

# Step 1: Create from a saved plan, preserving secret handling.
save_plan_step "step1: plan --out (create)" plan1.json
apply_saved_plan_step "step1: apply saved plan" plan1.json
plan_verify_step "step1: plan-verify"
run_step "assert: public state is readable" carina_state_json "$WORK_DIR"
assert_state_value "assert: retention is 7" "$retention_query" '7' "$WORK_DIR"
assert_state_value "assert: secret tag is redacted" \
    '.resources[0].current.attributes.tags.SecretTag == {"redacted": true}' \
    'true' "$WORK_DIR"

# Read raw state on purpose: this checks bytes at rest; state show re-serializes.
printf "  %-50s" "assert: state does not contain plaintext"
set +e
LC_ALL=C grep -Fq -- "$CARINA_TEST_SAVED_PLAN_SECRET" "$WORK_DIR/carina.state.json"
case $? in
    0)
        echo "FAIL (plaintext found in state!)"
        TEST_FAILED=$((TEST_FAILED + 1))
        ;;
    1)
        echo "OK"
        TEST_PASSED=$((TEST_PASSED + 1))
        ;;
    *)
        echo "FAIL (could not inspect raw state)"
        TEST_FAILED=$((TEST_FAILED + 1))
        ;;
esac
set -e

# Step 2: Update the existing log group from a saved plan.
run_step "step2: install fixture" install_step step2.crn
save_plan_step "step2: plan --out (update)" plan2.json '^  ~ awscc\.logs\.LogGroup log_group( |$)'
apply_saved_plan_step "step2: apply saved plan" plan2.json
plan_verify_step "step2: plan-verify"
assert_state_value "assert: retention is 14" "$retention_query" '14' "$WORK_DIR"

# Step 3: A name change must replace the resource.
IDENTIFIER_BEFORE=""
if ! IDENTIFIER_BEFORE=$(carina_state_query "$WORK_DIR" "$identifier_query"); then
    printf "  %-50s%s\n" "assert: read identifier before replacement" "FAIL"
    TEST_FAILED=$((TEST_FAILED + 1))
fi
run_step "step3: install fixture" install_step step3.crn
save_plan_step "step3: plan --out (replace)" plan3.json '^  (-/\+|\+/-) awscc\.logs\.LogGroup log_group( |$)'
apply_saved_plan_step "step3: apply saved plan" plan3.json
plan_verify_step "step3: plan-verify"

printf "  %-50s" "assert: identifier changed"
if ! IDENTIFIER_AFTER=$(carina_state_query "$WORK_DIR" "$identifier_query") ||
   [ -z "$IDENTIFIER_BEFORE" ]; then
    echo "FAIL (state query failed)"
    TEST_FAILED=$((TEST_FAILED + 1))
elif [ "$IDENTIFIER_AFTER" != "$IDENTIFIER_BEFORE" ]; then
    echo "OK"
    TEST_PASSED=$((TEST_PASSED + 1))
else
    echo "FAIL (identifier did not change)"
    TEST_FAILED=$((TEST_FAILED + 1))
fi

printf "  %-50s" "assert: replacement has the new name"
if ! LOG_GROUP_NAME=$(carina_state_query "$WORK_DIR" "$name_query"); then
    echo "FAIL (state query failed)"
    TEST_FAILED=$((TEST_FAILED + 1))
elif [[ "$LOG_GROUP_NAME" == /acceptance-test/saved-plan-b ]]; then
    echo "OK"
    TEST_PASSED=$((TEST_PASSED + 1))
else
    echo "FAIL (unexpected log group name)"
    TEST_FAILED=$((TEST_FAILED + 1))
fi
assert_state_queries_equal "assert: log group name matches identifier" \
    "$name_query" 'log_group_name' "$identifier_query" 'identifier' "$WORK_DIR"

# Step 4: Reject changed secret inputs without applying the retention update.
run_step "step4: install fixture" install_step step4.crn
save_plan_step "step4: plan --out (retention 30)" plan4.json
export CARINA_TEST_SAVED_PLAN_SECRET=saved-plan-secret-v2
apply_saved_plan_rejected_step "step4: apply refuses changed secret" plan4.json \
    "the secret changed since the plan was created"
assert_state_value "assert: secret rejection kept retention 14" \
    "$retention_query" '14' "$WORK_DIR"
export CARINA_TEST_SAVED_PLAN_SECRET=saved-plan-secret-v1

printf "  %-50s" "assert: saved plans do not contain plaintext"
set +e
LC_ALL=C grep -Fq -e saved-plan-secret-v1 -e saved-plan-secret-v2 \
    plan1.json plan2.json plan3.json plan4.json
case $? in
    0)
        echo "FAIL (plaintext found in saved plans!)"
        TEST_FAILED=$((TEST_FAILED + 1))
        ;;
    1)
        echo "OK"
        TEST_PASSED=$((TEST_PASSED + 1))
        ;;
    *)
        echo "FAIL (could not inspect saved plans)"
        TEST_FAILED=$((TEST_FAILED + 1))
        ;;
esac
set -e

check_state_metadata_steps

echo "  Cleanup: destroying resources..."
"$CARINA_BIN" destroy --auto-approve . > /dev/null 2>&1 || true
"$CARINA_BIN" destroy --auto-approve . > /dev/null 2>&1 || true
release_acceptance_work_dir "$WORK_DIR" || TEST_FAILED=$((TEST_FAILED + 1))
ACTIVE_WORK_DIR=""

finish_test
