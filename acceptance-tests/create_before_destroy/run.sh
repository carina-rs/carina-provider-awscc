#!/bin/bash
# Multi-step acceptance tests for create_before_destroy
#
# Usage:
#   env AWS_PROFILE="<profile>" ./run.sh [filter]
#
# AWS authentication:
#   The Carina host resolves and refreshes the selected AWS_PROFILE credentials.
#   It never starts an interactive login. If an SSO session has expired, run
#   `aws sso login --profile <profile>`.
#
# Tests:
#   iam_role                      - Replacement with a fresh role_name_prefix name
#   ec2_vpc                       - Replacement succeeds for name-free Coexisting resource
#   ec2_transit_gateway_attachment - Replacement succeeds for Coexisting TGW/VPC pair change
#
# The ec2_vpc and ec2_transit_gateway_attachment cases cover the name-free CBD
# semantics implemented for carina-rs/carina#3667. ec2.Vpc replacements can
# coexist directly. ec2.TransitGatewayAttachment replacements change the
# (transit gateway, VPC) pair, and AWS allows a VPC to have multiple transit
# gateway attachments during create_before_destroy.
#
# Filter (optional): substring to match test names (e.g. "iam_role", "ec2_vpc", "ec2_transit")

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"
FILTER="${1:-}"

source "$SCRIPT_DIR/../shared/_helpers.sh"

TOTAL_PASSED=0
TOTAL_FAILED=0

# Run with the selected profile, letting the host resolve and refresh credentials.
with_account_creds() {
    local account="${AWS_PROFILE:-}"
    if [ -z "$account" ]; then
        echo "ERROR: AWS_PROFILE is not set; cannot resolve credentials" >&2
        return 1
    fi
    (
        # Inherited static keys must not override the selected account profile.
        unset AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY AWS_SESSION_TOKEN AWS_SECURITY_TOKEN
        AWS_PROFILE="$account" "$@"
    )
}

# Track active work dir for signal cleanup
ACTIVE_WORK_DIR=""

signal_cleanup() {
    if [ -n "$ACTIVE_WORK_DIR" ] && [ -d "$ACTIVE_WORK_DIR" ]; then
        set +e
        echo ""
        echo "Interrupted. Cleaning up resources..."
        (cd "$ACTIVE_WORK_DIR" && with_account_creds "$CARINA_BIN" destroy --auto-approve . 2>&1)
        (cd "$ACTIVE_WORK_DIR" && with_account_creds "$CARINA_BIN" destroy --auto-approve . 2>&1)
        echo "Registry entry retained after interruption: $ACTIVE_WORK_DIR"
        ACTIVE_WORK_DIR=""
    fi
    exit 1
}

trap signal_cleanup INT TERM

run_step() {
    local work_dir="$1"
    local description="$2"
    local command="$3"
    local extra_args="${4:-}"

    printf "  %-55s " "$description"

    local output
    if output=$(cd "$work_dir" && with_account_creds "$CARINA_BIN" $command $extra_args . 2>&1); then
        echo "OK"
        TOTAL_PASSED=$((TOTAL_PASSED + 1))
        return 0
    else
        echo "FAIL"
        echo "  ERROR: $output"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi
}

# Assert that two identifier sets match the expected relationship
# Args: description ids_after_step1 ids_after_step2 expected("equal"|"different")
#
# For "different" mode, uses set-based comparison (comm -3) to check if at least
# one identifier differs between the two sets. This handles the case where most
# resources keep the same identifiers but only the replaced resource changes.
assert_identifiers() {
    local description="$1"
    local ids1="$2"
    local ids2="$3"
    local expected="$4"

    printf "  %-55s " "$description"

    if [ "$expected" = "equal" ]; then
        if [ "$ids1" = "$ids2" ]; then
            echo "OK"
            TOTAL_PASSED=$((TOTAL_PASSED + 1))
            return 0
        else
            echo "FAIL"
            echo "  ERROR: Identifiers changed (expected same):"
            echo "    before: $ids1"
            echo "    after:  $ids2"
            TOTAL_FAILED=$((TOTAL_FAILED + 1))
            return 1
        fi
    else
        # Use comm -3 to find lines unique to either set (symmetric difference).
        # If there are any unique lines, at least one identifier changed.
        local diff_lines
        diff_lines=$(comm -3 <(echo "$ids1") <(echo "$ids2"))
        if [ -n "$diff_lines" ]; then
            echo "OK"
            TOTAL_PASSED=$((TOTAL_PASSED + 1))
            return 0
        else
            echo "FAIL"
            echo "  ERROR: Identifiers unchanged (expected at least one to differ): $ids1"
            TOTAL_FAILED=$((TOTAL_FAILED + 1))
            return 1
        fi
    fi
}

run_plan_expect_replace() {
    local work_dir="$1"
    local description="$2"

    printf "  %-55s " "$description"

    local output
    local rc=0
    output=$(cd "$work_dir" && with_account_creds "$CARINA_BIN" plan --detailed-exitcode . 2>&1) || rc=$?

    if [ $rc -ne 2 ]; then
        echo "FAIL"
        echo "  ERROR: expected replacement plan with exit code 2, got $rc:"
        echo "  $output"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi

    if ! grep -Eq "must be replaced|[1-9][0-9]* to replace" <<< "$output"; then
        echo "FAIL"
        echo "  ERROR: plan exited with changes but did not show a replacement:"
        echo "  $output"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi

    echo "OK"
    TOTAL_PASSED=$((TOTAL_PASSED + 1))
    return 0
}

# Assert exactly one role has a prefix-generated name and save it for comparison.
# Args: work_dir description result_variable [previous_name]
assert_iam_role_state() {
    local work_dir="$1"
    local description="$2"
    local result_variable="$3"
    local previous_name="${4:-}"

    printf "  %-55s " "$description"

    local json
    if ! json=$(carina_state_json "$work_dir"); then
        echo "FAIL"
        echo "  ERROR: carina state show --json failed"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi

    local role_name
    if ! role_name=$(jq -er --arg previous "$previous_name" '
        [.resources[] | select(.resource_type == "iam.Role")] as $roles
        | $roles[0].current.attributes.role_name as $name
        | if (($roles | length) == 1
            and ($name | type) == "string"
            and ($name | test("\\Acarina-acc-test-cbd-role-[0-9a-f]{8}\\z"))
            and $name != $previous) then
            $name
          else
            error("expected exactly one IAM role with a fresh prefix-generated name")
          end
    ' <<< "$json"); then
        echo "FAIL"
        echo "  ERROR: expected exactly one IAM role named carina-acc-test-cbd-role- plus 8 lowercase hex chars"
        if [ -n "$previous_name" ]; then
            echo "  ERROR: replacement name must differ from step 1: $previous_name"
        fi
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi

    printf -v "$result_variable" '%s' "$role_name"
    echo "OK"
    TOTAL_PASSED=$((TOTAL_PASSED + 1))
}

assert_ec2_vpc_state() {
    local work_dir="$1"
    local description="$2"
    local expected_cidr="$3"

    printf "  %-55s " "$description"

    local json
    if ! json=$(carina_state_json "$work_dir"); then
        echo "FAIL"
        echo "  ERROR: carina state show --json failed"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi

    local summary
    if ! summary=$(jq -r --arg cidr "$expected_cidr" '
        [.resources[] | select(.resource_type == "ec2.Vpc")] as $vpcs
        | if (($vpcs | length) == 1 and $vpcs[0].current.attributes.cidr_block == $cidr) then
            "ok"
          else
            "count=\($vpcs | length) cidrs=\($vpcs | map(.current.attributes.cidr_block // "<missing>") | join(","))"
          end
    ' <<< "$json"); then
        echo "FAIL"
        echo "  ERROR: could not inspect state"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi

    if [ "$summary" = "ok" ]; then
        echo "OK"
        TOTAL_PASSED=$((TOTAL_PASSED + 1))
        return 0
    fi

    echo "FAIL"
    echo "  ERROR: expected exactly 1 ec2.Vpc with cidr_block=$expected_cidr, got $summary"
    TOTAL_FAILED=$((TOTAL_FAILED + 1))
    return 1
}

run_plan_verify() {
    local work_dir="$1"
    local description="$2"

    printf "  %-55s " "$description"

    local output
    local rc
    output=$(cd "$work_dir" && with_account_creds "$CARINA_BIN" plan --detailed-exitcode . 2>&1) || rc=$?
    rc=${rc:-0}

    if [ $rc -eq 2 ]; then
        echo "FAIL"
        echo "  ERROR: Post-apply plan detected changes (not idempotent):"
        echo "  $output"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    elif [ $rc -ne 0 ]; then
        echo "FAIL"
        echo "  ERROR: $output"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi

    echo "OK"
    TOTAL_PASSED=$((TOTAL_PASSED + 1))
    return 0
}

# destroy_work_dir: destroy resources in work_dir, retrying to handle dependencies
# Returns 0 if at least one destroy succeeded, 1 if ALL failed
# (Named distinctly from `cleanup` so the EXIT trap in _helpers.sh keeps using
# its own cleanup() — overriding it would call this with no args at exit and
# emit "No .crn files found in .".)
destroy_work_dir() {
    local work_dir="$1"
    local any_success=false

    # Disable set -e to ensure all destroy attempts run
    set +e
    echo "  Cleanup: destroying resources..."
    if (cd "$work_dir" && with_account_creds "$CARINA_BIN" destroy --auto-approve . 2>&1); then
        any_success=true
    fi
    # Retry: resources may have dependencies that prevent deletion on first pass
    if (cd "$work_dir" && with_account_creds "$CARINA_BIN" destroy --auto-approve . 2>&1); then
        any_success=true
    fi
    set -e

    if [ "$any_success" = false ]; then
        return 1
    fi
    release_acceptance_work_dir "$work_dir"
}

# Swap the active .crn into work_dir/main.crn (with provider source injected).
# Args: source_crn target_work_dir
swap_crn() {
    local src="$1"
    local target="$2"
    local injected_dir
    inject_provider_source "$src" injected_dir || return 1
    if ! cp "$injected_dir/main.crn" "$target/main.crn"; then
        rm -rf "$injected_dir"
        return 1
    fi
    rm -rf "$injected_dir"
}

# Run a single multi-step test
# Args: test_name step1_crn step2_crn description
run_test() {
    local test_name="$1"
    local step1="$2"
    local step2="$3"
    local desc="$4"

    # Apply filter
    if [ -n "$FILTER" ] && [[ "$test_name" != *"$FILTER"* ]]; then
        return 0
    fi

    local work_dir
    local injected_dir
    if ! inject_provider_source "$step1" injected_dir; then
        printf "  %-55s %s\n" "step1: inject provider source ($test_name)" "FAIL"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi
    if ! register_acceptance_work_dir \
        "create_before_destroy/$test_name" "$injected_dir/main.crn" work_dir; then
        rm -rf "$injected_dir"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi
    rm -rf "$injected_dir"

    # Register for signal cleanup
    ACTIVE_WORK_DIR="$work_dir"

    echo "$desc"
    echo ""

    # Initialize the registered step1 configuration.
    if ! (cd "$work_dir" && with_account_creds "$CARINA_BIN" init . >/dev/null 2>&1); then
        echo "  step1: init                                             FAIL"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        release_acceptance_work_dir "$work_dir" || true
        ACTIVE_WORK_DIR=""
        return 1
    fi

    # Step 1: Apply initial config
    if ! run_step "$work_dir" "step1: apply initial" "apply" "--auto-approve"; then
        cleanup_registered_work_dir "$work_dir" destroy_work_dir || true
        return 1
    fi

    # Step 1b: Plan-verify initial state
    if ! run_plan_verify "$work_dir" "step1: plan-verify initial"; then
        cleanup_registered_work_dir "$work_dir" destroy_work_dir || true
        return 1
    fi

    # Capture identifiers after step 1
    local ids_after_step1
    if ! ids_after_step1=$(carina_state_identifiers "$work_dir"); then
        handle_identifier_read_failure "after step 1" "$work_dir"
        return 1
    fi

    local role_name_after_step1
    if [ "$test_name" = "iam_role" ] && ! assert_iam_role_state \
        "$work_dir" "assert: one role with prefix-generated name" role_name_after_step1; then
        cleanup_registered_work_dir "$work_dir" destroy_work_dir || true
        return 1
    fi

    # Swap in step2 config (providers are the same, lock already present)
    if ! swap_crn "$step2" "$work_dir"; then
        printf "  %-55s %s\n" "step2: swap config" "FAIL"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        cleanup_registered_work_dir "$work_dir" destroy_work_dir || true
        return 1
    fi

    # Step 2a: Plan modified config and verify it is a replacement
    if ! run_plan_expect_replace "$work_dir" "step2: plan replace"; then
        cleanup_registered_work_dir "$work_dir" destroy_work_dir || true
        return 1
    fi

    # Step 2: Apply modified config (triggers create_before_destroy replacement)
    if ! run_step "$work_dir" "step2: apply replace (create_before_destroy)" "apply" "--auto-approve"; then
        cleanup_registered_work_dir "$work_dir" destroy_work_dir || true
        return 1
    fi

    # Capture identifiers after step 2
    local ids_after_step2
    if ! ids_after_step2=$(carina_state_identifiers "$work_dir"); then
        handle_identifier_read_failure "after step 2" "$work_dir"
        return 1
    fi

    # Assert identifiers changed (create_before_destroy should replace at least one resource)
    if ! assert_identifiers "assert: identifiers changed after replace" "$ids_after_step1" "$ids_after_step2" "different"; then
        cleanup_registered_work_dir "$work_dir" destroy_work_dir || true
        return 1
    fi

    local role_name_after_step2
    if [ "$test_name" = "iam_role" ] && ! assert_iam_role_state \
        "$work_dir" "assert: one role with fresh prefix-generated name" \
        role_name_after_step2 "$role_name_after_step1"; then
        cleanup_registered_work_dir "$work_dir" destroy_work_dir || true
        return 1
    fi

    # Assert final state has only the replacement VPC
    if [ "$test_name" = "ec2_vpc" ] && ! assert_ec2_vpc_state "$work_dir" "assert: one VPC with new CIDR" "10.201.0.0/16"; then
        cleanup_registered_work_dir "$work_dir" destroy_work_dir || true
        return 1
    fi

    # Step 3: Plan-verify after replacement
    if ! run_plan_verify "$work_dir" "step3: plan-verify after replace"; then
        cleanup_registered_work_dir "$work_dir" destroy_work_dir || true
        return 1
    fi

    # Step 4: Destroy
    if ! cleanup_registered_work_dir "$work_dir" destroy_work_dir; then
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        echo ""
        return 1
    fi

    echo ""
}

echo "create_before_destroy multi-step acceptance tests"
echo "════════════════════════════════════════"
echo ""

# Test 1: IAM Role - replacement with a fresh name from role_name_prefix
# path is create-only; an unchanged fixed role_name would be a plan error.
run_test "iam_role" \
    "$SCRIPT_DIR/iam_role_step1.crn" \
    "$SCRIPT_DIR/iam_role_step2.crn" \
    "Test 1: IAM Role (fresh prefix-generated name on replacement)" || true

# Test 2: EC2 VPC - CBD succeeds for Coexisting name-free replacement
# ec2.Vpc has no unique-name attribute, but replacements can coexist.
run_test "ec2_vpc" \
    "$SCRIPT_DIR/ec2_vpc_step1.crn" \
    "$SCRIPT_DIR/ec2_vpc_step2.crn" \
    "Test 2: EC2 VPC (coexisting name-free replacement)" || true

# Test 3: EC2 Transit Gateway Attachment - Coexisting TGW/VPC pair replacement
# transit_gateway_id is create-only; changing it forces replacement to a new pair.
run_test "ec2_transit_gateway_attachment" \
    "$SCRIPT_DIR/ec2_transit_gateway_attachment_step1.crn" \
    "$SCRIPT_DIR/ec2_transit_gateway_attachment_step2.crn" \
    "Test 3: EC2 Transit Gateway Attachment (coexisting TGW/VPC pair replacement)" || true

echo "════════════════════════════════════════"
echo "Total: $TOTAL_PASSED passed, $TOTAL_FAILED failed"
echo "════════════════════════════════════════"

if [ $TOTAL_FAILED -gt 0 ]; then
    exit 1
fi
