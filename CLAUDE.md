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

Providers read base keys only from `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`
and optional `AWS_SESSION_TOKEN`. The host passes them through declared Optional
secret attributes: `access_key_id`, `secret_access_key` and `session_token`.
Providers do not use profiles, SSO or a default credential chain. `AWS_PROFILE`
can still select credentials for the S3 state backend. Export keys with
`eval "$(aws configure export-credentials --profile <profile> --format env)"`
or run `aws-vault exec <profile> -- carina plan`. Local `file://` sources need
credential consent at `carina init` through the prompt, `--accept-credentials`
or `CARINA_ACCEPT_CREDENTIALS`, independently of egress consent.

`AwsCredentialsSource::from_declared_keys` validates the key pair before SDK work.
`carina_aws_types::load_sdk_config(region, timeout, retry, diagnostics,
AwsCredentialsSource)` requires a source on every target and returns `AwsSdkConfig`.
Native factories obtain diagnostics from their `ProviderSession`; WASM exports
use the guest runtime's handle. Never use a global diagnostics handle.

`AwsSdkConfig` registers every credential generation before returning signing
credentials, including provider-level `assume_role` output through `with_source`.
Complete credentials retain expiry, account ID, provider name and properties.
Never install a raw signing credentials provider. `in_region` and `with_policy`
preserve registration and diagnostics. On WASM,
`carina_aws_types::wasi_http::AwsSdkParts` installs the WASI HTTP transport.
Service regions default to `ap-northeast-1`.

Offline tests inject synthetic credentials and emulator transports with
`BoundedSdkConfig::for_test`, backed by native-only `AwsSdkConfig::for_test`.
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

Review primaryIdentifier ownership when generating or changing a resource. Follow
[Create identifier ownership](CODEGEN.md#create-identifier-ownership). Only the
seven explicit (CFN type, attribute) entries in service_issued_primary_identifiers
in [codegen.rs](carina-provider-awscc/src/bin/codegen.rs) supply evidence (W1).
Generated IdentifierOrigin has two variants: ServiceIssued and CallerDetermined.
New components default to CallerDetermined, including read-only identifiers.
Evidence depends only on the generated config; supplied or omitted attributes,
generated names, echoed identifiers and issued handles supply no evidence.
There is no pre-create read or persisted ownership evidence. Create tokens must stay
decodable by later releases: add only optional fields, never rename or require one.

The allow-list contains VPC.VpcId, InternetGateway.InternetGatewayId,
RouteTable.RouteTableId, TransitGateway.Id, IPAM.IpamId, IPAMPool.IpamPoolId and
KMS Key.KeyId. Review the caller inputs for keys, unique tuples and other ways a
create could match an existing resource. VPNGateway is excluded because
CreateVpnGateway may return an existing unattached gateway with identical
parameters. CODEGEN.md lists the allow-listed types and types excluded from the
allow-list, with their structural reasons and measurement limits. The codegen test
requires every entry to name a cached read-only primaryIdentifier component.

AlreadyExists is class A for FAILED and CANCEL_COMPLETE on every attempt: no
read, no recording and no resend. Preserve its code and status message. Offer
removal or import only when an identifier is known from the event or issued
handle; without one, leave the plain failure with its existing retryability.
For other terminal failures with an identifier, read once through the normal
read path. With W1, refused failures (class B) record found or failed reads;
uncertain failures (class C) record every observation. Without W1, found or failed
reads leave no resource and explain removal or import; not found leaves the plain
failure. The three ownership remediations are never transient. A plain failure
keeps its existing retryability.

For other FAILED outcomes without an identifier, a retryable message may schedule
a fresh token while attempts remain, but only in the apply that recorded the create;
otherwise leave no resource. A resume never mints a fresh token: the host keeps the
loaded row while a resume runs, so a killed resume would lose the new request and the
next apply could create a second resource. Re-sending a loaded create sets the optional
token field `new_client_token_forbidden`, which polls of that create obey. CANCEL_COMPLETE
never resends, even with a retryable message. Never keep a terminal
request in flight. An expired token completes a found read only with W1; not found
leaves no resource and a read error remains pending. Poll, resume, expired-token
recovery and issued poll send errors share one ownership decision. For an issued
unconfirmed poll, a desired-state build error preserves the pending token. An
unconfirmed create is re-sent only with proof that its ClientToken is inside the
36-hour window (35 h 45 min after a 15-minute clock-skew margin), measured from the
time the ClientToken was minted. A token that is too old, dated in the future or has
no recorded time sends nothing and is preserved, for issued handles too. A not-issued
create loaded from state is resumed as unconfirmed: the host keeps the loaded row when
a resume is killed after sending, so the row does not prove that nothing was sent.
Not-issued is proof only within the apply that created or is polling the create. An issued
unconfirmed resume only re-pends the unchanged token. The host then calls resume
again, not poll, so nothing is sent and the row is kept when the budget ends.
An issued handle cannot
carry a not-issued token. Recording adapters require RecordableCreateIdentifier,
constructed only from SUCCESS, a read-back continuation, or that decision with W1.

| Outcome | Result |
| --- | --- |
| Expired token, no identifier | Stays pending (poll) / preserved (resume), unchanged from main. |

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
