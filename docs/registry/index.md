# AWS Cloud Control (AWSCC) Provider

The AWSCC provider manages supported AWS resources through the AWS Cloud Control API with keys from environment variables. Configure it with a `provider awscc` block, then declare resources with names such as `awscc.s3.Bucket`. Use a `let` binding when another resource needs to reference its attributes.

```crn
provider awscc {
  region = awscc.Region.ap_northeast_1
}

let bucket = awscc.s3.Bucket {
  bucket_name = 'carina-example-bucket'
}
```

## Authentication

The provider reads base keys only from `AWS_ACCESS_KEY_ID`,
`AWS_SECRET_ACCESS_KEY` and optional `AWS_SESSION_TOKEN`. Both keys must be set.
`AWS_PROFILE` is not used by providers, although the S3 state backend can use it.
Export credentials from a profile before running Carina:

```bash
eval "$(aws configure export-credentials --profile <profile> --format env)"
carina plan .
```

Or run Carina with aws-vault:

```bash
aws-vault exec <profile> -- carina plan .
```

The service region comes from `region`, defaulting to
`awscc.Region.ap_northeast_1`. A profile's region does not change it.

## Configuration

| Attribute | Type | Description |
| --- | --- | --- |
| `access_key_id` | Optional secret string | Defaults to `AWS_ACCESS_KEY_ID`. Required together with `secret_access_key` at initialization. |
| `secret_access_key` | Optional secret string | Defaults to `AWS_SECRET_ACCESS_KEY`. Required together with `access_key_id` at initialization. |
| `session_token` | Optional secret string | Defaults to `AWS_SESSION_TOKEN`. Omit it for long-lived keys. |
| `region` | `awscc.Region` enum | Region used by the AWS service clients. It defaults to `awscc.Region.ap_northeast_1`. Region identifiers use underscores in the DSL, for example `awscc.Region.us_east_1`. |
| `allowed_account_ids` | Unordered list of strings | When non-empty, initialization fails unless the effective AWS caller account is in the list. A determinable account in `assume_role.role_arn` must also be listed. |
| `forbidden_account_ids` | Unordered list of strings | When non-empty, initialization fails if the effective AWS caller account is in the list, even if it is also allowed by `allowed_account_ids`. |
| `assume_role` | `AssumeRole` struct | Uses STS to assume a role with the base credentials; all provider operations then use the assumed-role credentials. |

`assume_role` accepts these fields:

| Field | Type | Required | Description |
| --- | --- | --- | --- |
| `role_arn` | String | Yes | IAM role ARN to assume. |
| `session_name` | String | No | STS session name for the assumed-role session. |
| `external_id` | String | No | External ID required by the role's trust policy. |
| `duration` | Duration | No | Session duration, such as `30min` or `1h`. STS accepts 15 minutes up to the role's maximum session duration. |
