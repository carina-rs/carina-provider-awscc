---
title: "awscc.ec2.Ipam"
---


CloudFormation Type: `AWS::EC2::IPAM`

Resource Schema of AWS::EC2::IPAM Type

## Example

```crn
awscc.ec2.Ipam {
  description = 'Example IPAM'
  tier        = free

  operating_region {
    region_name = 'ap-northeast-1'
  }

  tags = {
    Environment = 'example'
  }
}
```

## Argument Reference

### `default_resource_discovery_organizational_unit_exclusions`

- **Type:** List\<[Struct(IpamOrganizationalUnitExclusion)](#default_resource_discovery_organizational_unit_exclusions-1)\> (unique items, unordered)
- **Required:** No

A set of organizational unit (OU) exclusions for the default resource discovery, created with this IPAM.

### `description`

- **Type:** `String`
- **Required:** No

### `enable_private_gua`

- **Type:** `Bool`
- **Required:** No

Enable provisioning of GUA space in private pools.

### `metered_account`

- **Type:** [MeteredAccount](#metered_account-meteredaccount)
- **Required:** No

A metered account is an account that is charged for active IP addresses managed in IPAM

### `operating_regions`

- **Type:** List\<[Struct(IpamOperatingRegion)](#operating_regions-1)\> (unique items, unordered)
- **Required:** No

The regions IPAM is enabled for. Allows pools to be created in these regions, as well as enabling monitoring

### `tags`

- **Type:** Map\<`String (len: 1..=128)`, `String (len: unbounded..=256)`\>
- **Required:** No

An array of key-value pairs to apply to this resource.

### `tier`

- **Type:** [Tier](#tier-tier)
- **Required:** No

The tier of the IPAM.

## Enum Values

### metered_account (MeteredAccount)

| Value | DSL Identifier |
|-------|----------------|
| `ipam-owner` | `awscc.ec2.Ipam.MeteredAccount.ipam_owner` |
| `resource-owner` | `awscc.ec2.Ipam.MeteredAccount.resource_owner` |

Shorthand formats: `ipam_owner` or `MeteredAccount.ipam_owner`

### tier (Tier)

| Value | DSL Identifier |
|-------|----------------|
| `free` | `awscc.ec2.Ipam.Tier.free` |
| `advanced` | `awscc.ec2.Ipam.Tier.advanced` |

Shorthand formats: `free` or `Tier.free`

## Struct Definitions

### default_resource_discovery_organizational_unit_exclusions

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `organizations_entity_path` | `String (len: 1..unbounded)` | Yes | An AWS Organizations entity path. Build the path for the OU(s) using AWS Organizations IDs separated by a '/'. Include all child OUs by ending the path with '/*'. |

### operating_regions

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `region_name` | `awscc.Region (custom validator, DSL transform: HyphenToUnderscore)` | Yes | The name of the region. |

## Attribute Reference

### `arn`

- **Type:** `awscc.ec2.Ipam.Arn (pattern: /^arn:(?:aws|aws-cn|aws-us-gov|aws-iso|aws-iso-b|aws-iso-e|aws-iso-f|aws-eusc):ec2:.*$/ (Full), custom validator)`

The Amazon Resource Name (ARN) of the IPAM.

### `default_resource_discovery_association_id`

- **Type:** `String`

The Id of the default association to the default resource discovery, created with this IPAM.

### `default_resource_discovery_id`

- **Type:** `String`

The Id of the default resource discovery, created with this IPAM.

### `ipam_id`

- **Type:** `awscc.ec2.Ipam.Id (pattern: /^ipam-[0-9a-f]{8,}$/ (Full))`

Id of the IPAM.

### `private_default_scope_id`

- **Type:** `String`

The Id of the default scope for publicly routable IP space, created with this IPAM.

### `public_default_scope_id`

- **Type:** `String (len: unbounded..=255)`

The Id of the default scope for publicly routable IP space, created with this IPAM.

### `resource_discovery_association_count`

- **Type:** `Int`

The count of resource discoveries associated with this IPAM.

### `scope_count`

- **Type:** `Int`

The number of scopes that currently exist in this IPAM.

