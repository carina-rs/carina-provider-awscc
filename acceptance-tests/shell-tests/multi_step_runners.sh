#!/bin/bash
# Exercise the real multi-step runner control flow with stubbed dependencies.
# AWS and carina are fakes; no network or builds are needed.
# Optional arguments: suite substring, exact failure scenario.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SUITE_FILTER="${1:-}"
SCENARIO_FILTER="${2:-}"
TEST_TMP="$(mktemp -d)"
trap 'rm -rf "$TEST_TMP"' EXIT
export TEST_TMP
mkdir -p "$TEST_TMP/acceptance-tests/shared/bin" "$TEST_TMP/bin"
cp "$SCRIPT_DIR/../shared/_previous_release.sh" "$TEST_TMP/acceptance-tests/shared/_previous_release.sh"
cp "$SCRIPT_DIR/../shared/_account_creds.sh" "$TEST_TMP/acceptance-tests/shared/_account_creds.sh"
cp "$SCRIPT_DIR/../shared/bin/"* "$TEST_TMP/acceptance-tests/shared/bin/"
export AWS_PROFILE=offline-test

cat > "$TEST_TMP/acceptance-tests/shared/_helpers.sh" <<'STUB'
source "$TEST_TMP/acceptance-tests/shared/_previous_release.sh"
CARINA_BIN="$TEST_TMP/carina-stub"
carina_install_account_creds_shim
ACTIVE_WORK_DIR=""
INJECTION_INDEX=0
REGISTRATION_INDEX=0

in_cleanup() {
    case " ${FUNCNAME[*]} " in
        *" destroy_work_dir "*|*" cleanup_single "*) return 0 ;;
        *) return 1 ;;
    esac
}

inject_provider_source() {
    if [ -z "$ACTIVE_WORK_DIR" ]; then
        echo attempt >> "$CASE_LOG"
    fi
    if [ "$FAIL_AT" = injection ] ||
       { [ "$FAIL_AT" = swap ] && [ -n "$ACTIVE_WORK_DIR" ]; }; then
        return 1
    fi
    INJECTION_INDEX=$((INJECTION_INDEX + 1))
    local generated_dir="$CASE_DIR/injected-$INJECTION_INDEX"
    mkdir -p "$generated_dir"
    printf '%s\n' "$1" > "$generated_dir/main.crn"
    printf -v "$2" '%s' "$generated_dir"
}

register_acceptance_work_dir() {
    [ "$FAIL_AT" != registration ] || return 1
    REGISTRATION_INDEX=$((REGISTRATION_INDEX + 1))
    local registered_dir="$CASE_DIR/work-$REGISTRATION_INDEX"
    mkdir -p "$registered_dir"
    command cp "$2" "$registered_dir/main.crn"
    printf -v "$3" '%s' "$registered_dir"
}

prepare_work_dir() {
    if in_cleanup; then
        [ "$FAIL_AT" != cleanup_swap ] || return 1
        # Isolate each single-step swap so neither failure guard is redundant.
        if [[ "$FAIL_AT" == cleanup_single_swap[12] ]] &&
           [[ " ${FUNCNAME[*]} " == *" cleanup_single "* ]]; then
            local index=0
            [ ! -f "$1/cleanup-swap-index" ] || index=$(<"$1/cleanup-swap-index")
            index=$((index + 1))
            echo "$index" > "$1/cleanup-swap-index"
            if [ "$FAIL_AT" = "cleanup_single_swap$index" ]; then
                echo "single_swap_failure:$index" >> "$CASE_LOG"
                return 1
            fi
            echo "single_swap_success:$index" >> "$CASE_LOG"
        fi
        if [ "$FAIL_AT" = cleanup_restore_swap ] &&
           [[ " ${FUNCNAME[*]} " == *" destroy_work_dir "* ]]; then
            local index=0
            [ ! -f "$1/cleanup-swap-index" ] || index=$(<"$1/cleanup-swap-index")
            index=$((index + 1))
            echo "$index" > "$1/cleanup-swap-index"
            if [ "$index" -eq 2 ]; then
                echo restore_swap_failure >> "$CASE_LOG"
                return 1
            fi
            echo cleanup_swap_success >> "$CASE_LOG"
        fi
        return 0
    fi
    if [ "$FAIL_AT" = swap ] && [ -f "$1/initialized" ]; then
        return 1
    fi
    if [ ! -f "$1/initialized" ]; then
        "$CARINA_BIN" init || return 1
        touch "$1/initialized"
    fi
}

carina_state_identifiers() {
    local index=0
    [ ! -f "$1/identifier-index" ] || index=$(<"$1/identifier-index")
    index=$((index + 1))
    echo "$index" > "$1/identifier-index"
    [ "$FAIL_AT" != "ids$index" ] || return 1
    if [ "$SUITE" = create_before_destroy ]; then
        [ "$FAIL_AT" != identifiers ] || index=1
        echo "stub-id-$index"
    elif [ "$FAIL_AT" = identifiers ]; then
        echo "stub-id-$index"
    else
        echo stub-id
    fi
}

carina_state_json() {
    [ "$FAIL_AT" != state ] || return 1
    if [ "$SUITE" = create_before_destroy ] && [[ "$(<"$1/main.crn")" == *iam_role_step* ]]; then
        local index
        local name
        local json
        index=$(<"$1/.apply-index")
        printf -v name 'carina-acc-test-cbd-role-%08x' "$index"
        case "$FAIL_AT" in
            role_name_unchanged) name=carina-acc-test-cbd-role-00000001 ;;
            role_name_short) name=carina-acc-test-cbd-role-0123456 ;;
            role_name_long) name=carina-acc-test-cbd-role-012345678 ;;
            role_name_nonhex) name=carina-acc-test-cbd-role-0123456g ;;
            role_name_uppercase) name=carina-acc-test-cbd-role-0123456A ;;
            role_name_leading) name=xcarina-acc-test-cbd-role-01234567 ;;
            role_name_trailing) name=carina-acc-test-cbd-role-01234567x ;;
            role_name_newline) name=$'carina-acc-test-cbd-role-01234567\n' ;;
        esac
        json=$(jq -n --arg name "$name" \
            '{resources: [{resource_type: "iam.Role", current: {attributes: {role_name: $name}}}]}')
        case "$FAIL_AT" in
            role_name_missing) jq 'del(.resources[0].current.attributes.role_name)' <<< "$json" ;;
            role_name_duplicate) jq '.resources += .resources' <<< "$json" ;;
            role_name_absent) echo '{"resources":[]}' ;;
            *) echo "$json" ;;
        esac
        return
    fi
    echo '{"resources":[{"resource_type":"ec2.Vpc","current":{"attributes":{"cidr_block":"10.201.0.0/16"}}}]}'
}

release_acceptance_work_dir() {
    echo release >> "$CASE_LOG"
    [ "$FAIL_AT" != release ] || return 1
    rm -rf "$1"
}

cp() {
    if in_cleanup; then
        [ "$FAIL_AT" != cleanup_copy ] || return 1
    else
        [ "$FAIL_AT" != copy ] || return 1
    fi
    command cp "$@"
}
STUB

# Keep the actual shared plan, cleanup and identifier-failure helpers in the test.
awk '
    /^(carina_plan_detailed|carina_plan_text|cleanup_registered_work_dir|handle_identifier_read_failure)\(\) \{/ { copying = 1 }
    copying { print }
    copying && /^\}/ { copying = 0 }
' "$SCRIPT_DIR/../shared/_helpers.sh" >> "$TEST_TMP/acceptance-tests/shared/_helpers.sh"

cat > "$TEST_TMP/carina-stub" <<'STUB'
#!/bin/bash
[ -z "${AWS_PROFILE+x}${AWS_DEFAULT_PROFILE+x}${AWS_SECURITY_TOKEN+x}" ] || exit 80
[ "${AWS_ACCESS_KEY_ID:-}" = ASIAFAKEFAKEFAKEFAKE ] || exit 81
[ "${AWS_SECRET_ACCESS_KEY:-}" = FAKESECRETVALUE0123456789 ] || exit 82
[ "${AWS_SESSION_TOKEN:-}" = FAKESESSIONTOKEN ] || exit 83
[ "${AWS_CONFIG_FILE:-}" = /dev/null ] || exit 84
[ "${AWS_SHARED_CREDENTIALS_FILE:-}" = /dev/null ] || exit 84
echo "$1" >> "$CASE_LOG"
case "$1" in
    init) [ "$FAIL_AT" != init ] ;;
    apply|plan)
        command_name="$1"
        if [ "$command_name" = plan ]; then
            [ "${CARINA_WASI_HTTP_TRACE:-}" = 1 ] || exit 85
            echo 'trace [awscc] carina-wasi-http-trace method=POST uri=https://cloudcontrolapi.example.invalid/ status=400 body_out=42' >&2
        fi
        index=0
        [ ! -f ".$command_name-index" ] || index=$(<".$command_name-index")
        index=$((index + 1))
        echo "$index" > ".$command_name-index"
        [ "$FAIL_AT" != "$command_name" ] || exit 1
        [ "$FAIL_AT" != "$command_name$index" ] || exit 1
        if [ "$command_name" = plan ] && [ "$SUITE" = create_before_destroy ] && [ "$index" -eq 2 ]; then
            [ "$FAIL_AT" != replace ] || exit 1
            [ "$FAIL_AT" = replace_marker ] || echo '1 to replace; must be replaced'
            exit 2
        fi
        [ "$command_name" != plan ] || [ "$FAIL_AT" != plan_changes ] || exit 2
        if [ "$command_name" = plan ] && [ -f "${STUB_PLAN_OUTPUT:-}" ]; then
            # Interleave HTTP events inside/after strict known-diff and update plans.
            awk '
                { print }
                /^Execution Plan:/ { print "carina-wasi-http-trace method=POST status=200 body_out=42" }
                /^Plan:/ { print "trace [awscc] carina-wasi-http-trace method=POST status=400 body_out=42" }
            ' "$STUB_PLAN_OUTPUT"
            exit 2
        fi
        ;;
    destroy) [ "$FAIL_AT" != cleanup ] && [ "$FAIL_AT" != destroy ] ;;
    *) echo "Unexpected carina command: $*" >&2; exit 64 ;;
esac
STUB
chmod +x "$TEST_TMP/carina-stub"

cat > "$TEST_TMP/bin/aws" <<'STUB'
#!/bin/bash
printf '%s\n' "$*" >> "$TEST_TMP/aws.log"
[ "$*" = 'configure export-credentials --profile offline-test --format env' ] || exit 64
printf '%s\n' 'export AWS_ACCESS_KEY_ID=ASIAFAKEFAKEFAKEFAKE' \
    'export AWS_SECRET_ACCESS_KEY=FAKESECRETVALUE0123456789' \
    'export AWS_SESSION_TOKEN=FAKESESSIONTOKEN'
STUB
chmod +x "$TEST_TMP/bin/aws"
# Exercise the external timeout branch: it can execute a shim, but not a function.
cat > "$TEST_TMP/bin/timeout" <<'STUB'
#!/bin/bash
[[ "$1" =~ ^[0-9]+$ ]] || exit 64
shift
[ -x "$1" ] || exit 65
exec "$@"
STUB
chmod +x "$TEST_TMP/bin/timeout"
export PATH="$TEST_TMP/bin:$PATH"

fail() {
    echo "FAIL: $SUITE ($FAIL_AT): $*" >&2
    cat "$CASE_DIR/output" >&2
    exit 1
}

for SUITE in tag_deletion attribute_removal in_place_update create_before_destroy simhash_update; do
    [ -z "$SUITE_FILTER" ] || [[ "$SUITE" == *"$SUITE_FILTER"* ]] || continue
    export SUITE
    runner_dir="$TEST_TMP/acceptance-tests/$SUITE"
    mkdir -p "$runner_dir"
    cp "$SCRIPT_DIR/../$SUITE/"*.crn "$runner_dir/"
    cp "$SCRIPT_DIR/../$SUITE/run.sh" "$runner_dir/run.sh"
    case "$SUITE" in
        tag_deletion) expected=8; destroy_attempts=16 ;;
        attribute_removal) expected=3; destroy_attempts=12 ;;
        in_place_update) expected=20; destroy_attempts=80 ;;
        create_before_destroy) expected=3; destroy_attempts=6 ;;
        simhash_update) expected=2; destroy_attempts=6 ;;
    esac
    scenarios="none injection registration init apply apply2 plan plan_changes copy swap cleanup release"
    case "$SUITE" in
        attribute_removal|in_place_update|simhash_update) scenarios="$scenarios cleanup_copy cleanup_swap cleanup_restore_swap" ;;
    esac
    if [ "$SUITE" = simhash_update ]; then
        scenarios="$scenarios cleanup_single_swap1 cleanup_single_swap2"
    fi
    case "$SUITE" in
        in_place_update|create_before_destroy|simhash_update) scenarios="$scenarios ids1 ids2 identifiers" ;;
    esac
    if [ "$SUITE" = create_before_destroy ]; then
        scenarios="$scenarios replace replace_marker state plan3"
        scenarios="$scenarios role_name_unchanged role_name_short role_name_long role_name_nonhex role_name_uppercase role_name_leading role_name_trailing role_name_newline role_name_missing role_name_duplicate role_name_absent"
    else
        scenarios="$scenarios plan2"
    fi

    for FAIL_AT in $scenarios; do
        [ -z "$SCENARIO_FILTER" ] || [ "$FAIL_AT" = "$SCENARIO_FILTER" ] || continue
        export FAIL_AT
        export CASE_DIR="$TEST_TMP/$SUITE-$FAIL_AT"
        export CASE_LOG="$CASE_DIR/commands"
        mkdir -p "$CASE_DIR"
        : > "$CASE_LOG"
        expected_failed=$expected
        case "$FAIL_AT" in
            none) expected_failed=0 ;;
            state) expected_failed=2 ;;
            role_name_*) expected_failed=1 ;;
            ids1|ids2|identifiers|apply2|plan2)
                [ "$SUITE" != simhash_update ] || expected_failed=1
                ;;
            cleanup_restore_swap|cleanup_single_swap1|cleanup_single_swap2)
                [ "$SUITE" != simhash_update ] || expected_failed=1
                ;;
        esac
        status=0
        bash "$runner_dir/run.sh" > "$CASE_DIR/output" 2>&1 || status=$?
        expected_status=1
        [ "$expected_failed" -ne 0 ] || expected_status=0
        [ "$status" -eq "$expected_status" ] || fail "expected exit $expected_status, got $status"
        [ "$(grep -c '^attempt$' "$CASE_LOG")" -eq "$expected" ] || fail "did not attempt every test"
        grep -Eq "^Total: [0-9]+ passed, $expected_failed failed$" "$CASE_DIR/output" ||
            fail "missing summary or incorrect failure count"
        if [ "$FAIL_AT" = injection ]; then
            failure_lines=$(grep -Ec '^  step1: inject provider source \([^)]+\)[[:space:]]+FAIL$' "$CASE_DIR/output" || true)
            [ "$failure_lines" -eq "$expected" ] || fail "missing named provider-source injection failures"
        fi
        case "$SUITE:$FAIL_AT" in
            tag_deletion:swap|tag_deletion:copy|create_before_destroy:swap|create_before_destroy:copy)
                failure_lines=$(grep -Ec '^  step2: swap config[[:space:]]+FAIL$' "$CASE_DIR/output" || true)
                [ "$failure_lines" -eq "$expected" ] || fail "missing named step2 config swap failures"
                ;;
        esac

        expected_destroy=$destroy_attempts
        expected_release=$expected
        case "$FAIL_AT" in
            injection|registration) expected_destroy=0; expected_release=0 ;;
            init)
                case "$SUITE" in tag_deletion|create_before_destroy) expected_destroy=0 ;; esac
                ;;
            cleanup|cleanup_copy|cleanup_swap) expected_release=0 ;;
            cleanup_restore_swap|cleanup_single_swap1|cleanup_single_swap2)
                expected_release=0
                [ "$SUITE" != simhash_update ] || expected_release=1
                ;;
        esac
        actual_destroy=$(grep -c '^destroy$' "$CASE_LOG" || true)
        actual_release=$(grep -c '^release$' "$CASE_LOG" || true)
        [ "$actual_destroy" -eq "$expected_destroy" ] ||
            fail "expected $expected_destroy cleanup attempts, got $actual_destroy"
        [ "$actual_release" -eq "$expected_release" ] ||
            fail "expected $expected_release registry releases, got $actual_release"
        if [ "$FAIL_AT" = cleanup_restore_swap ]; then
            restore_attempts=$expected
            [ "$SUITE" != simhash_update ] || restore_attempts=1
            [ "$(grep -c '^restore_swap_failure$' "$CASE_LOG")" -eq "$restore_attempts" ] ||
                fail "did not fail exactly one step1 restore swap per multi-step test"
            [ "$(grep -c '^cleanup_swap_success$' "$CASE_LOG")" -eq "$((restore_attempts * 3))" ] ||
                fail "step2 swaps or cleanup retries failed unexpectedly"
        fi
        case "$FAIL_AT" in
            cleanup_single_swap1|cleanup_single_swap2)
                for swap_index in 1 2; do
                    swap_result=success
                    [ "$FAIL_AT" != "cleanup_single_swap$swap_index" ] || swap_result=failure
                    [ "$(grep -c "^single_swap_$swap_result:$swap_index$" "$CASE_LOG" || true)" -eq 1 ] ||
                        fail "single-step cleanup did not isolate swap $swap_index ($swap_result)"
                done
                ;;
        esac
        if find "$CASE_DIR" -type d -name 'injected-*' | grep -q .; then
            fail "temporary provider injection directory leaked"
        fi
        echo "PASS: $SUITE counts $FAIL_AT failures, attempts every test, and cleans up"
    done
done

# The OIDC suite uses the same real top-level calls and counters.
# Keep the real ACM list assertion to exercise polling from the main flow.
# Stub the other AWS/OpenSSL dependencies, leaving step wrappers, fixture
# installation, plans, cleanup, summaries, and exit decisions intact.
cat >> "$TEST_TMP/acceptance-tests/shared/_helpers.sh" <<'STUB'
aws() {
    case "$*" in
        'acm list-certificates '*)
            echo acm_list >> "$CASE_LOG"
            local index=0
            [ ! -f "$CASE_DIR/acm-list-index" ] || index=$(<"$CASE_DIR/acm-list-index")
            index=$((index + 1))
            echo "$index" > "$CASE_DIR/acm-list-index"
            if [ "$FAIL_AT" = certificate_delayed ] && [ "$index" -le 3 ]; then
                printf '{"CertificateSummaryList":[{"CertificateArn":"%s"}]}\n' "$CERTIFICATE_ARN"
            else
                echo '{"CertificateSummaryList":[]}'
            fi
            ;;
        *) echo "Unexpected AWS CLI invocation: $*" >&2; return 64 ;;
    esac
}
sleep() {
    [ "$1" = 5 ] || return 64
    echo sleep >> "$CASE_LOG"
}
stub_dependency() {
    local name="$1"
    shift
    echo "$name" >> "$CASE_LOG"
    [ "$FAIL_AT" != "$name" ] || return 1
    case "$name" in
        plan_in_place_update)
            if [ -n "${STUB_STEP2_PLAN_OUTPUT:-}" ]; then
                STUB_PLAN_OUTPUT="$STUB_STEP2_PLAN_OUTPUT" real_plan_in_place_update "$@"
            fi
            ;;
        import_certificate)
            echo 'arn:aws:acm:ap-northeast-1:000000000000:certificate/stub' > "$CERT_TEMP_DIR/certificate-arn"
            ;;
        assert_updated_listener) echo stub-listener > "$CERT_TEMP_DIR/listener-arn" ;;
    esac
}
STUB

SUITE=elasticloadbalancingv2_listener_oidc
if [ -z "$SUITE_FILTER" ] || [[ "$SUITE" == *"$SUITE_FILTER"* ]]; then
    export SUITE
    runner_dir="$TEST_TMP/acceptance-tests/$SUITE"
    mkdir -p "$runner_dir"
    cp "$SCRIPT_DIR/../$SUITE/"*.crn "$runner_dir/"
    overrides="generate_certificate import_certificate assert_updated_listener assert_listener_gone assert_load_balancer_gone assert_target_group_gone delete_certificate_with_retries plan_in_place_update"
    # Retain the real step2 plan under an alias for fixture-driven scenarios.
    # shellcheck disable=SC2016
    awk -v overrides="$overrides" '
        BEGIN {
            count = split(overrides, names, " ")
            for (i = 1; i <= count; i++) replace[names[i]] = 1
        }
        /^[a-z_]+\(\) \{/ {
            name = $1
            sub(/\(\)$/, "", name)
            if (name in replace) {
                print name "() { stub_dependency " name " \"$@\"; }"
                if (name == "plan_in_place_update") {
                    print "real_" $0
                    next
                }
                skipping = 1
                next
            }
        }
        skipping && /^\}/ { skipping = 0; next }
        !skipping { print }
    ' "$SCRIPT_DIR/../$SUITE/run.sh" > "$runner_dir/run.sh"

    scenarios="none registration init apply plan release injection swap destroy plan_in_place_update assert_updated_listener generate_certificate import_certificate certificate_delayed"
    scenarios="$scenarios plan_known_4469 plan_known_4469_reordered plan_unexpected_diff plan_other_attribute plan_two_resources"
    scenarios="$scenarios step2_real_plan step2_default_removal step2_extra_change step2_no_header"
    for FAIL_AT in $scenarios; do
        [ -z "$SCENARIO_FILTER" ] || [ "$FAIL_AT" = "$SCENARIO_FILTER" ] || continue
        export FAIL_AT
        export CASE_DIR="$TEST_TMP/$SUITE-$FAIL_AT"
        export CASE_LOG="$CASE_DIR/commands"
        mkdir -p "$CASE_DIR"
        : > "$CASE_LOG"
        expected_failed=1
        expected_plans=2
        expected_applies=2
        expected_destroy=1
        case "$FAIL_AT" in
            none|certificate_delayed|plan_known_4469|plan_known_4469_reordered) expected_failed=0 ;;
            step2_*)
                expected_plans=3
                [ "$FAIL_AT" != step2_real_plan ] || expected_failed=0
                ;;
            injection|registration|generate_certificate|import_certificate)
                expected_plans=0; expected_applies=0; expected_destroy=0 ;;
            apply) expected_failed=$expected_applies ;;
            plan|plan_unexpected_diff|plan_other_attribute|plan_two_resources) expected_failed=$expected_plans ;;
            destroy) expected_destroy=3 ;;
        esac
        case "$FAIL_AT" in
            step2_*)
                cat > "$CASE_DIR/step2-plan" <<'PLAN'
Execution Plan:

  ~ awscc.elasticloadbalancingv2.LoadBalancer alb
      load_balancer_attributes:
        ~ {value: '120' → '180', # (1 unchanged field hidden)}
      # (7 unchanged attributes hidden)
        │
        └─ ~ awscc.elasticloadbalancingv2.Listener awscc_elasticloadbalancingv2_listener_02111389
              ssl_policy: 'ELBSecurityPolicy-TLS13-1-2-2021-06' → 'ELBSecurityPolicy-TLS13-1-2-Res-2021-06'
              # (5 unchanged attributes hidden)
              │
              └─ ~ awscc.elasticloadbalancingv2.TargetGroup target_group
                    target_group_attributes:
                      ~ {value: '60' → '90', # (1 unchanged field hidden)}
                    # (8 unchanged attributes hidden)

Plan: 0 to add, 3 to change, 0 to destroy.
PLAN
                awk -v scenario="$FAIL_AT" '
                    scenario == "step2_no_header" && $0 == "Execution Plan:" { sub(/$/, " ") }
                    { print }
                    (scenario == "step2_default_removal" || scenario == "step2_no_header") &&
                        $0 == "        ~ {value: \047120\047 → \047180\047, # (1 unchanged field hidden)}" {
                        print "        - {key: \047routing.http2.enabled\047, value: \047true\047}"
                    }
                    scenario == "step2_extra_change" && /^              ssl_policy:/ {
                        print "              listener_attributes: \047x\047 → \047y\047"
                    }
                ' "$CASE_DIR/step2-plan" > "$CASE_DIR/step2-plan-output"
                export STUB_STEP2_PLAN_OUTPUT="$CASE_DIR/step2-plan-output"
                ;;
            plan_known_4469|plan_known_4469_reordered|plan_unexpected_diff|plan_two_resources)
                cat > "$CASE_DIR/known-plan" <<'PLAN'
Refreshing state...
  ✓ awscc.ec2.Vpc vpc took 0.8s
Execution Plan:

  ~ awscc.elasticloadbalancingv2.Listener awscc_elasticloadbalancingv2_listener_02111389
      default_actions:
          {order: 2, target_group_arn: 'arn:aws:elasticloadbalancing:ap-northeast-1:000000000000:targetgroup/x/abc', type: forward}
        ~ {
            authenticate_oidc_config:
              + client_secret: (secret)
            # (2 unchanged fields hidden)
          }
      # (5 unchanged attributes hidden)

Plan: 0 to add, 1 to change, 0 to destroy.
PLAN
                awk -v scenario="$FAIL_AT" '
                    scenario == "plan_known_4469_reordered" && /^          \{order: / {
                        forward = $0
                        next
                    }
                    scenario == "plan_two_resources" && /^Plan:/ {
                        print "  ~ awscc.elasticloadbalancingv2.TargetGroup target_group"
                        print "      tags:"
                        print "        + Owner: \047x\047"
                        sub(/1 to change/, "2 to change")
                    }
                    { print }
                    scenario == "plan_known_4469_reordered" && /^          \}$/ { print forward }
                    scenario == "plan_unexpected_diff" && /^              \+ client_secret:/ {
                        print "              ~ issuer: \047https://a.example.com\047 → \047https://b.example.com\047"
                    }
                ' "$CASE_DIR/known-plan" > "$CASE_DIR/plan-output"
                export STUB_PLAN_OUTPUT="$CASE_DIR/plan-output"
                ;;
            plan_other_attribute)
                cat > "$CASE_DIR/plan-output" <<'PLAN'
Execution Plan:

  ~ awscc.elasticloadbalancingv2.Listener awscc_elasticloadbalancingv2_listener_02111389
      ssl_policy: 'A' → 'B'

Plan: 0 to add, 1 to change, 0 to destroy.
PLAN
                export STUB_PLAN_OUTPUT="$CASE_DIR/plan-output"
                ;;
        esac
        status=0
        bash "$runner_dir/run.sh" > "$CASE_DIR/output" 2>&1 || status=$?
        unset STUB_PLAN_OUTPUT STUB_STEP2_PLAN_OUTPUT
        expected_status=1
        [ "$expected_failed" -ne 0 ] || expected_status=0
        [ "$status" -eq "$expected_status" ] || fail "expected exit $expected_status, got $status"
        grep -Eq "^(Total|Results): [0-9]+ passed, $expected_failed failed$" "$CASE_DIR/output" ||
            fail "missing summary or incorrect failure count"
        case "$FAIL_AT" in
            plan_in_place_update|step2_*)
                expected_step=FAIL
                [ "$FAIL_AT" != step2_real_plan ] || expected_step=OK
                grep -Eq "^  step2: plan in-place listener, ALB and target group updates[[:space:]]+$expected_step$" "$CASE_DIR/output" ||
                    fail "expected named step2 plan step to $expected_step"
                ;;
            plan_known_4469|plan_known_4469_reordered)
                [ "$(grep -Ec '^  plan-verify[[:space:]]+OK \(known failure only: carina#4469\)$' "$CASE_DIR/output" || true)" -eq 2 ] ||
                    fail "expected both plan-verify steps to accept only the known carina#4469 diff"
                ;;
            plan_unexpected_diff|plan_other_attribute|plan_two_resources)
                [ "$(grep -Ec '^  plan-verify[[:space:]]+FAIL \(unexpected diff\)$' "$CASE_DIR/output" || true)" -eq 2 ] ||
                    fail "expected both plan-verify steps to reject unexpected diffs"
                ;;
        esac
        if [ "$FAIL_AT" = injection ]; then
            grep -Eq '^  step1: inject provider source[[:space:]]+FAIL$' "$CASE_DIR/output" ||
                fail "missing named provider-source injection failure"
        fi
        if [ "$FAIL_AT" = certificate_delayed ]; then
            grep -Eq '^  assert: certificate is gone[[:space:]]+OK$' "$CASE_DIR/output" ||
                fail "main-flow certificate assertion did not tolerate ACM list delay"
            [ "$(grep -c '^acm_list$' "$CASE_LOG" || true)" -eq 4 ] ||
                fail "main-flow certificate assertion did not poll until ACM stopped listing the certificate"
            [ "$(grep -c '^sleep$' "$CASE_LOG" || true)" -eq 3 ] ||
                fail "main-flow certificate assertion did not wait between ACM checks"
        fi
        for command_name in plan apply destroy; do
            case "$command_name" in
                plan) expected_commands=$expected_plans ;;
                apply) expected_commands=$expected_applies ;;
                destroy) expected_commands=$expected_destroy ;;
            esac
            actual_commands=$(grep -c "^$command_name$" "$CASE_LOG" || true)
            [ "$actual_commands" -eq "$expected_commands" ] ||
                fail "expected $expected_commands $command_name attempts, got $actual_commands"
        done
        if find "$CASE_DIR" -type d -name 'injected-*' | grep -q .; then
            fail "temporary provider injection directory leaked"
        fi
        echo "PASS: $SUITE counts $FAIL_AT failures and completes later checks and cleanup"
    done
fi
