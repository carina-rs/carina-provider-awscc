#!/bin/bash
# Multi-step acceptance tests for SimHash reconciliation
#
# Verifies that anonymous resources (with no create-only property values)
# are correctly reconciled via SimHash Hamming distance when attributes change.
# The attribute change should trigger an in-place Update, not Delete+Create.
#
# Usage:
#   env AWS_PROFILE="<profile>" ./run.sh [filter]
#
# Tests:
#   ec2_eip  - Case A: schema has create-only props, but none set by user
#   ec2_ipam - Case B: schema has no create-only props at all
#
# Filter (optional): substring to match test names

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"
FILTER="${1:-}"

source "$SCRIPT_DIR/../shared/_helpers.sh"

TOTAL_PASSED=0
TOTAL_FAILED=0

# Track active work dir for signal cleanup
ACTIVE_WORK_DIR=""
ACTIVE_STEP1=""
ACTIVE_STEP2=""

# Swap a step config into the single carina target directory.
# Args: source_crn work_dir
swap_crn() {
    local source_crn="$1"
    local work_dir="$2"

    cp "$source_crn" "$work_dir/main.crn" || return 1
    prepare_work_dir "$work_dir"
}

signal_cleanup() {
    if [ -n "$ACTIVE_WORK_DIR" ] && [ -d "$ACTIVE_WORK_DIR" ]; then
        set +e
        echo ""
        echo "Interrupted. Cleaning up resources..."
        swap_crn "$ACTIVE_STEP2" "$ACTIVE_WORK_DIR"
        cd "$ACTIVE_WORK_DIR" && "$CARINA_BIN" destroy --auto-approve . 2>&1
        swap_crn "$ACTIVE_STEP1" "$ACTIVE_WORK_DIR"
        cd "$ACTIVE_WORK_DIR" && "$CARINA_BIN" destroy --auto-approve . 2>&1
        swap_crn "$ACTIVE_STEP2" "$ACTIVE_WORK_DIR"
        cd "$ACTIVE_WORK_DIR" && "$CARINA_BIN" destroy --auto-approve . 2>&1
        swap_crn "$ACTIVE_STEP1" "$ACTIVE_WORK_DIR"
        cd "$ACTIVE_WORK_DIR" && "$CARINA_BIN" destroy --auto-approve . 2>&1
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
    local source_crn="$4"
    local extra_args="${5:-}"

    printf "  %-55s " "$description"
    if ! swap_crn "$source_crn" "$work_dir"; then
        echo "FAIL"
        echo "  ERROR: could not install or initialize $source_crn"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi

    local output
    if output=$(cd "$work_dir" && "$CARINA_BIN" $command $extra_args . 2>&1); then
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
        if [ "$ids1" != "$ids2" ]; then
            echo "OK"
            TOTAL_PASSED=$((TOTAL_PASSED + 1))
            return 0
        else
            echo "FAIL"
            echo "  ERROR: Identifiers unchanged (expected different): $ids1"
            TOTAL_FAILED=$((TOTAL_FAILED + 1))
            return 1
        fi
    fi
}

run_plan_verify() {
    local work_dir="$1"
    local description="$2"
    local source_crn="$3"

    printf "  %-55s " "$description"
    if ! swap_crn "$source_crn" "$work_dir"; then
        echo "FAIL"
        echo "  ERROR: could not install or initialize $source_crn"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi

    local output
    local rc
    output=$(cd "$work_dir" && "$CARINA_BIN" plan --detailed-exitcode . 2>&1) || rc=$?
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

# destroy_work_dir: try to destroy with both step configs, then retry
# Returns 0 if at least one destroy succeeded, 1 if ALL failed
# (Named distinctly from `cleanup` so the EXIT trap in _helpers.sh keeps using
# its own cleanup() — overriding it would call this with no args at exit and
# emit "No .crn files found in .".)
destroy_work_dir() {
    local work_dir="$1"
    local step2="$2"
    local step1="$3"
    local any_success=false
    local swap_failed=0

    # Disable set -e to ensure all destroy attempts run
    set +e
    echo "  Cleanup: destroying resources..."
    swap_crn "$step2" "$work_dir" || swap_failed=1
    if cd "$work_dir" && "$CARINA_BIN" destroy --auto-approve . 2>&1; then
        any_success=true
    fi
    swap_crn "$step1" "$work_dir" || swap_failed=1
    if cd "$work_dir" && "$CARINA_BIN" destroy --auto-approve . 2>&1; then
        any_success=true
    fi
    # Retry: resources may have dependencies that prevent deletion on first pass
    swap_crn "$step2" "$work_dir" || swap_failed=1
    if cd "$work_dir" && "$CARINA_BIN" destroy --auto-approve . 2>&1; then
        any_success=true
    fi
    swap_crn "$step1" "$work_dir" || swap_failed=1
    if cd "$work_dir" && "$CARINA_BIN" destroy --auto-approve . 2>&1; then
        any_success=true
    fi
    set -e

    if [ "$any_success" = false ] || [ "$swap_failed" -ne 0 ]; then
        return 1
    fi
    release_acceptance_work_dir "$work_dir"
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
        "simhash_update/$test_name" "$injected_dir/main.crn" work_dir; then
        rm -rf "$injected_dir"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi
    rm -rf "$injected_dir"

    # Register for signal cleanup
    ACTIVE_WORK_DIR="$work_dir"
    ACTIVE_STEP1="$step1"
    ACTIVE_STEP2="$step2"

    echo "$desc"
    echo ""

    # Step 1: Apply initial config
    if ! run_step "$work_dir" "step1: apply initial" "apply" "$step1" "--auto-approve"; then
        cleanup_registered_work_dir \
            "$work_dir" destroy_work_dir "$step2" "$step1" || true
        return 1
    fi

    # Step 1b: Plan-verify initial state
    if ! run_plan_verify "$work_dir" "step1: plan-verify initial" "$step1"; then
        cleanup_registered_work_dir \
            "$work_dir" destroy_work_dir "$step2" "$step1" || true
        return 1
    fi

    # Capture identifiers after step 1
    local ids_after_step1
    if ! ids_after_step1=$(carina_state_identifiers "$work_dir"); then
        handle_identifier_read_failure "after step 1" "$work_dir" "$step2" "$step1"
        return 1
    fi

    # Step 2: Apply modified config (SimHash reconciliation should match)
    if ! run_step "$work_dir" "step2: apply update (simhash reconcile)" "apply" "$step2" "--auto-approve"; then
        cleanup_registered_work_dir \
            "$work_dir" destroy_work_dir "$step2" "$step1" || true
        return 1
    fi

    # Capture identifiers after step 2
    local ids_after_step2
    if ! ids_after_step2=$(carina_state_identifiers "$work_dir"); then
        handle_identifier_read_failure "after step 2" "$work_dir" "$step2" "$step1"
        return 1
    fi

    # Assert identifiers preserved (simhash update should NOT replace the resource)
    if ! assert_identifiers "assert: identifiers preserved after update" "$ids_after_step1" "$ids_after_step2" "equal"; then
        cleanup_registered_work_dir \
            "$work_dir" destroy_work_dir "$step2" "$step1" || true
        return 1
    fi

    # Step 3: Plan-verify after update
    if ! run_plan_verify "$work_dir" "step3: plan-verify after update" "$step2"; then
        cleanup_registered_work_dir \
            "$work_dir" destroy_work_dir "$step2" "$step1" || true
        return 1
    fi

    # Step 4: Destroy (use destroy_work_dir to try both configs and retry)
    if ! cleanup_registered_work_dir \
        "$work_dir" destroy_work_dir "$step2" "$step1"; then
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        echo ""
        return 1
    fi

    echo ""
}

# Single-step cleanup helper: try to destroy with one config, then retry
# Returns 0 if at least one destroy succeeded, 1 if ALL failed
cleanup_single() {
    local work_dir="$1"
    local source_crn="$2"
    local any_success=false
    local swap_failed=0

    set +e
    echo "  Cleanup: destroying resources..."
    swap_crn "$source_crn" "$work_dir" || swap_failed=1
    if cd "$work_dir" && "$CARINA_BIN" destroy --auto-approve . 2>&1; then
        any_success=true
    fi
    swap_crn "$source_crn" "$work_dir" || swap_failed=1
    if cd "$work_dir" && "$CARINA_BIN" destroy --auto-approve . 2>&1; then
        any_success=true
    fi
    set -e

    if [ "$any_success" = false ] || [ "$swap_failed" -ne 0 ]; then
        return 1
    fi
    release_acceptance_work_dir "$work_dir"
}

# Run a single-step test (apply + plan-verify + destroy, no update)
# Args: test_name source_crn description
run_test_single() {
    local test_name="$1"
    local source_crn="$2"
    local desc="$3"

    # Apply filter
    if [ -n "$FILTER" ] && [[ "$test_name" != *"$FILTER"* ]]; then
        return 0
    fi

    local work_dir
    local injected_dir
    if ! inject_provider_source "$source_crn" injected_dir; then
        printf "  %-55s %s\n" "step1: inject provider source ($test_name)" "FAIL"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi
    if ! register_acceptance_work_dir \
        "simhash_update/$test_name" "$injected_dir/main.crn" work_dir; then
        rm -rf "$injected_dir"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi
    rm -rf "$injected_dir"

    # Register for signal cleanup
    ACTIVE_WORK_DIR="$work_dir"
    ACTIVE_STEP1="$source_crn"
    ACTIVE_STEP2="$source_crn"

    echo "$desc"
    echo ""

    # Step 1: Apply
    if ! run_step "$work_dir" "step1: apply" "apply" "$source_crn" "--auto-approve"; then
        cleanup_registered_work_dir \
            "$work_dir" cleanup_single "$source_crn" || true
        return 1
    fi

    # Step 2: Plan-verify (idempotency check)
    if ! run_plan_verify "$work_dir" "step2: plan-verify" "$source_crn"; then
        cleanup_registered_work_dir \
            "$work_dir" cleanup_single "$source_crn" || true
        return 1
    fi

    # Step 3: Destroy
    if ! cleanup_registered_work_dir \
        "$work_dir" cleanup_single "$source_crn"; then
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        echo ""
        return 1
    fi

    echo ""
}

echo "simhash_update multi-step acceptance tests"
echo "════════════════════════════════════════"
echo ""

# Test 1: EC2 EIP - Case A: schema has create-only props, but user didn't set any
# Change tag Environment (acceptance-test -> staging)
run_test "ec2_eip" \
    "$SCRIPT_DIR/ec2_eip_step1.crn" \
    "$SCRIPT_DIR/ec2_eip_step2.crn" \
    "Test 1: EC2 EIP (tag update, Case A: create-only props exist but not set)" || true

# Test 2: EC2 IPAM - Case B: schema has no create-only props at all
# Apply + plan-verify + destroy only (IPAM doesn't support Update via CloudControl, see #595)
# This verifies SimHash produces deterministic identifiers for Case B resources.
run_test_single "ec2_ipam" \
    "$SCRIPT_DIR/ec2_ipam_step1.crn" \
    "Test 2: EC2 IPAM (apply+verify+destroy, Case B: no create-only props)" || true

echo "════════════════════════════════════════"
echo "Total: $TOTAL_PASSED passed, $TOTAL_FAILED failed"
echo "════════════════════════════════════════"

if [ $TOTAL_FAILED -gt 0 ]; then
    exit 1
fi
