#!/bin/bash
# Test ACM deletion checks with stubbed responses and sleep, without AWS/carina.
# Variables are also consumed by the extracted runner functions.
# shellcheck disable=SC2034

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_TMP="$(mktemp -d)"
trap 'rm -rf "$TEST_TMP"' EXIT
CALL_LOG="$TEST_TMP/calls"
LIST_INDEX="$TEST_TMP/list-index"
CERTIFICATE_ARN="arn:aws:acm:ap-northeast-1:000000000000:certificate/stub"
REGION="ap-northeast-1"
ACTIVE_WORK_DIR=""
CERT_TEMP_DIR=""
AWS_PROFILE=offline-test
TOTAL_PASSED=0
TOTAL_FAILED=0

awk '
    /^(record_step|assert_certificate_gone|assert_certificate_gone_with_retries|delete_certificate_with_retries|cleanup)\(\) \{/ { copying = 1 }
    copying { print }
    copying && /^\}/ { copying = 0 }
' "$SCRIPT_DIR/../elasticloadbalancingv2_listener_oidc/run.sh" > "$TEST_TMP/functions.sh"
# shellcheck disable=SC1091
source "$TEST_TMP/functions.sh"

with_account_profile() {
    [ "$1" = offline-test ] || return 64
    shift
    case "$*" in
        'aws acm list-certificates '*)
            echo list >> "$CALL_LOG"
            local index
            index=$(<"$LIST_INDEX")
            index=$((index + 1))
            echo "$index" > "$LIST_INDEX"
            if [ "$MODE" = list_error ]; then
                echo "stub ACM list failed" >&2
                return 1
            fi
            if [ "$MODE" = gone ] || { [ "$MODE" = delayed ] && [ "$index" -gt 3 ]; }; then
                echo '{"CertificateSummaryList":[]}'
            else
                printf '{"CertificateSummaryList":[{"CertificateArn":"%s"}]}\n' "$CERTIFICATE_ARN"
            fi
            ;;
        'aws acm delete-certificate '*)
            echo delete >> "$CALL_LOG"
            if [ "$MODE" != delete_success ]; then
                echo "stub ACM delete failed" >&2
                return 1
            fi
            ;;
        *) echo "Unexpected command: $*" >&2; return 64 ;;
    esac
}

sleep() {
    [ "$1" = 5 ] || return 64
    echo sleep >> "$CALL_LOG"
}

fail() {
    echo "FAIL: $MODE: $*" >&2
    cat "$TEST_TMP/output" >&2
    exit 1
}

check_calls() {
    local command_name="$1"
    local expected="$2"
    local actual
    actual=$(grep -c "^$command_name$" "$CALL_LOG" || true)
    [ "$actual" -eq "$expected" ] || fail "expected $expected $command_name calls, got $actual"
}

for MODE in gone delayed present list_error; do
    : > "$CALL_LOG"
    echo 0 > "$LIST_INDEX"
    TOTAL_PASSED=0
    TOTAL_FAILED=0
    record_step "assert: certificate is gone" assert_certificate_gone_with_retries > "$TEST_TMP/output"
    case "$MODE" in
        gone) expected_lists=1; expected_sleeps=0; expected_failed=0 ;;
        delayed) expected_lists=4; expected_sleeps=3; expected_failed=0 ;;
        *) expected_lists=12; expected_sleeps=11; expected_failed=1 ;;
    esac
    check_calls list "$expected_lists"
    check_calls sleep "$expected_sleeps"
    check_calls delete 0
    [ "$TOTAL_FAILED" -eq "$expected_failed" ] || fail "incorrect assertion failure count"
    if [ "$expected_failed" -eq 1 ]; then
        grep -Eq 'ERROR: .+' "$TEST_TMP/output" || fail "empty failure reason"
    fi
    if [ "$MODE" = list_error ]; then
        grep -q 'stub ACM list failed' "$TEST_TMP/output" || fail "lost the API error"
    fi
    echo "PASS: certificate check handles $MODE with bounded retries and diagnostics"
done

# Deletion itself must still return immediately on success, or when the
# original single list check proves that the certificate is already gone.
for MODE in delete_success gone; do
    : > "$CALL_LOG"
    echo 0 > "$LIST_INDEX"
    delete_certificate_with_retries > "$TEST_TMP/output" 2>&1 || fail "delete failed"
    check_calls delete 1
    check_calls sleep 0
    if [ "$MODE" = delete_success ]; then check_calls list 0; else check_calls list 1; fi
    echo "PASS: certificate deletion retains its $MODE behavior"
done

# Exercise the real EXIT cleanup, including its call to the polling helper.
MODE=present
: > "$CALL_LOG"
echo 0 > "$LIST_INDEX"
TOTAL_PASSED=0
TOTAL_FAILED=0
delete_certificate_with_retries() { return 0; }
status=0
(cleanup) > "$TEST_TMP/output" 2>&1 || status=$?
[ "$status" -eq 1 ] || fail "cleanup accepted a certificate that is still listed"
check_calls list 12
check_calls sleep 11
grep -Eq 'ERROR: .+' "$TEST_TMP/output" || fail "cleanup omitted the failure reason"
grep -q '^Results: 0 passed, 1 failed$' "$TEST_TMP/output" || fail "cleanup omitted the failure summary"
echo "PASS: EXIT cleanup also polls before reporting a remaining certificate"
