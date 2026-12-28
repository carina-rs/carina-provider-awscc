# carina-provider-awscc

The AWS Cloud Control provider for [Carina](https://github.com/carina-rs/carina).

It manages resources through the [AWS Cloud Control API](https://docs.aws.amazon.com/cloudcontrolapi/latest/userguide/what-is-cloudcontrolapi.html), with schemas generated from the CloudFormation resource type definitions. Attribute names, types, enum values, and patterns in your `.crn` files are checked before any API call. The provider is compiled to a WebAssembly component and runs inside the Carina host's sandbox.

> [!CAUTION]
> Carina is experimental. Resource shapes and attributes may change without notice.

## Usage

```crn
provider awscc {
  source  = 'carina-rs/awscc'
  version = '0.19.0'
  region  = awscc.Region.ap_northeast_1
}

awscc.s3.Bucket {
  bucket_name = 'my-example-bucket'
}
```

```console
$ carina init
$ carina plan
```

`carina init` resolves the version through the provider registry, verifies the artifact's signature, and records it in `carina-providers.lock`. See [Installation](https://carina-rs.dev/getting-started/installation/) for the other `source` forms.

### Credentials

The provider reads keys only from `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`
and optional `AWS_SESSION_TOKEN`. `AWS_PROFILE` is not used by providers, although
the S3 state backend can use it. Export keys with
`eval "$(aws configure export-credentials --profile <profile> --format env)"`,
or run `aws-vault exec <profile> -- carina plan`. A provider-level `assume_role`
uses these base credentials. Every credential generation is registered before
signing, including assumed-role credentials. Provider diagnostics use the typed protocol 25
channel; guest stdout/stderr are discarded.

Planning KMS key references may require `kms:DescribeKey` for the effective identity,
including any configured assumed role. The provider resolves aliases and key IDs to
key ARNs for comparison, so equivalent values do not cause spurious changes. Authored
configuration and saved values remain unchanged.

### Verifying a release download

`carina init` verifies what it installs from the registry. To check a file taken from the [GitHub Releases page](https://github.com/carina-rs/carina-provider-awscc/releases) instead, use the GitHub CLI. Every `v*` release after v0.17.0 carries a build provenance attestation for the WASM and the docs bundle. Look up the commit of the release tag, then require the file to have been built from that tag and commit by the shared build workflow:

```bash
commit=$(gh api repos/carina-rs/carina-provider-awscc/commits/v<version> --jq .sha) &&
gh attestation verify carina-provider-awscc-v<version>.wasm \
  --repo carina-rs/carina-provider-awscc \
  --source-ref refs/tags/v<version> \
  --source-digest "$commit" \
  --signer-workflow carina-rs/provider-release/.github/workflows/build.yml
```

The docs bundle, `carina-provider-awscc-v<version>-docs.tar.gz`, is checked the same way. The command exits non-zero if the file has no attestation that matches all of these. Keep the `&&`: if the lookup fails, `$commit` can be empty, and gh skips the check for an empty digest.

## Supported services

Budgets, CloudFront, CloudWatch, DynamoDB, EC2, ECR, ECS, Elastic Load Balancing v2, IAM, Identity Store, KMS, CloudWatch Logs, Organizations, Route 53, S3, EventBridge Scheduler, SNS, SSM, IAM Identity Center (SSO), and WAFv2.

Per-resource reference documentation is in [`generated-docs/`](generated-docs/), and runnable configurations are in [`examples/`](examples/).

## Development

Use rustup 1.28.0+; it reads the pinned toolchain, components, and targets from
[`rust-toolchain.toml`](rust-toolchain.toml). Upgrade Rust by editing that file and
keeping `.github/wasm-toolchain` equal to its channel for provider-release.

```console
$ rustup toolchain install
$ cargo test
$ cargo build -p carina-provider-awscc --target wasm32-wasip2 --release
```

Schemas and docs are generated from the cached CloudFormation schemas in `cfn-schema-cache/`; edit the generator, not the output. See [CODEGEN.md](CODEGEN.md).

## Related

- [carina](https://github.com/carina-rs/carina) — CLI, DSL, and plugin host
- [carina-provider-aws](https://github.com/carina-rs/carina-provider-aws) — AWS provider built on the native AWS SDK
