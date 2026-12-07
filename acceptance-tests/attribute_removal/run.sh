#!/bin/bash
# Multi-step acceptance tests for AWSCC attribute removal via CloudControl "remove" patch
#
# Usage:
#   env AWS_PROFILE="<profile>" ./run.sh [filter]
#
# Tests:
#   ec2_vpc_endpoint - Remove policy_document from VPC endpoint
#   logs_log_group   - Remove retention_in_days from log group
#   sns_topic_archive_policy - Remove archive_policy before topic destroy
#
# Filter (optional): substring to match test names (e.g. "ec2_vpc_endpoint")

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

# Run a single multi-step attribute removal test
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
        "attribute_removal/$test_name" "$injected_dir/main.crn" work_dir; then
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

    # Step 1: Apply initial config (with policy_document)
    if ! run_step "$work_dir" "step1: apply initial (with attribute)" "apply" "$step1" "--auto-approve"; then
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

    # Step 2: Apply modified config (attribute removed)
    if ! run_step "$work_dir" "step2: apply attribute removal" "apply" "$step2" "--auto-approve"; then
        cleanup_registered_work_dir \
            "$work_dir" destroy_work_dir "$step2" "$step1" || true
        return 1
    fi

    # Step 3: Plan-verify after attribute removal (must be idempotent)
    if ! run_plan_verify "$work_dir" "step3: plan-verify after attribute removal" "$step2"; then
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

echo "attribute_removal multi-step acceptance tests (AWSCC)"
echo "════════════════════════════════════════"
echo ""

# Test 1: EC2 VPC Endpoint - remove policy_document via CloudControl "remove" patch
run_test "ec2_vpc_endpoint" \
    "$SCRIPT_DIR/ec2_vpc_endpoint_step1.crn" \
    "$SCRIPT_DIR/ec2_vpc_endpoint_step2.crn" \
    "Test 1: EC2 VPC Endpoint (remove policy_document)" || true

# Test 2: Logs Log Group - remove retention_in_days via CloudControl "remove" patch
run_test "logs_log_group" \
    "$SCRIPT_DIR/logs_log_group_step1.crn" \
    "$SCRIPT_DIR/logs_log_group_step2.crn" \
    "Test 2: Logs Log Group (remove retention_in_days)" || true

# Test 3: SNS FIFO Topic - remove archive_policy before Cloud Control delete
run_test "sns_topic_archive_policy" \
    "$SCRIPT_DIR/sns_topic_archive_policy_step1.crn" \
    "$SCRIPT_DIR/sns_topic_archive_policy_step2.crn" \
    "Test 3: SNS FIFO Topic (remove archive_policy before destroy)" || true

echo "════════════════════════════════════════"
echo "Total: $TOTAL_PASSED passed, $TOTAL_FAILED failed"
echo "════════════════════════════════════════"

if [ $TOTAL_FAILED -gt 0 ]; then
    exit 1
fi
