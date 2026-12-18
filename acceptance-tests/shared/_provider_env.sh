#!/bin/bash
# Resolve the local awscc provider WASM used by the acceptance harness and, for
# fixtures with a provider aws block, the sibling aws WASM (_TEST_AWS_WASM).
# Grant those exact files credential consent and accept their declared egress
# for every carina subprocess.
#
# Callers must set PROJECT_ROOT before sourcing this file. The top-level runner
# sources it after building the provider; custom suites source it through
# _helpers.sh after the provider build exists.

_TEST_AWSCC_WASM="${_TEST_AWSCC_WASM:-$PROJECT_ROOT/target/wasm32-wasip2/release/carina-provider-awscc.wasm}"
_TEST_AWS_WASM="${_TEST_AWS_WASM:-}"
_TEST_OPERATOR_TRUST_LOCAL_PROVIDER="${CARINA_TRUST_LOCAL_PROVIDER:-}"
_TEST_OPERATOR_ACCEPT_EGRESS="${CARINA_ACCEPT_EGRESS:-}"
_TEST_OPERATOR_ACCEPT_CREDENTIALS="${CARINA_ACCEPT_CREDENTIALS:-}"

PROVIDER_VERSION=$(grep '^version = ' "$PROJECT_ROOT/Cargo.toml" | head -1 | sed 's/version = "\(.*\)"/\1/')

resolve_provider_wasm_path() {
    local variable_name="$1"
    local configured_path="${!variable_name:-}"
    local provider_dir

    if [ -z "$configured_path" ]; then
        return 0
    fi

    if [[ "$configured_path" != /* ]]; then
        configured_path="$(pwd -P)/$configured_path"
    fi

    if [ ! -e "$configured_path" ]; then
        echo "ERROR: configured provider WASM does not exist ($variable_name): $configured_path" >&2
        return 1
    fi
    if [ ! -f "$configured_path" ]; then
        echo "ERROR: configured provider WASM is not a file ($variable_name): $configured_path" >&2
        return 1
    fi
    if [[ "$configured_path" != *.wasm ]]; then
        echo "ERROR: $variable_name points to a non-WASM binary: $configured_path" >&2
        echo "       Provider binaries must be .wasm components." >&2
        return 1
    fi

    provider_dir="$(cd "$(dirname "$configured_path")" && pwd -P)"
    configured_path="$provider_dir/$(basename "$configured_path")"
    if [[ "$variable_name" == CARINA_PREVIOUS_* && "$configured_path" == *:* ]]; then
        echo "ERROR: $variable_name provider WASM path contains ':' and cannot be used in CARINA_TRUST_LOCAL_PROVIDER: $configured_path" >&2
        return 1
    fi
    if [[ "$configured_path" == *,* ]]; then
        echo "ERROR: $variable_name provider WASM path contains ',' and cannot be used in CARINA_ACCEPT_CREDENTIALS or CARINA_ACCEPT_EGRESS: $configured_path" >&2
        return 1
    fi
    printf -v "$variable_name" '%s' "$configured_path"
}

export_local_provider_trust() {
    local variable_name configured_path
    local accepted_sources=""
    local grants=""
    local credential_sources=""

    for variable_name in _TEST_AWSCC_WASM _TEST_AWS_WASM CARINA_PREVIOUS_PROVIDER_WASM; do
        resolve_provider_wasm_path "$variable_name" || return 1
    done

    for variable_name in _TEST_AWSCC_WASM _TEST_AWS_WASM CARINA_PREVIOUS_PROVIDER_WASM; do
        configured_path="${!variable_name:-}"
        if [ -n "$configured_path" ]; then
            if [[ "$variable_name" == CARINA_PREVIOUS_* ]]; then
                # Previous-release carina still requires legacy AWS-family trust.
                grants="${grants:+$grants:}$configured_path=aws"
            else
                credential_sources="${credential_sources:+$credential_sources,}file://$configured_path"
            fi
            accepted_sources="${accepted_sources:+$accepted_sources,}file://$configured_path"
        fi
    done

    CARINA_TRUST_LOCAL_PROVIDER="$_TEST_OPERATOR_TRUST_LOCAL_PROVIDER"
    if [ -n "$grants" ]; then
        CARINA_TRUST_LOCAL_PROVIDER="${CARINA_TRUST_LOCAL_PROVIDER}${CARINA_TRUST_LOCAL_PROVIDER:+:}$grants"
    fi
    CARINA_ACCEPT_CREDENTIALS="${_TEST_OPERATOR_ACCEPT_CREDENTIALS}${_TEST_OPERATOR_ACCEPT_CREDENTIALS:+,}$credential_sources"
    CARINA_ACCEPT_EGRESS="${_TEST_OPERATOR_ACCEPT_EGRESS}${_TEST_OPERATOR_ACCEPT_EGRESS:+,}$accepted_sources"
    export CARINA_ACCEPT_EGRESS CARINA_ACCEPT_CREDENTIALS CARINA_TRUST_LOCAL_PROVIDER
}

# resolve_sibling_base comes from _helpers.sh.
ensure_aws_wasm() {
    if [ -z "${_TEST_AWS_WASM:-}" ]; then
        _TEST_AWS_WASM="${SIBLING_BASE:-$(resolve_sibling_base)}/carina-provider-aws/target/wasm32-wasip2/release/carina-provider-aws.wasm"
    fi
    export_local_provider_trust
}

_inject_provider_source_filter() {
    local args=(
        -e '/^provider awscc {/a\
  source = "file://'"$_TEST_AWSCC_WASM"'"\
  version = "'"$PROVIDER_VERSION"'"'
    )
    # Direct callers without an aws WASM must leave aws provider blocks unchanged.
    if [ -n "$_TEST_AWS_WASM" ]; then
        args+=(
            -e '/^provider aws {/a\
  source = "file://'"$_TEST_AWS_WASM"'"'
        )
    fi
    sed "${args[@]}"
}

# inject_provider_source: Create a temporary directory containing a .crn file
# with the local awscc provider source/version and aws provider source injected
# and assign it to a caller variable.
# Args: original_crn_file output_variable
inject_provider_source() {
    local original="$1"
    local output_variable="$2"
    local tmp_dir

    if grep -q '^provider aws {' "$original"; then
        ensure_aws_wasm || return 1
    fi

    tmp_dir=$(mktemp -d) || return 1

    if ! _inject_provider_source_filter < "$original" > "$tmp_dir/main.crn"; then
        rm -rf "$tmp_dir"
        return 1
    fi

    printf -v "$output_variable" '%s' "$tmp_dir"
}

export_local_provider_trust || {
    return 1 2>/dev/null || exit 1
}
