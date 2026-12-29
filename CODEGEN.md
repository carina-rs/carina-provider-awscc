# Schema Code Generation

This document explains how to generate and maintain resource schemas from CloudFormation resource type schemas.

## Overview

The AWSCC provider uses a generic Cloud Control API implementation, so adding a new resource only requires generating its schema definition. No service-specific code is needed.

The codegen pipeline:

1. Downloads CloudFormation resource type schemas from the AWS API
2. Converts JSON into the typed Layer, then validates shared projections
3. Generates Rust schema code (`schemas/generated/`) via the `codegen` binary
4. Optionally generates Markdown documentation (`generated-docs/`) from the same projections

### Layer and projection boundary

[`schema_layer.rs`](carina-provider-awscc/src/bin/codegen/schema_layer.rs) is the
production JSON conversion boundary. Its closed keyword vocabulary retains
schema nodes, annotations, resource and handler metadata, reference targets,
every composition arm, both dependency forms, and `contains`. Conversion uses
exhaustive matches; unsupported names and unreadable values produce typed
SchemaError diagnostics with source pointers. Consumers query this immutable
Layer rather than interpreting schema JSON again. Raw fixture editing is test-only.

[`schema_projection.rs`](carina-provider-awscc/src/bin/codegen/schema_projection.rs)
provides the shared constraints, shape and provenance used by Rust and Markdown.
References and `allOf` intersect constraints; defaults and descriptions remain
site annotations, so a reference-site default can differ from its target's default.
Equivalent array alternatives retain their children and bounds. Unsupported
alternatives and bounds that cannot be represented exactly return typed projection
errors. Resource compositions can supply requirements and field groups; property
contributions requiring merged root provenance currently return a typed error
before either renderer can emit only the direct root property.

[`tag_shape.rs`](carina-provider-awscc/src/bin/codegen/tag_shape.rs) caches one
classify_tag_shape result per Layer node. Tag admission, candidate evidence,
DSL naming, default_tags support, wire metadata, guards and both renderers consume
this TagShape judgement. Its admitted map contains the resolved string leaves,
collection bounds and source provenance. Rendering does not walk tag schemas again.

## Create identifier ownership

The generated primary identifier metadata in
[config.rs](carina-provider-awscc/src/schemas/config.rs) preserves CFN component
order, provider and DSL names. IdentifierOrigin has two variants: ServiceIssued
and CallerDetermined. Only explicit (CFN type, attribute) entries in
service_issued_primary_identifiers in
[codegen.rs](carina-provider-awscc/src/bin/codegen.rs) become ServiceIssued.
Every other component is CallerDetermined, including read-only components and
settable names omitted from a request. No consumer needs to distinguish writable
identifiers from identifiers derived from caller inputs.

W1 is the sole ownership evidence: the type's generated config has at least one
allow-listed primaryIdentifier component. Resource attributes do not participate.
Review both caller keys and other ways identical settings could return an
existing resource; a generated identifier or a read-only schema flag is
insufficient. The structural reasons and behavior claims in the tables below are
not measured on AWS.

The allow-list contains exactly seven components across seven types:

| ServiceIssued identifier | Caller input and structural reason |
| --- | --- |
| `AWS::EC2::VPC.VpcId` | CIDR/IPAM pool, tenancy, DNS flags, tags; any number of VPCs may share them. |
| `AWS::EC2::InternetGateway.InternetGatewayId` | Only tags; none identifies a gateway. |
| `AWS::EC2::RouteTable.RouteTableId` | VpcId and tags; a VPC holds many route tables. |
| `AWS::EC2::TransitGateway.Id` | Options (ASN, flags), description, tags, AssociationDefaultRouteTableId, PropagationDefaultRouteTableId, TransitGatewayCidrBlocks. None is believed to be a key that makes create return an existing resource; not measured on AWS. |
| `AWS::EC2::IPAM.IpamId` | Operating regions, tier, description, tags; nothing identifies an IPAM. A second IPAM is stopped by a quota, not by a key. |
| `AWS::EC2::IPAMPool.IpamPoolId` | Scope, address family, locale, source pool, tags, SourceResource, ProvisionedCidrs; a scope can hold many pools with the same settings. None is believed to be a key that makes create return an existing resource; not measured on AWS. |
| `AWS::KMS::Key.KeyId` | Key spec/usage, policy, description, tags; none is unique. |

These 18 types are excluded from the allow-list and are CallerDetermined:

| Identifier | Existing-resource match or insufficient evidence |
| --- | --- |
| `AWS::EC2::VPNGateway.VPNGatewayId` | CreateVpnGateway may return an existing unattached gateway with identical parameters. Settings that are not a key can still match an existing resource. |
| `AWS::EC2::Subnet.SubnetId` | (VpcId, CidrBlock) is unique. Duplicate rejection rather than reuse is a behavior claim; first candidate to include once measured. |
| `AWS::EC2::NatGateway.NatGatewayId` | AllocationId can back only one NAT gateway; second candidate to include once measured. |
| `AWS::EC2::EIP.PublicIp` / `AllocationId` | Address + PublicIpv4Pool or TransferAddress can name a specific address. |
| `AWS::EC2::EgressOnlyInternetGateway.Id` | The sole input VpcId may act as a key. |
| `AWS::EC2::TransitGatewayAttachment.Id` | (TransitGatewayId, VpcId) is unique. |
| `AWS::EC2::VPCEndpoint.Id` | (VpcId, ServiceName) can be unique because of private DNS or gateway endpoint conflicts. |
| `AWS::EC2::FlowLog.Id` | (ResourceId, TrafficType, destination) is unique. |
| `AWS::ElasticLoadBalancingV2::Listener.ListenerArn` | (LoadBalancerArn, Port) is unique; CreateListener is idempotent for the same settings. |
| `AWS::CloudFront::Distribution.Id` | Aliases (CNAMEs) are globally unique. |
| `AWS::CloudFront::OriginAccessControl.Id` | Name is unique. |
| `AWS::CloudFront::ResponseHeadersPolicy.Id` | Name is unique. |
| `AWS::IdentityStore::Group.GroupId` | DisplayName is unique in the identity store. |
| `AWS::IdentityStore::GroupMembership.MembershipId` | (GroupId, MemberId) is unique. |
| `AWS::Organizations::Account.AccountId` | Email is unique. |
| `AWS::Route53::HostedZone.Id` | Name is caller-chosen; a private zone conflicts on (Name, VPC). |
| `AWS::SSO::PermissionSet.PermissionSetArn` | (InstanceArn, Name) is unique. |
| `AWS::WAFv2::WebACL.Id` | (Name, Scope) is unique. |

Other excluded identifiers retain reason comments beside the allow-list:

| Identifier | Existing-resource match or insufficient evidence |
| --- | --- |
| `AWS::ElasticLoadBalancingV2::LoadBalancer.LoadBalancerArn` | The same name and settings can return the existing load balancer, including its generated ARN suffix. |
| `AWS::ElasticLoadBalancingV2::TargetGroup.TargetGroupArn` | The same name and settings can return the existing target group ARN. |
| `AWS::SNS::Subscription.Arn` | The same topic/protocol/endpoint can return the existing subscription ARN. |
| `AWS::EC2::SubnetRouteTableAssociation.Id` | An already associated subnet/route table pair may return the existing association ID. |
| `AWS::EC2::VPCPeeringConnection.Id` | A duplicate request for the same VPC pair may return the existing connection. |
| `AWS::SNS::Topic.TopicArn` | TopicArn embeds TopicName; CreateTopic returns an existing same-name topic. |
| `AWS::IAM::OIDCProvider.Arn` | Url identifies the provider; Arn embeds its URL host. |
| `AWS::CloudFront::Function.FunctionARN` | FunctionARN embeds the request's Name. |
| `AWS::EC2::Route.CidrBlock` | Destinations determine CidrBlock. |
| `AWS::EC2::VPCGatewayAttachment.AttachmentType` | InternetGatewayId versus VpnGatewayId determines AttachmentType. |
| `AWS::Budgets::Budget.Id` | The schema does not establish issuance independent of the request. |
| `AWS::Organizations::Organization.Id` | Its pattern does not establish independence from an existing organization. |
| `AWS::SSO::Instance.InstanceArn` | The schema does not exclude returning an existing instance's ARN. |
| `AWS::EC2::SecurityGroup.Id` | Id may be GroupName in the default VPC. |
| `AWS::EC2::SecurityGroupIngress.Id` / `SecurityGroupEgress.Id` | The schema does not establish independence from the rule tuple. |

Review every changed or new primary identifier. The codegen tests require each
allow-list entry to name a cached, declared, read-only primaryIdentifier component
and require new components to default to CallerDetermined. Every component of a
composite identifier is classified separately.

[create_ownership.rs](carina-provider-awscc/src/provider/create_ownership.rs)
implements one ownership decision shared by poll, resume, expired-token recovery
and issued poll send errors. There is no pre-create GetResource. No ownership fields
are persisted: not-issued tokens contain phase, attempt, client_token,
poll_after_secs and an optional client_token_created_at_unix_secs; unconfirmed tokens
add resends; in-flight tokens contain phase,
request, attempt, optional identifier and poll_after_secs. Unconfirmed and in-flight
tokens of a create that a resume sent again also carry
new_client_token_forbidden: true, because WASM polls it like any other create. Read-back tokens contain
phase, identifier and resource_type. Every token shape written by a released version
must keep decoding: add only optional fields.

| Outcome | W1 | Observation and result |
| --- | --- | --- |
| Class A: AlreadyExists, including CANCEL_COMPLETE and any resend | Either | No read, no record, no resend. Preserve code and status message; ownership remediation requires an identifier from the event or issued handle. Without one, leave the plain failure with its existing retryability. |
| Other failure, no identifier in the event or issued handle | Either | Resend with a new ClientToken only for FAILED with a retryable message and attempts remaining, in the apply that recorded the create; otherwise no resource. A resume never does this, including after it re-sent the recorded ClientToken: the host keeps the loaded row while a resume runs, so a killed resume would lose the new request. CANCEL_COMPLETE never resends. Never preserve a terminal request as in flight. |
| Class B: refused, identifier known | Yes | Read: found records; not found leaves no resource; read error records the failed observation. |
| Class C: uncertain, identifier known | Yes | Read and record every observation, including absence or a read failure. |
| Other failure, identifier known | No | Read: found or read error leaves no resource with ownership remediation; not found leaves a plain failure. For a throttling-type message, NotFound is Transient: nothing exists, so the plain failure's classification applies. Main recorded this cell. |
| Expired request token, identifier known | Yes | Found completes; not found leaves no resource; read error stays pending. |
| Expired request token, identifier known | No | Found leaves no resource with ownership remediation; not found leaves no resource; read error stays pending. |
| Expired token, no identifier | Either | Stays pending (poll) / preserved (resume), unchanged from main. |

Class B covers InvalidRequest, NotFound, AccessDenied, InvalidCredentials,
ServiceLimitExceeded, ResourceConflict, NotUpdatable and UnauthorizedTaggingOperation.
Class C covers the remaining codes, absent/future codes and CANCEL_COMPLETE other
than AlreadyExists. An issued handle with a not-issued token is rejected without
sending or recording. An issued unconfirmed poll applies the ownership decision to
errors returned by send_unconfirmed_create; desired-state build errors preserve the
pending token. So does an unconfirmed create whose ClientToken may be past the 36-hour
window, or has no recorded creation time: nothing is sent, because Cloud Control
would treat the request as a new create. An unissued resume treats a stored not-issued
create as unconfirmed, so it gets the same age check and a rejection preserves it.
An issued unconfirmed resume only re-pends the unchanged token. The host then
calls resume again, not poll, so nothing is sent and the row is kept when the budget
ends.

The three ownership errors name the identifier and are never transient:

- AlreadyExists with a known identifier says the resource already exists and
  was not created by this request, with removal or import as remediation.
- A found resource without W1 says it exists, but this create has no evidence of
  having created it, with removal or import as remediation.
- A read failure without W1 says the create reported the identifier but existence
  could not be checked, with removal or import if the resource exists.

A plain failure with nothing known to exist keeps its existing retryability.
SUCCESS and read-back continuations retain their existing authority. The native
and WASM adapters require RecordableCreateIdentifier for succeeded, partial,
completed and identifier_reported; only SUCCESS, a read-back continuation, or the
ownership decision with W1 can construct it.

Regenerate from the committed cache when changing this metadata:

```bash
./carina-provider-awscc/scripts/generate-schemas.sh --from-cache-only
./scripts/generate-docs.sh --from-cache-only
```

## SDK Access

The codegen binary and generated schemas do not construct SDK clients. The
provider uses guarded handles from `carina_aws_types::sdk` for CloudControl,
S3, STS, and KMS, and `GuardedAssumeRoleProvider` for role credentials. Service
handles accept the bounded shared configuration and the idempotency lookup in
[`resend_safety.rs`](carina-provider-awscc/src/resend_safety.rs); borrow the SDK
client through `.inner()` for operations. CloudControl retains its existing
Smithy-model-based idempotency table.

Enable service features on the normal `carina-aws-types` dependency. Its workspace
dependency disables default features; the dev-dependency adds only `test-utils`.
Use its `sdk::<service>::{error, operation, primitives, types}` re-exports in both
provider code and tests. Direct `aws-sdk-*` and `aws-config` dependencies are not
needed; shared configuration comes from `carina_aws_types::AwsSdkConfig`.
The provider loads it with its session diagnostics and an optional
`AwsCredentialsSource`; native offline fixtures use `AwsSdkConfig::for_test` with
a synthetic `aws_types::SdkConfig`. Enable `guest` for the guest reference
authoring API. The upstream facade has
compile-fail doctests for inaccessible raw client and configuration types.

## Prerequisites

- AWS credentials accessible via `aws-vault` (needed to call `aws cloudformation describe-type`)
- Rust toolchain (to build the `codegen` binary)

## Generating Schemas

From the project root:

```bash
aws-vault exec <profile> -- ./carina-provider-awscc/scripts/generate-schemas.sh
```

This will:

1. Build the `codegen` binary
2. Download CloudFormation schemas for all configured resource types (cached in `carina-provider-awscc/cfn-schema-cache/`)
3. Generate Rust files in `carina-provider-awscc/src/schemas/generated/`
4. Generate per-service `mod.rs` and top-level `mod.rs`
5. Run `cargo fmt`

To force re-download of all schemas (e.g., after an AWS API update):

```bash
aws-vault exec <profile> -- ./carina-provider-awscc/scripts/generate-schemas.sh --refresh-cache
```

## Adding a New Resource

1. Add the CloudFormation type name to the `RESOURCE_TYPES` array in `carina-provider-awscc/scripts/generate-schemas.sh`:

   ```bash
   RESOURCE_TYPES=(
       # ... existing types ...
       "AWS::Organizations::Account"
   )
   ```

2. Add its DSL resource name and deliberate replacement class to
   `REPLACEMENT_CLASSES` in `codegen.rs`. Codegen fails if this declaration is
   missing.

3. If the resource also needs documentation, add the same type to `scripts/generate-docs.sh`.

4. Run the generation script:

   ```bash
   aws-vault exec <profile> -- ./carina-provider-awscc/scripts/generate-schemas.sh
   ```

5. Verify the generated output:

   ```bash
   cargo test -p carina-provider-awscc
   cargo clippy -p carina-provider-awscc -- -D warnings
   ```

That's it. The Cloud Control API provider handles read/create/update/delete generically.

### Handlerless Cloud Control Types

Codegen normally uses the schema's `handlers` map to determine Cloud Control
support. Use `HANDLERLESS_CLOUD_CONTROL_TYPES` only when a registry schema omits
that map despite the type being provisionable.

Every allowlist entry requires all of the following evidence:

1. `cloudformation describe-type` reports a provisionable `ProvisioningType`
   such as `FULLY_MUTABLE` or `IMMUTABLE`.
2. At least one Cloud Control operation succeeds for the type in the measured
   account and Region.

Record the measurement date and Region in the source comment. If the registry
later publishes handlers for that type, remove the allowlist entry and use those
handlers. Codegen rejects an allowlist entry whose schema now declares handlers.

## Generated File Structure

```
carina-provider-awscc/src/schemas/generated/
├── mod.rs                          # Top-level: schema configs, enum lookups
├── awscc_types.rs                  # Shared type definitions (not generated)
├── ec2/
│   ├── mod.rs                      # Module declarations
│   ├── vpc.rs                      # AWS::EC2::VPC schema
│   ├── subnet.rs
│   └── ...
├── organizations/
│   ├── mod.rs
│   ├── organization.rs
│   └── account.rs
└── ...
```

Each resource file contains:

- **Enum constant arrays** for validation (e.g., `VALID_INSTANCE_TENANCY`)
- **Validator functions** for range/pattern constraints
- **`{resource}_config()`** returning `AwsccSchemaConfig` with the full schema
- **`enum_valid_values()`** for enum normalization during read-back
- **`enum_alias_reverse()`** for DSL alias to AWS value mapping

The top-level `mod.rs` builds:

- `SCHEMA_CONFIGS` — all schema configs (lazy-initialized)
- `SCHEMA_CONFIG_INDEX` — O(1) lookup by resource type name
- `ENUM_VALID_VALUES` — enum validation lookup
- `ENUM_ALIAS_DISPATCH` — per-resource enum alias reverse functions

## Codegen Binary

The `codegen` binary (`carina-provider-awscc/src/bin/codegen.rs`) can also be used directly:

```bash
# From stdin
aws cloudformation describe-type \
  --type RESOURCE --type-name AWS::EC2::VPC \
  --query 'Schema' --output text | \
  cargo run --bin codegen -- --type-name AWS::EC2::VPC

# From cached file
cargo run --bin codegen -- --file cfn-schema-cache/AWS__EC2__VPC.json --type-name AWS::EC2::VPC

# Print resource names (useful for scripting)
cargo run --bin codegen -- --type-name AWS::EC2::VPC --print-module-name       # vpc
cargo run --bin codegen -- --type-name AWS::EC2::VPC --print-full-resource-name # ec2_vpc
cargo run --bin codegen -- --type-name AWS::EC2::VPC --print-dsl-resource-name  # ec2.Vpc

# Generate Markdown documentation, including the required matching example
cargo run --bin codegen -- --file schema.json --type-name AWS::EC2::VPC \
  --format markdown --examples-dir examples
```

## Type Mapping

| CloudFormation | Carina Type |
|---|---|
| `string` | `AttributeType::String` (or specialized: `ipv4_cidr()`, `arn()`, etc.) |
| `string` with `enum` | `AttributeType::StringEnum` |
| `integer` | `AttributeType::Int` (with range validator if constrained) |
| `boolean` | `AttributeType::Bool` |
| `number` | `AttributeType::Float` |
| `object` (properties) | `AttributeType::Struct` with `StructField` |
| bare `object` (no properties or `patternProperties`) | Must be classified explicitly: `EMPTY_OBJECT_PROPERTIES` emits an empty `Struct`, `STRING_MAP_PROPERTIES` emits `Map<String, String>`, a dedicated `AttributeType` override emits its declared type, and `FREE_FORM_JSON_PROPERTIES` is omitted pending [carina-rs/carina#4144](https://github.com/carina-rs/carina/issues/4144); an unclassified property returns a typed `SchemaError::Projection` with its source pointer and diagnostic reason in both renderers |
| `object` with direct-string `patternProperties` | `AttributeType::Map<String, String>` |
| `object` with one `patternProperties` value that `$ref`s an object struct | `AttributeType::Map<String, Struct>` using the referenced definition; every other object-map value shape is rejected |
| `["object","string"]` | `crate::schemas::type_helpers::policy_seed::iam_policy_document()` with `.with_documented_iam_grammar()` only for a typed path listed in `IAM_POLICY_DOCUMENT_PROPERTIES` or `NONSTANDARD_IAM_POLICY_DOCUMENT_PROPERTIES`; properties listed in `FREE_FORM_JSON_PROPERTIES` are omitted pending the JSON-document type tracked by [carina-rs/carina#4144](https://github.com/carina-rs/carina/issues/4144) and documented as not yet supported; an unclassified union returns a typed `SchemaError::Projection` with its source pointer and diagnostic reason in both renderers |
| Declared resource tag property | `AttributeType::map_with_key(key, value)` for an object with exactly case-sensitive string `Key` and `Value` fields, or a closed map with one string-valued `patternProperties` entry. Local references, aliases and `allOf` may supply the shape or leaf constraints; every non-null union arm must agree. Leaves retain `minLength`, `maxLength` and approved `pattern` constraints; explicit leaf `enum` or `const` constraints currently produce a typed error. Pattern-map keys use their regex. Array `minItems` and `maxItems` become map entry bounds through `AttributeType::refined_map`; without effective bounds the map stays unbounded. See [String patterns](#string-patterns) |
| `array` | `AttributeType::unordered_list()` |

CloudFormation `number` properties map to `Float`; `integer` properties map to `Int`. A narrowing preserves the CFN kind, including through numeric ranges and array-item refinements. Numeric endpoints must be exactly representable by the emitted type; otherwise both generators return a typed `SchemaError`.

String types are inferred from property names (e.g., `SubnetId` maps to `subnet_id()` type). Resource-specific overrides are defined in `resource_type_overrides()` and `known_string_type_overrides()` within `codegen.rs`.

An identity names a type while retaining the field's effective CFN constraints:

```rust
m.insert(
    ("AWS::EC2::Subnet", "VpcId"),
    TypeOverride::identity(Some(StringIdentity::Ec2VpcId)),
);
```

A structural restriction requires a `NarrowingKind` and checked `AwsEvidence`. Documentation evidence includes an AWS URL, a verbatim quotation that supports the restriction, and a checked date. For example:

```rust
let evidence = AwsEvidence::new(
    "https://docs.aws.amazon.com/IAM/latest/APIReference/API_CreateRole.html#API_CreateRole_RequestParameters",
    "Length Constraints: Minimum length of 1. Maximum length of 64.",
    CheckedOn { year: 2026, month: 11, day: 7 },
)?;
m.insert(
    ("AWS::IAM::Role", "RoleName"),
    TypeOverride::identity(None).with_narrowing(
        NarrowingKind::Primitive {
            expression: ConstraintSpec::string(
                None,
                Some((Some(1), Some(64))),
            ),
            block_name: None,
            default: None,
        },
        evidence,
    ),
);
```

For recorded service behavior, use `AwsEvidence::observed` with exact inputs, results, verified directions, region, date, method, and a source record. `insert_evidenced` looks up the reviewed row in `narrowing_evidence.json`; a candidate without a review cannot become a narrowing. Both renderers validate the intersection with CFN through `TypeOverride::validate_source_shape` and `emission_plan::lower`. Evidence does not permit changing the CFN kind or discarding constraints.

Tag-map count overrides use `NarrowingKind::Array`, keyed by the resource type and raw CFN property path (`Tags`):

```rust
m.insert_evidenced(
    ("AWS::Scheduler::ScheduleGroup", "Tags"),
    NarrowingKind::Array {
        items: None,
        min_items: None,
        max_items: Some(50),
    },
);
```

This example requires the existing ScheduleGroup observation in `narrowing_evidence.json`. It retains the derived key/value types and tightens CFN's `maxItems: 200` to the observed service limit of 50. Both bounds reach Rust and Markdown; an implicit lower bound of zero uses the unconstrained length normal form. Docgen displays map counts as `(entries: unbounded..=50)` or `(entries: 2..=5)`.

Resource tagging classification uses `resource_type_overrides().classify_tagging((cfn_type, "/properties/PropertyName"), TaggingOverride::TagProperty)`. These keys are raw CFN JSON pointers. Use this declaration when CFN omits its `tagging` block; otherwise `tagging.tagProperty` identifies the property (defaulting to `/properties/Tags` for a taggable resource). A top-level property named `Tags` is also recognized without metadata. All three sources feed the same tag-map projection, constraints, `TagsProperty` wire metadata, portable `TagsKeyValueCheck` declaration, and documentation.

Defaults are site annotations: a referenced definition's default does not become a default on an unannotated reference. Optional resource attributes support scalar, list, map, and struct defaults; struct literals translate CFN field names to DSL names while map keys stay unchanged. Nested field defaults remain in generated Rust descriptions and Markdown with an explicit server-default diagnostic because the pinned core has no `StructField` default API. Required/output defaults and JSON defaults whose shape differs from the emitted DSL type are also documented as server defaults. Null, unrepresentable numbers, defaults on collection elements without a field site, and defaults on CFN Key/Value tag shapes transformed into DSL maps produce typed errors.

The identified tag property always has the DSL name `tags`. Generated attributes retain the CFN name through `with_provider_name("ResourceTags")` or `with_provider_name("HostedZoneTags")`, and tag wire metadata uses that same CFN name. Both generators fail if multiple distinct tag properties are identified or if renaming the tag property would collide with another generated DSL attribute named `tags`. Multiple sources may identify the same CFN property.

Both generators reject an unclassified top-level property when cached TagShape evidence contains both `key` and `value` in any ASCII case after an `items` or `contains` edge, including extra fields or non-string values. The classifier reads typed Layer edges through local references, `allOf`, every `oneOf`/`anyOf` arm, `items`, `contains` and schema dependencies; property-list dependencies also contribute required-name evidence. It collects evidence across resource composition source sites and guards cycles. Names split between alternative arms still require classification, but do not establish an admissible tag shape. Candidate detection excludes intermediate child scopes under `properties`, `patternProperties` and `additionalProperties`. Conditional dependencies and `contains` cannot become unconditional map constraints. A deliberately non-tag list requires `TaggingOverride::NonTagList { reason: "..." }`; a declared `TagProperty` must pass the cached admission judgement or both generators fail with a typed error and source path.

Only top-level properties can be a resource's tag attribute: carina-core merges `default_tags` and runs `TagsKeyValueCheck` on the top-level `tags` only. Nested Key/Value arrays such as S3 `TagFilters` are outside this guard.

The 2026-11-06 survey covered all 55 cached schemas and found 41 top-level tag-shaped arrays. Six were previously unrecognized:

| CFN resource | Raw CFN path | Classification and CFN documentation |
| --- | --- | --- |
| `AWS::Budgets::Budget` | `/properties/ResourceTags` | [Resource tags](https://docs.aws.amazon.com/AWSCloudFormation/latest/TemplateReference/aws-resource-budgets-budget.html#cfn-budgets-budget-resourcetags); explicit tag-property declaration supplies the missing CFN metadata. |
| `AWS::Route53::HostedZone` | `/properties/HostedZoneTags` | [Resource tags](https://docs.aws.amazon.com/AWSCloudFormation/latest/TemplateReference/aws-resource-route53-hostedzone.html#cfn-route53-hostedzone-hostedzonetags); explicit declaration agrees with CFN metadata, which codegen previously ignored because the property was not named `Tags`. |
| `AWS::EC2::IPAMPool` | `/properties/AllocationResourceTags` | [Allocation requirements](https://docs.aws.amazon.com/AWSCloudFormation/latest/TemplateReference/aws-resource-ec2-ipampool.html#cfn-ec2-ipampool-allocationresourcetags); deliberately non-tag list. The pool's own tags are `/properties/Tags`. |
| `AWS::ElasticLoadBalancingV2::Listener` | `/properties/ListenerAttributes` | [Listener settings](https://docs.aws.amazon.com/AWSCloudFormation/latest/TemplateReference/aws-properties-elasticloadbalancingv2-listener-listenerattribute.html); deliberately non-tag list. |
| `AWS::ElasticLoadBalancingV2::LoadBalancer` | `/properties/LoadBalancerAttributes` | [Load balancer settings](https://docs.aws.amazon.com/AWSCloudFormation/latest/TemplateReference/aws-properties-elasticloadbalancingv2-loadbalancer-loadbalancerattribute.html); deliberately non-tag list. |
| `AWS::ElasticLoadBalancingV2::TargetGroup` | `/properties/TargetGroupAttributes` | [Target group settings](https://docs.aws.amazon.com/AWSCloudFormation/latest/TemplateReference/aws-properties-elasticloadbalancingv2-targetgroup-targetgroupattribute.html); deliberately non-tag list. |

Budget and HostedZone use flat map syntax (`tags = { Project = 'carina-registry' }`), replacing lists of `key`/`value` structs or repeated tag blocks. Their examples, acceptance fixtures, and generated docs use this shape. The cached Budget schema has no `maxItems`; codegen does not invent a count bound from external documentation.

The DSL name `tags` is carina-core's contract for merging `default_tags` and executing `TagsKeyValueCheck`. Enforcing this name in codegen makes Budget and HostedZone compatible with the pinned core revision (`4311557`) without a core or protocol extension. Provider create, read, and update paths use the existing CFN provider-name mapping.

### String patterns

Every emitted AWSCC string pattern uses `PatternMatch::Full`, except for an exact registered substring exception. `ApprovedPattern::whole` preserves the source verbatim; core compiles Full with absolute boundaries around the entire regex. Authored anchors and alternations do not substitute for the typed mode. `is_whole_anchored` remains a syntax-inspection utility for tests, not the approval rule. Invalid syntax is retained for diagnostics, never dropped.

CFN string refinements are retained in the typed emission result used by Rust and Markdown. Override expressions use typed string refinements, and runtime constructors in `catalog.rs` use adapters accepting `ApprovedPattern`. Approved patterns carry `PatternSpec` with `PatternMatch::Full`, preserving the regex source while core applies absolute boundaries. The reviewed Scheduler substring exception carries `PatternMatch::Substring` with its existing non-empty `PatternReason`. Codegen emits these typed specifications for every pattern-taking constructor, including references; it adds no textual anchoring wrapper. Codegen compiles normalized patterns in Carina's schema dialect and rejects an invalid or unapproved pattern with its resource type, full JSON source pointer and regex. The recursive `all_registered_provider_schema_patterns_have_full_or_registered_substring_modes` test audits the actual provider schemas, including definitions and collection, struct and union members.

`STRING_PATTERN_REWRITES` pins resource types, full source pointers and exact source regexes. Preserve constraints when removing unsupported look-around, including ECR `RepositoryName`'s length intersection. Logs maps `\Z` to strict `\z`; that is the intended reading, not ECMAScript equivalence (`\Z` means literal `Z` there). WAFv2's 17 `.*\S.*` sites use `^[\s\S]*\S[\s\S]*\z`: both languages accept exactly values containing a `\S` character, including newlines around it. Generic wrapping would change that newline behavior. Use ASCII `[0-9]` and `[0-9A-Za-z_]` when expanding ECMAScript `\d` and `\w` in rewrites. Add accept and reject cases when changing a rewrite.

`SUBSTRING_PATTERN_EXCEPTIONS` contains only Scheduler `EventBridgeParameters.Source`, keyed by resource type, full source pointer and exact source regex, with its reviewed emitted form and compatibility reason. It preserves the existing search language because CFN and the API publish differently anchored versions. Before either CLI output mode, codegen rejects changed or missing rewrite and exception sources, including sources replaced by runtime constructors. The cached-schema compilation test also checks registry coverage. Review, re-key or delete stale rows instead of silently inheriting an old decision.

### Required field groups

[`field_groups.rs`](carina-provider-awscc/src/bin/codegen/field_groups.rs) projects
`oneOf` requirements into exactly-one groups and `anyOf` requirements into
at-least-one groups. Common requirements stay unconditional; unsupported
multi-field alternatives return typed errors rather than flattening their members.
Resource scopes use FieldGroup::exactly_one or FieldGroup::at_least_one; nested
structs use AttributeType::struct_with_field_groups at every inline, named,
list-item and map-value use. The containing optional object can remain absent;
when present, its group is enforced, including for false-valued boolean members.

Group admission checks emitted siblings after omission and deprecation filtering.
Members must be optional inputs without defaults; provider-populated, required,
defaulted or missing members produce typed projection errors. Reference reuse
compares descendant constraints as well as immediate requirements, so a local
child group cannot alter another use of the definition. Description-derived
resource groups supplement only schema-disjoint members: overlapping schema
declarations take precedence. Both renderers consume the shared schema groups
and Markdown describes each rule beside its containing struct.

### Classifying bare objects

Every reachable bare CloudFormation object must use the single `CfnPropertyPath` key builder. The key preserves raw CloudFormation spelling: a top-level property is `Prop`, and a nested property is `<RawParentDefinitionOrInlineProperty>.<Prop>` (for example, `SSESpecification.Marker`, not `SseSpecification.Marker`). Schema generation, definition pre-scan, nested type overrides, cache coverage, and Markdown rendering all use this same key. Unreferenced definitions are not emitted and are skipped by the cache walker. Do not derive a key from a generated Rust struct name or match only the leaf property name.

Inline parents are keyed by their raw property name in the one-level `CfnPropertyPath`; if an inline parent collides with a definition name, the key must become definition-qualified rather than adding another leaf-name heuristic.

Classify each shape in exactly one place. Codegen rejects multiple matching classifications at lookup time, and the table-disjointness test checks IAM, free-form JSON, empty-object, string-map, omitted-property, and dedicated `AttributeType` override keys together:

- `FREE_FORM_JSON_PROPERTIES` contains heterogeneous or recursive JSON documents that Carina cannot represent until [carina-rs/carina#4144](https://github.com/carina-rs/carina/issues/4144) lands. These properties are omitted from generated schemas and regular property tables, then listed in the generated unsupported note.
- `EMPTY_OBJECT_PROPERTIES` contains candidates for marker objects represented by `{}`. Each row registers an evidenced `NarrowingKind::Primitive` with a typed empty-object constraint; common source-shape validation must succeed before either renderer consumes it. Generated docs include its AWS evidence. This supported subset generates a closed empty struct, so `{}` validates and any field is an error.
- `STRING_MAP_PROPERTIES` is only for genuine homogeneous string-to-string maps and uses the same evidenced narrowing boundary. Neither classification table authorizes emission by itself.
- `IAM_POLICY_DOCUMENT_PROPERTIES` explicitly lists every cached path that previously matched the old `*PolicyDocument` suffix rule; `NONSTANDARD_IAM_POLICY_DOCUMENT_PROPERTIES` lists policy paths with other names. Both tables are typed-path and stale-row checked.
- A dedicated `AttributeType` override handles a known non-generic shape, such as the Budgets maps.
- `OMITTED_RESOURCE_PROPERTIES` contains otherwise representable properties deliberately excluded for a documented per-row provider limitation (for example, conflicting read-back or an unavailable AWS capability).

Omission works at both top level and inside generated structs. Generated resource docs collect `FREE_FORM_JSON_PROPERTIES` and `OMITTED_RESOURCE_PROPERTIES` under **Not yet supported**, resolve a reachable nested definition back to its complete snake-case provider/DSL path (for example, `config.child_policy`), and include the table reason. If no provider path is available, the note labels the raw `<Definition>.<Property>` key as a **definition-qualified name**, not as a DSL path. The cache-coverage test fails for both an unclassified bare object and a stale classification row. Both renderers return a typed `SchemaError::Projection` for an unclassified property, including its source pointer and a diagnostic reason that points back to this section.

## Schema Cache

Downloaded CloudFormation schemas are cached in `carina-provider-awscc/cfn-schema-cache/` with filenames like `AWS__EC2__VPC.json`. This directory is committed to the repository so codegen is reproducible without AWS access. Use `--refresh-cache` to force re-download.

## Generating Documentation

```bash
aws-vault exec <profile> -- ./scripts/generate-docs.sh
```

Output goes to `generated-docs/awscc/`. Each resource gets a Markdown file with
Starlight/Astro frontmatter. Codegen inserts example code from
`examples/{service}_{resource}/main.crn` before validating the page. This file
is required for every documented resource and must declare that documented
`awscc.<service>.<Type>` resource. The Markdown preprocessor drops every
top-level comment (indented or not, using `#` or `//`), the unnamed provider
block, and blank lines at both ends. Put reader-facing notes in indented comments
inside a resource body so they are retained. The docs build fails when an
example is missing or does not declare the documented resource; the shell script
only adds frontmatter and removes the generated H1.

[`type_emission.rs`](carina-provider-awscc/src/bin/codegen/type_emission.rs) defines
EmittedType: the existing Rust spelling, its core AttributeType, and TypeAnnotations
for declaration identity and provider facts. Leaf, collection, enum and struct
emission construct both representations from the same final decisions, including
CFN/API intersections and ordering overrides. ResourceEmission collects attributes
and named definitions and validates a resource witness before docs rendering.
FieldFacts carries the same provider names, descriptions, defaults and block names
as the Rust builders. The witness also retains resource metadata, replacement
policy, validators and input rules. The Rust writer accesses `.rust` explicitly
and retains its existing templates and literal styles.

[`type_docs.rs`](carina-provider-awscc/src/bin/codegen/type_docs.rs) supplies naming,
reference resolution and declaration registration through TypeDocHooks. Every Type
entry and cell comes from carina-docgen's render_attribute_type and its shared
scalar, list and map compositors. All visible roots and reachable declarations
are collected first. Usages and headings are finalized before declarations enter
the page's TypeRegistry, and only then are cells rendered. Missing prepared
headings return `TypeDocError::MissingHeading`; rendering never chooses a fallback
scope. `DeclarationBody` admits only enum, struct and union metadata at registration;
recursive collection registrations return a typed error before table preparation.
`DeclarationSection` exhaustively groups those admitted bodies.
Definition identities retain the
emitter's reference key, including use-site refinements; names alone do not merge
distinct definitions. Overrides have no separate display text: docs use their
final emitted types. Single-use declaration headings use DSL field paths unless
the last visible edge is a union member. Those declarations use their definition,
struct/enum or readable union base name instead of `member_N`; list-item edges
are invisible. A literal DSL field named `member_0` remains a field path.
Only declarations registered by docgen participate in interning, headings and
usages. Struct and union declarations are interned by their admitted body and
annotations, including copies inside catalog constructors. Equal copies share a
table; distinct nested enum namespaces retain separate tables. Discovery also
uses docgen's registration callbacks in the runtime parity oracle, preserving link
order when inline and linked types share a collection cell.
Closed enums with the same identity and conflicting values or aliases are errors.
Scopes distinguish literal fields from item, key, value and union-member edges.
One set of displayed usages controls both shared headings and `Used by` lines for
structs, unions and enums; hidden attributes do not contribute. Emitted definition
keys remain in the annotations. Shared declarations use their definition name
when available, otherwise a readable kind/member name such as
`union_of_string_or_list_of_string`. Colliding names receive short ordinals in
full-body identity order within that name group. Only declarations actually using
a base name enter these groups: shared declarations and single union-member uses.
Unrelated single-use siblings keep path headings and cannot renumber those groups;
collisions with path headings are handled separately. Base-named declarations
include `Used by`, even for a single union-member use. NodeId is a typed enum for enum
identities, full interned body signatures, attributes, definitions and child edges.
Union labels and headings use the same prepared name. List-item edges are implicit;
map keys and values appear as `<key>` and `<value>`. Declaration cells render once
and are reused in their tables.

The pinned docgen renders a union inline when every member is an identity-less
Int refinement with a singleton range in exactly one layer. It emits
`Int (one of: 1, 3)` cells, sorted and deduplicated, without a declaration table.
AWSCC delegates that classification and wording to docgen.

The pinned docgen renders zero-field structs as links to empty declaration tables;
it offers no inline empty-struct policy. AWS codegen at the same revision also
emits these tables. AWSCC keeps that shared output. Struct and union recursion,
including CFN-JSON's recursive list/map members, links to their declarations.
Collection-only recursion such as `A = List<Ref A>` returns the typed
`TypeDocError::RecursiveCollection`, including the scope and node identity.

Provider-only CFN format labels, multiple-of obligations, NumericString annotations,
CFN-JSON labels and CFN enum values hidden by opaque catalog types are
ValidationNote values. `source_notes` produces source formats, numeric obligations
and opaque-enum values; the CFN-JSON emission decision supplies its label.
Each property owner attaches source facts once after unnoted delegates select the
final type. Alias, override and collection wrappers do not attach those facts a
second time. Named references use their emitted definition when inspecting
opaque or NumericString constraints. Rendering preserves the resulting notes
without deduplicating their text. CFN-JSON composes its Rust spelling and typed
recursive union from the same emitted leaves, lists and maps. Catalog integer
enums retain the constructor and attribute type returned by one row lookup.
For example, Logs `retention_in_days` retains its CFN allowed-values array beside the
catalog validator. Integer-enum unions use docgen's inline one-of policy described
above. Docgen owns placement and escaping. Notes about collection children include
their item, key or value path.
Named override notes remain at their reference use sites. Reusing a definition
key requires matching annotations and admitted core type bodies, including forward
references; conflicting bodies are errors.
Field-group prose comes from render_field_groups with the emitted DSL names;
conditional requirements and input rules retain their existing rendering.
Rust field-group constructors are derived from those same typed groups. Defaults
are converted from JSON to a core Value once, normalized for the emitted type,
and rendered as Rust from that value.
Top-level Required, Create-only, Write-only, Identity and Default bullets read the
validated witness. A CFN server default that core cannot install is retained by
the emitter as `DefaultAnnotation` and labelled `CFN default`. Document emission
also chooses its final Rust placement: IAM builders use the established seed and
grammar extension through `EmittedType::builder_call`; compound members use the
complete AWSCC constructor. Attribute and field writers do not replace type text.
`AttributeMode` and `FieldMode` distinguish output, required and optional inputs;
`Mutability` distinguishes mutable, create-only and identity input. Defaults exist
only on optional attributes. Nested fields cannot carry defaults, and output
attributes cannot carry unsupported write-only or block facts. Every representable
fact is consumed by its builder. The validated witness preserves core's typed
validation error chain. One `DefinitionRegistry` owns emitted definitions and
pending duplicate bodies, so the enum pre-scan reset clears both atomically.

For example, an anonymous bounded integer renders as `Int (range: 1..=50)`.
An approved string pattern includes its source and match mode:
`String (pattern: /[a-z]+/ (Full), len: 1..=64)`. Lists include effective ordering
and combine count and uniqueness constraints in one suffix. A list with a maximum
of 50 unique entries ends with `(items: unbounded..=50, unique items, unordered)`
when its emitted ordering is unordered.

[`doc_type_parity_tests.rs`](carina-provider-awscc/src/bin/codegen/doc_type_parity_tests.rs)
compares generated Type entries and nested Type cells against docgen rendering of
every cached resource's compiled runtime schema. It parses Markdown structurally,
follows declaration links through lists, maps, unions and recursive references,
and checks coverage in both directions, including empty declaration targets. Each
link must reach the appropriate declaration heading or its declared shared usage,
and one target cannot represent different runtime bodies. Runtime attribute mode
and default bullets are compared exactly. Expected per-cell supplemental notes
come from retained emission facts and are passed through docgen; trailing text is
never discarded. It also compares every enum declaration's
wire values and qualified DSL identifiers with the compiled enum, including table
and row coverage. Deprecated top-level attributes are
explicit exceptions; omitted fields and deprecated nested fields are absent from
the runtime graph. Mutation tests reject changed constraints and missing cells.
`review620_tests.rs` also compares every cached witness's complete serialized
schema and host wait defaults with the compiled runtime config, and covers hidden
usages, literal scope names, definition identity, reference notes and synthetic
constructors.

`carina-docgen` allocates registry-compatible heading ids when headings are
written, resolves enum, struct and union links from typed targets when the page is
finished, and checks the finished Markdown. Generation fails on a missing
target, a dead local fragment, a Markdown link hidden inside a code span, or a
duplicated declaration target. The docs-bundle CI job runs the same
checker over the shipped tarball after its pages have had their H1 headings
reconstructed from frontmatter.
