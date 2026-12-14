#!/bin/bash
# Multi-step acceptance tests for in-place updates
#
# Usage:
#   env AWS_PROFILE="<profile>" ./run.sh [filter]
#   CARINA_PREVIOUS_RELEASE=1 uses the previous release for the initial apply.
#
# Tests:
#   logs_log_group                     - Change retention_in_days (7 -> 14)
#   s3_bucket                          - Toggle versioning (Enabled -> Disabled)
#   ec2_vpc                            - Toggle enable_dns_hostnames (false -> true)
#   ec2_subnet                         - Toggle map_public_ip_on_launch (false -> true)
#   iam_role                           - Change max_session_duration (3600 -> 7200)
#   ec2_transit_gateway                - Change description
#   ec2_security_group                 - Add ingress rule
#   ec2_security_group_ingress         - Change description
#   ec2_security_group_egress          - Change description
#   ec2_eip                            - Update tags
#   ec2_route_table                    - Update tags
#   ec2_flow_log                       - Update tags
#   ec2_nat_gateway                    - Update tags
#   ec2_egress_only_internet_gateway   - Update tags
#   ec2_vpc_endpoint                   - Add policy_document
#   ec2_vpc_peering_connection         - Update tags
#   ec2_transit_gateway_attachment     - Update tags
#   ec2_route                          - Change route target (IGW -> NAT GW)
#   ec2_ipam_pool                      - Change description
#   ec2_vpc_endpoint_interface         - Change private_dns_enabled (false -> true)
#
# Filter (optional): substring to match test names (e.g. "logs_log_group", "s3_bucket")

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/../../.." && pwd)"
FILTER="${1:-}"

source "$SCRIPT_DIR/../shared/_helpers.sh"

if carina_previous_release_enabled; then
    carina_previous_release_prepare "$PROJECT_ROOT" carina-provider-awscc || exit 1
fi

TOTAL_PASSED=0
TOTAL_FAILED=0

# Track active work dir for signal cleanup
ACTIVE_WORK_DIR=""
ACTIVE_STEP1=""
ACTIVE_STEP2=""
ACTIVE_PREVIOUS_RELEASE=0

with_cleanup_release() {
    if [ "$ACTIVE_PREVIOUS_RELEASE" = 1 ]; then
        local CARINA_BIN="$CARINA_PREVIOUS_BIN"
        local _TEST_AWSCC_WASM="$CARINA_PREVIOUS_PROVIDER_WASM"
        local PROVIDER_VERSION="$CARINA_PREVIOUS_PROVIDER_VERSION"
    fi
    "$@"
}

if carina_previous_release_enabled; then
    trap 'with_cleanup_release cleanup' EXIT
fi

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
        if carina_previous_release_enabled; then
            (cd "$ACTIVE_WORK_DIR" && "$CARINA_BIN" init . >/dev/null 2>&1)
        fi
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

trap 'with_cleanup_release signal_cleanup' INT TERM

run_step() {
    local work_dir="$1"
    local description="$2"
    local command="$3"
    local source_crn="$4"
    local extra_args="${5:-}"
    local command_bin="${6:-$CARINA_BIN}"

    printf "  %-55s " "$description"
    if ! with_cleanup_release swap_crn "$source_crn" "$work_dir"; then
        echo "FAIL"
        echo "  ERROR: could not install or initialize $source_crn"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi

    local output
    if output=$(cd "$work_dir" && "$command_bin" $command $extra_args . 2>&1); then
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

    if [ "$ACTIVE_PREVIOUS_RELEASE" = 1 ]; then
        carina_use_provider_build "$work_dir" "$_TEST_AWSCC_WASM" "$PROVIDER_VERSION" awscc &&
            (cd "$work_dir" && "$CARINA_BIN" init . >/dev/null 2>&1) || return 1
    fi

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
        "in_place_update/$test_name" "$injected_dir/main.crn" work_dir; then
        rm -rf "$injected_dir"
        TOTAL_FAILED=$((TOTAL_FAILED + 1))
        return 1
    fi
    rm -rf "$injected_dir"

    # Initialize step 1 with the same release that will apply it. In normal
    # mode, run_step keeps the existing swap_crn/prepare_work_dir flow.
    local step1_bin="$CARINA_BIN"
    local step1_description="step1: apply initial"
    ACTIVE_PREVIOUS_RELEASE=0
    if carina_previous_release_enabled; then
        ACTIVE_PREVIOUS_RELEASE=1
        step1_bin="$CARINA_PREVIOUS_BIN"
        step1_description="step1: apply initial (previous release $CARINA_PREVIOUS_CARINA_TAG)"
        if ! carina_use_provider_build "$work_dir" "$CARINA_PREVIOUS_PROVIDER_WASM" "$CARINA_PREVIOUS_PROVIDER_VERSION" awscc ||
           ! (cd "$work_dir" && "$step1_bin" init . >/dev/null); then
            echo "  step0: init                                             FAIL"
            TOTAL_FAILED=$((TOTAL_FAILED + 1))
            release_acceptance_work_dir "$work_dir" || true
            ACTIVE_WORK_DIR=""
            return 1
        fi
    fi

    # Register for signal cleanup
    ACTIVE_WORK_DIR="$work_dir"
    ACTIVE_STEP1="$step1"
    ACTIVE_STEP2="$step2"

    echo "$desc"
    echo ""

    # Step 1: Apply initial config
    local step1_status=0
    run_step "$work_dir" "$step1_description" "apply" "$step1" "--auto-approve" "$step1_bin" || step1_status=$?
    if carina_previous_release_enabled; then
        if [ "$step1_status" -eq 0 ]; then
            echo "  state format version after previous apply: $(carina_state_format_version "$work_dir")"
        fi
        # Keep cleanup on the previous release until the candidate is initialized.
        # TODO: measure whether init needs a flag when the provider source changes.
        if ! carina_use_provider_build "$work_dir" "$_TEST_AWSCC_WASM" "$PROVIDER_VERSION" awscc ||
           ! (cd "$work_dir" && "$CARINA_BIN" init . >/dev/null); then
            echo "  step1: candidate re-init                                FAIL"
            TOTAL_FAILED=$((TOTAL_FAILED + 1))
            step1_status=1
        else
            ACTIVE_PREVIOUS_RELEASE=0
        fi
    fi
    if [ "$step1_status" -ne 0 ]; then
        with_cleanup_release cleanup_registered_work_dir \
            "$work_dir" destroy_work_dir "$step2" "$step1" || true
        return 1
    fi

    # Step 1b: Plan-verify initial state
    local plan_verify_status=0
    run_plan_verify "$work_dir" "step1: plan-verify initial" "$step1" || plan_verify_status=$?
    if carina_previous_release_enabled; then
        echo "  state format version after candidate plan: $(carina_state_format_version "$work_dir")"
    fi
    if [ "$plan_verify_status" -ne 0 ]; then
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

    # Step 2: Apply modified config (in-place update)
    if ! run_step "$work_dir" "step2: apply in-place update" "apply" "$step2" "--auto-approve"; then
        cleanup_registered_work_dir \
            "$work_dir" destroy_work_dir "$step2" "$step1" || true
        return 1
    fi
    if carina_previous_release_enabled; then
        echo "  state format version after candidate apply: $(carina_state_format_version "$work_dir")"
    fi

    # Capture identifiers after step 2
    local ids_after_step2
    if ! ids_after_step2=$(carina_state_identifiers "$work_dir"); then
        handle_identifier_read_failure "after step 2" "$work_dir" "$step2" "$step1"
        return 1
    fi

    # Assert identifiers preserved (in-place update should NOT replace any resource)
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

echo "in_place_update multi-step acceptance tests"
echo "════════════════════════════════════════"
echo ""

# Test 1: CloudWatch Logs Log Group - change retention_in_days (7 -> 14)
run_test "logs_log_group" \
    "$SCRIPT_DIR/logs_log_group_step1.crn" \
    "$SCRIPT_DIR/logs_log_group_step2.crn" \
    "Test 1: Logs Log Group (retention_in_days 7 -> 14)" || true

# Test 2: S3 Bucket - toggle versioning (Enabled -> Disabled)
run_test "s3_bucket" \
    "$SCRIPT_DIR/s3_bucket_step1.crn" \
    "$SCRIPT_DIR/s3_bucket_step2.crn" \
    "Test 2: S3 Bucket (versioning Enabled -> Disabled)" || true

# Test 3: EC2 VPC - toggle enable_dns_hostnames (false -> true)
run_test "ec2_vpc" \
    "$SCRIPT_DIR/ec2_vpc_step1.crn" \
    "$SCRIPT_DIR/ec2_vpc_step2.crn" \
    "Test 3: EC2 VPC (enable_dns_hostnames false -> true)" || true

# Test 4: EC2 Subnet - toggle map_public_ip_on_launch (false -> true)
run_test "ec2_subnet" \
    "$SCRIPT_DIR/ec2_subnet_step1.crn" \
    "$SCRIPT_DIR/ec2_subnet_step2.crn" \
    "Test 4: EC2 Subnet (map_public_ip_on_launch false -> true)" || true

# Test 5: IAM Role - change max_session_duration (3600 -> 7200)
run_test "iam_role" \
    "$SCRIPT_DIR/iam_role_step1.crn" \
    "$SCRIPT_DIR/iam_role_step2.crn" \
    "Test 5: IAM Role (max_session_duration 3600 -> 7200)" || true

# Test 6: EC2 Transit Gateway - change description
run_test "ec2_transit_gateway" \
    "$SCRIPT_DIR/ec2_transit_gateway_step1.crn" \
    "$SCRIPT_DIR/ec2_transit_gateway_step2.crn" \
    "Test 6: EC2 Transit Gateway (description update)" || true

# Test 7: EC2 Security Group - add ingress rule
run_test "ec2_security_group" \
    "$SCRIPT_DIR/ec2_security_group_step1.crn" \
    "$SCRIPT_DIR/ec2_security_group_step2.crn" \
    "Test 7: EC2 Security Group (add HTTPS ingress rule)" || true

# Test 8: EC2 Security Group Ingress - change description
run_test "ec2_security_group_ingress" \
    "$SCRIPT_DIR/ec2_security_group_ingress_step1.crn" \
    "$SCRIPT_DIR/ec2_security_group_ingress_step2.crn" \
    "Test 8: EC2 Security Group Ingress (description update)" || true

# Test 9: EC2 Security Group Egress - change description
run_test "ec2_security_group_egress" \
    "$SCRIPT_DIR/ec2_security_group_egress_step1.crn" \
    "$SCRIPT_DIR/ec2_security_group_egress_step2.crn" \
    "Test 9: EC2 Security Group Egress (description update)" || true

# Test 10: EC2 EIP - update tags
run_test "ec2_eip" \
    "$SCRIPT_DIR/ec2_eip_step1.crn" \
    "$SCRIPT_DIR/ec2_eip_step2.crn" \
    "Test 10: EC2 EIP (tags update)" || true

# Test 11: EC2 Route Table - update tags
run_test "ec2_route_table" \
    "$SCRIPT_DIR/ec2_route_table_step1.crn" \
    "$SCRIPT_DIR/ec2_route_table_step2.crn" \
    "Test 11: EC2 Route Table (tags update)" || true

# Test 12: EC2 Flow Log - update tags
run_test "ec2_flow_log" \
    "$SCRIPT_DIR/ec2_flow_log_step1.crn" \
    "$SCRIPT_DIR/ec2_flow_log_step2.crn" \
    "Test 12: EC2 Flow Log (tags update)" || true

# Test 13: EC2 NAT Gateway - update tags
run_test "ec2_nat_gateway" \
    "$SCRIPT_DIR/ec2_nat_gateway_step1.crn" \
    "$SCRIPT_DIR/ec2_nat_gateway_step2.crn" \
    "Test 13: EC2 NAT Gateway (tags update)" || true

# Test 14: EC2 Egress Only Internet Gateway - update tags
run_test "ec2_egress_only_internet_gateway" \
    "$SCRIPT_DIR/ec2_egress_only_internet_gateway_step1.crn" \
    "$SCRIPT_DIR/ec2_egress_only_internet_gateway_step2.crn" \
    "Test 14: EC2 Egress Only Internet Gateway (tags update)" || true

# Test 15: EC2 VPC Endpoint - add policy_document
run_test "ec2_vpc_endpoint" \
    "$SCRIPT_DIR/ec2_vpc_endpoint_step1.crn" \
    "$SCRIPT_DIR/ec2_vpc_endpoint_step2.crn" \
    "Test 15: EC2 VPC Endpoint (add policy_document)" || true

# Test 16: EC2 VPC Peering Connection - update tags
run_test "ec2_vpc_peering_connection" \
    "$SCRIPT_DIR/ec2_vpc_peering_connection_step1.crn" \
    "$SCRIPT_DIR/ec2_vpc_peering_connection_step2.crn" \
    "Test 16: EC2 VPC Peering Connection (tags update)" || true

# Test 17: EC2 Transit Gateway Attachment - update tags
run_test "ec2_transit_gateway_attachment" \
    "$SCRIPT_DIR/ec2_transit_gateway_attachment_step1.crn" \
    "$SCRIPT_DIR/ec2_transit_gateway_attachment_step2.crn" \
    "Test 17: EC2 Transit Gateway Attachment (tags update)" || true

# Test 18: EC2 Route - change route target (IGW -> NAT GW)
run_test "ec2_route" \
    "$SCRIPT_DIR/ec2_route_step1.crn" \
    "$SCRIPT_DIR/ec2_route_step2.crn" \
    "Test 18: EC2 Route (target IGW -> NAT GW)" || true

# Test 19: EC2 IPAM Pool - change description
run_test "ec2_ipam_pool" \
    "$SCRIPT_DIR/ec2_ipam_pool_step1.crn" \
    "$SCRIPT_DIR/ec2_ipam_pool_step2.crn" \
    "Test 19: EC2 IPAM Pool (description update)" || true

# Test 20: EC2 VPC Endpoint (Interface) - change private_dns_enabled (false -> true)
run_test "ec2_vpc_endpoint_interface" \
    "$SCRIPT_DIR/ec2_vpc_endpoint_interface_step1.crn" \
    "$SCRIPT_DIR/ec2_vpc_endpoint_interface_step2.crn" \
    "Test 20: EC2 VPC Endpoint Interface (private_dns_enabled false -> true)" || true

echo "════════════════════════════════════════"
echo "Total: $TOTAL_PASSED passed, $TOTAL_FAILED failed"
echo "════════════════════════════════════════"

if [ $TOTAL_FAILED -gt 0 ]; then
    exit 1
fi
