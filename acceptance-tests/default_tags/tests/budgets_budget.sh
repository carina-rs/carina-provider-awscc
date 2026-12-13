#!/bin/bash
# Test: provider default_tags with the custom CFN ResourceTags property
source "$(dirname "$0")/../../shared/_helpers.sh"

echo "Test: default_tags with budgets.Budget"
echo ""

register_acceptance_work_dir "default_tags/budgets_budget.crn" "$SCRIPT_DIR/budgets_budget.crn" WORK_DIR
ACTIVE_WORK_DIR="$WORK_DIR"
cd "$WORK_DIR"

run_step "step1: apply" "$CARINA_BIN" apply --auto-approve .
plan_verify_step "step2: plan-verify"

assert_state_resource_count "assert: 1 resource created" "1" "$WORK_DIR"

assert_state_value "assert: tags = defaults + authored override" \
    '.resources[0].current.attributes.tags == {"Environment":"acceptance-test","Owner":"authored-owner","Suite":"default-tags"}' \
    'true' "$WORK_DIR"

echo "  Cleanup: destroying resources..."
"$CARINA_BIN" destroy --auto-approve . > /dev/null 2>&1 || true
release_acceptance_work_dir "$WORK_DIR" || TEST_FAILED=$((TEST_FAILED + 1))
ACTIVE_WORK_DIR=""

finish_test
