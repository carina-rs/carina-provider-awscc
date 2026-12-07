#!/bin/bash
# Test: switching AZ identifiers to strings in a resource and a typed module argument
source "$(dirname "$0")/../../shared/_helpers.sh"

echo "Test: AvailabilityZone spelling switch"
echo ""

register_acceptance_work_dir "module/az_spelling_step1.crn" "$SCRIPT_DIR/az_spelling_step1.crn" WORK_DIR
ACTIVE_WORK_DIR="$WORK_DIR"
cp -r "$SCRIPT_DIR/modules" "$WORK_DIR/modules"
cd "$WORK_DIR"

run_step "step1: apply" "$CARINA_BIN" apply --auto-approve .
run_step "step1: plan-verify" "$CARINA_BIN" plan --detailed-exitcode .

assert_state_resource_count "assert: 4 resources created" "4" "$WORK_DIR"

assert_state_value "assert: direct subnet AZ" \
    '.resources[] | select(.binding == "direct_subnet") | .current.attributes.availability_zone' \
    'ap-northeast-1a' "$WORK_DIR"

assert_state_value "assert: module subnet AZ" \
    '.resources[] | select(.binding == "net.subnet") | .current.attributes.availability_zone' \
    'ap-northeast-1a' "$WORK_DIR"

if cp "$SCRIPT_DIR/az_spelling_step2.crn" "$WORK_DIR/main.crn"; then
    run_step "step2: plan-verify AZ spelling switch" "$CARINA_BIN" plan --detailed-exitcode .
else
    echo "  FAIL: step2: swap config"
    TEST_FAILED=$((TEST_FAILED + 1))
fi

echo "  Cleanup: destroying resources..."
"$CARINA_BIN" destroy --auto-approve . > /dev/null 2>&1 || TEST_FAILED=$((TEST_FAILED + 1))
release_acceptance_work_dir "$WORK_DIR" || TEST_FAILED=$((TEST_FAILED + 1))
ACTIVE_WORK_DIR=""

finish_test
