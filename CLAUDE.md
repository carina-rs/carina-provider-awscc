# CLAUDE.md

This file provides guidance to Claude Code when working with the carina-provider-awscc repository.

## Repository Overview

This is the AWS Cloud Control provider for [Carina](https://github.com/carina-rs/carina), split out as a standalone repository. It uses the AWS Cloud Control API to manage resources via CloudFormation resource type schemas. It depends on carina-core, carina-plugin-sdk, and carina-provider-protocol via git dependencies from the main carina repository. `carina-aws-types` is owned by `carina-provider-aws` and consumed here as a git dependency.

## Build and Test Commands

Use rustup 1.28.0+ and run `rustup toolchain install`; rustup reads the pinned
toolchain, components, and targets from `rust-toolchain.toml` for local builds and
CI. Keep `.github/wasm-toolchain` equal to its channel for provider-release.

```bash
# Build
cargo build

# Run all tests
cargo test

# Build WASM target
cargo build -p carina-provider-awscc --target wasm32-wasip2 --release

# Run clippy
cargo clippy -- -D warnings

# Format check
cargo fmt --check
```

### AWS Authentication

WASM providers use base credentials resolved by the Carina host's standard AWS
credential chain. Named profiles and SSO work through the host; select a profile
with `AWS_PROFILE`. `HostCredentialsSource` requests current credentials and expiry
on each lookup. `carina_aws_types::load_sdk_config(region, timeout, retry,
diagnostics, Option<AwsCredentialsSource>)` returns an `AwsSdkConfig` carrying the
provider session's `ProviderDiagnostics`. Native factories obtain diagnostics from
their `ProviderSession`; WASM exports obtain the guest runtime's handle. Never use
a global diagnostics handle.

On WASM, `AwsSdkParts` pairs the registering credentials provider with its HTTP
transport. Registration must succeed before each credential generation can reach
the signer, including explicit overrides and `GuardedAssumeRoleProvider` results.
`AwsCredentialsSource` accepts complete `Credentials`, `HostCredentialsSource`,
`GuardedAssumeRoleProvider`, or a refreshing async callback. Complete credentials
retain expiry, account ID, provider name and feature metadata. Never install a
raw signing credentials provider in production code. `AwsSdkConfig::with_source`,
`in_region` and `with_policy` preserve the registration policy and diagnostics;
guarded service clients and AssumeRole require this shared configuration.

Carina never starts an interactive login. When an SSO session has expired, run
`aws sso login --profile <profile>` and retry. Service regions remain explicit
provider configuration, defaulting to `ap-northeast-1`.

Native production uses the AWS SDK's default credential chain. Offline tests
inject synthetic credentials and emulator transports with
`BoundedSdkConfig::for_test`, backed by the native-only `AwsSdkConfig::for_test`.
The `test-utils` features belong only in dev-dependencies.

### Provider diagnostics

Protocol 25 diagnostics use `ProviderDiagnostics::emit` with typed failures,
diagnostics or candidate values. Preserve error types and causes through the
SDK boundary. `ResendGuard::new` requires the idempotency lookup and the session
diagnostics handle. Guest stdout/stderr are discarded by the host; do not use
print macros or logging as guest diagnostic exits. Use `panic_diagnostic` /
`expect_diagnostic` for typed panic payloads.

## Crate Structure

- **carina-provider-awscc**: The AWSCC provider implementation. Includes a `codegen` binary for generating resource definitions from CloudFormation schemas. Builds as both a native binary and a WASM component.
- **carina-aws-types**: SDK and runtime support owned by `carina-provider-aws` and consumed here as a rev-pinned git dependency. AWSCC owns its schema type definitions and the `awscc` namespace.

## Dependencies on carina (main repo)

This repository depends on crates from `github.com/carina-rs/carina`:
- `carina-core` — Core types, parser, traits
- `carina-plugin-sdk` — Plugin SDK for building providers
- `carina-provider-protocol` — Protocol definitions for provider communication

These are specified as `git` dependencies in `Cargo.toml`. For local development, you can override them in `.cargo/config.toml`:

```toml
[patch."https://github.com/carina-rs/carina"]
carina-core = { path = "../carina/carina-core" }
carina-plugin-sdk = { path = "../carina/carina-plugin-sdk" }
carina-provider-protocol = { path = "../carina/carina-provider-protocol" }
```

`carina-aws-types` is **not** a main-repo dependency — it is owned by
`carina-provider-aws` and consumed here as a rev-pinned git dependency. Its
upstream revision must use the same `carina-core` revision as this workspace.

SDK service types and guarded handles come from `carina_aws_types::sdk`; use the
same re-exports in tests. Construct clients through the guarded handles using
`BoundedSdkConfig`, and use `GuardedAssumeRoleProvider` for role credentials.
Do not add direct `aws-sdk-*` or `aws-config` dependencies. See
[`CODEGEN.md`](CODEGEN.md#sdk-access) for feature selection and SDK access rules.

## Code Generation

Resource definitions are generated from CloudFormation resource type schemas:

```bash
cargo run --bin codegen -- <schema-path>
```

### Failed-create ownership

Review primaryIdentifier origins when generating or changing a resource. Follow
[Create identifier ownership](CODEGEN.md#create-identifier-ownership). New
read-only identifier components default to RequestDerived and supply no ownership
evidence. Only explicit (CFN type, attribute) entries in
service_issued_primary_identifiers in
[codegen.rs](carina-provider-awscc/src/bin/codegen.rs) are ServiceIssued. An entry
is allowed only when the caller supplies nothing at create that is a natural key
or a unique tuple, leaving nothing an idempotent or duplicate-detecting create
could match to an existing resource. All other read-only identifiers remain
RequestDerived without evidence. Each entry's comment states the caller inputs
and why none is a key, ending with `not measured on AWS`. Identifier shape, a
generated suffix, or documentation claiming duplicate rejection is insufficient.
The codegen test rejects entries that no longer name a cached read-only primary
identifier component. The allow-list replaces the identifier snapshot.

A FAILED/CANCEL_COMPLETE identifier or an issued handle alone does not authorize
state recording. The provider requires a service-issued identifier component
(W1), an omitted Request component (W1), or a matching not-found pre-read (W2).
For eligible supplied Request identifiers, perform one best-effort pre-read
immediately before sending each fresh client token, including resends after a
terminal failure. W2 contains the identifier and that client token; only the
same token may use it as ownership evidence. Never-sent tokens carry no usable
W2. Unconfirmed resends keep the same client token and W2 without another pre-read.
Read errors or malformed responses supply no witness and still allow sending.
A found pre-read before the first send also allows sending.

A retry may carry the previous terminal attempt's W2 only as PriorSendWitness.
If its pre-read finds the same identifier, record that found observation without
sending another CreateResource: the earlier attempt failed, but the resource now
exists and was absent before that attempt. Without a matching prior witness,
a found pre-read still allows the resend. PriorSendWitness cannot authorize
recording after the new token's own failure.

AlreadyExists is class A for both FAILED and CANCEL_COMPLETE: it leaves no
resource and performs no failure read, including after a resend and with W1 or
W2. Keep its identifier for an error that states it already exists and was not
created by this request, with removal or import as remediation. Preserve the
AlreadyExists code and status message. Without ownership evidence, a found
failure read also names the identifier and offers removal or import; a read
error states that existence could not be checked and offers removal or import
if the resource exists. A not-found read may keep the plain failure text.
Unrecorded failures with a known identifier and class A failures are never
transient. When another terminal failure omits the identifier and no retry is
scheduled, use that failed token's W2 identifier for one recovery read; record
only if found.
An absent or failed recovery read leaves no resource. Terminal failures without
identifiers must not be preserved as in-flight requests. Keep the poll, resume,
expired-token, and issued send-failure paths on the shared ownership decision.
Tokens from main without witness fields remain readable without W2.

The allow-list contains eight components across eight types. Every read-only
component of a composite identifier needs its own entry to be ServiceIssued.
Keep one reason comment for each excluded type beside the allow-list, ending
with `not measured on AWS`. CODEGEN.md lists the eight retained entries and the
17 removed types, with their structural reasons. Subnet is the first candidate
to restore once measured; NatGateway is the second.

## Adding a Resource: Required Tests

When adding a new resource (see `CODEGEN.md` for the codegen steps), two
testing obligations apply on top of the generated schema:

### 1. Add a winterbaume CloudControl round-trip test

Every new resource must get an integration test under
`carina-provider-awscc/tests/<service>_<resource>_cloudcontrol_roundtrip.rs`
that drives the real `Provider` trait (`Provider::create` then
`Provider::read`) against an in-process winterbaume CloudControl mock
(`winterbaume_core::MockAws` + `winterbaume_cloudcontrol::CloudControlService`).

winterbaume-cloudcontrol shapes the `GetResource` read model **per registered
CloudFormation resource type**. As of winterbaume-cloudcontrol 1.0.1, the
registered set is exactly:

- `AWS::KMS::Key` - winterbaume #6, closed/shaped
- `AWS::DynamoDB::Table` - winterbaume #7, closed/shaped
- `AWS::ECS::Cluster` - winterbaume #8, closed/shaped
- `AWS::ElasticLoadBalancingV2::TargetGroup` - winterbaume #9, closed/shaped
- `AWS::ElasticLoadBalancingV2::LoadBalancer` - winterbaume #10, closed/shaped
- `AWS::ElasticLoadBalancingV2::Listener` - winterbaume #11, closed/shaped

Registered types reproduce the real AWS CloudControl schema shaping:
write-only field stripping, read-only field synthesis (for example `Arn`), and
schema-default fill-in. Unregistered types fall back to returning the
create-time `DesiredState` verbatim, which is the old mock behaviour.

The round-trip test's assertions therefore depend on whether the resource is in
that shaping registry.

For a **registered** resource, assert the full CFN-schema-shaped read state
exhaustively. Build the expected attribute map from the real `GetResource`
shape and compare the whole map so missing keys, extra keys, wrong defaults,
and incorrectly preserved write-only fields all fail. Use
`kms_key_cloudcontrol_roundtrip.rs` (including its generated-UUID `arn` /
`key_id` handling) and `ecs_cluster_cloudcontrol_roundtrip.rs` as the
templates. To prove the test really exercises shaping, and is not passing by
accident, it must fail against the pre-shaping verbatim mock and pass against
the shaping mock.

For an **unregistered** resource, the mock still returns the create-time
`DesiredState` verbatim. Assert only structural preservation: list-of-string
and list-of-struct fields survive as structured `List`/`Map` values instead of
being flattened or stringified. Do **not** assert full shaped equality for an
unregistered resource, because that would lock in a mock artifact rather than
real AWS behaviour. State this limitation in the test's module doc comment.
Use this pattern only until the resource gets a winterbaume shaper; after that,
upgrade the test to full shaped equality.

### 2. For unregistered resources, reconcile with real AWS and file a winterbaume issue **per resource**

For an unregistered new resource, verify the actual AWS behaviour by creating
it on a live account, capturing the real `GetResource` output, and comparing
that to the mock's verbatim read state. Then file a **separate winterbaume issue
for each resource** so the resource can get a shaper. Do **not** fold multiple
resources into a single umbrella issue. Which read-only and default properties
real AWS fills in differs per resource type, so each fix needs its own captured
`DesiredState` -> real `GetResource` diff. Cross-link to the existing examples:
#6 (`AWS::KMS::Key`), #7 (`AWS::DynamoDB::Table`), #8
(`AWS::ECS::Cluster`), #9 (`AWS::ElasticLoadBalancingV2::TargetGroup`), #10
(`AWS::ElasticLoadBalancingV2::LoadBalancer`), and #11
(`AWS::ElasticLoadBalancingV2::Listener`) are closed/shaped.

When filing, follow winterbaume's own agent skill,
`skills/winterbaume-bug/SKILL.md` in that repo, **verbatim**. It mandates a
fixed `### Affected AWS service / Summary / Reproduction / Expected / Actual /
version` layout that an auto-label GitHub Action parses; a free-form body
silently breaks labelling. The skill also requires a real, actually-executed
reproduction (run it and paste the output; never invent one), a reported
duplicate search, and `git rev-parse HEAD` for the version field. winterbaume
is **not** a `carina-rs` repository, so the external-repo rule in
`CLAUDE.local.md` also applies: draft the issue per that skill, then get
explicit confirmation before `gh issue create`.

Once winterbaume registers the resource and releases it, upgrade that
resource's round-trip test from structural-only assertions to full shaped
equality. The dependency bump plus the KMS, DynamoDB, and ECS test
strengthening in the winterbaume 1.0.0 work is the model for that upgrade.

## Record measured AWS behaviour in the code, with date and region

Whenever a code path exists **because of an observed AWS behaviour** — an
override, a special-case branch, a field that must be stripped or synthesised,
a value spelling that has to be translated — record the observation in a
comment at that code path. Note what was run, the **region**, the **date**, and
which directions were checked.

```rust
// CloudControl rejects adding this block on update and silently ignores its
// removal, so a presence toggle must force replacement rather than an
// in-place update. Measured us-east-1, 2026-08-12, both directions
// (add -> ValidationException; remove -> accepted but read-back unchanged).
```

The reason is re-measurement, not provenance. AWS behaviour changes, and a
branch whose justification lives only in a PR thread becomes an incantation
nobody dares touch. With a date and a region, a future reader can decide
whether the observation is still current and re-run it. Without them, the only
safe move is to leave the branch alone forever.

This complements the reconciliation obligation above: that rule says to measure
real AWS before filing a winterbaume issue; this one says the measurement must
also survive in the code the measurement produced. A captured `GetResource`
diff that only ever appears in an issue body is lost to the next reader of the
provider source.

Applies equally to the codegen overrides — a `resource_type_overrides()` entry
that exists because real AWS disagrees with the published schema needs the same
comment, since the generated output alone cannot explain itself.

## Git Workflow

### Worktree-Based Development

```bash
git worktree add .worktrees/<branch-name> -b <branch-name> main   # Create worktree
git worktree list                                                  # List worktrees
git worktree remove .worktrees/<branch-name>                       # Delete worktree (from the main worktree)
```

## Code Style

- **Commit messages**: Write in English
- **Code comments**: Write in English
