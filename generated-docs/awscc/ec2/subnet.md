---
title: "awscc.ec2.Subnet"
---


CloudFormation Type: `AWS::EC2::Subnet`

Specifies a subnet for the specified VPC.
 For an IPv4 only subnet, specify an IPv4 CIDR block. If the VPC has an IPv6 CIDR block, you can create an IPv6 only subnet or a dual stack subnet instead. For an IPv6 only subnet, specify an IPv6 CIDR block. For a dual stack subnet, specify both an IPv4 CIDR block and an IPv6 CIDR block.
 For more information, see [Subnets for your VPC](https://docs.aws.amazon.com/vpc/latest/userguide/configure-subnets.html) in the *Amazon VPC User Guide*.

## Example

```crn
let vpc = awscc.ec2.Vpc {
  cidr_block           = '10.0.0.0/16'
  enable_dns_support   = true
  enable_dns_hostnames = true
}

awscc.ec2.Subnet {
  vpc_id                  = vpc.vpc_id
  cidr_block              = '10.0.1.0/24'
  availability_zone       = 'ap-northeast-1a'
  map_public_ip_on_launch = true

  tags = {
    Environment = 'example'
  }
}
```

## Argument Reference

### `assign_ipv6_address_on_creation`

- **Type:** `Bool`
- **Required:** No

Indicates whether a network interface created in this subnet receives an IPv6 address. The default value is ``false``. If you specify ``AssignIpv6AddressOnCreation``, you must also specify an IPv6 CIDR block.

### `availability_zone`

- **Type:** `awscc.AvailabilityZone.ZoneName (custom validator, DSL transform: HyphenToUnderscore)`
- **Required:** No
- **Create-only:** Yes

The Availability Zone of the subnet. If you update this property, you must also update the ``CidrBlock`` property.

### `availability_zone_id`

- **Type:** `awscc.AvailabilityZone.ZoneId (pattern: /^[a-z]+[0-9]+-az[0-9]+$/ (Full))`
- **Required:** No
- **Create-only:** Yes

The AZ ID of the subnet.

### `cidr_block`

- **Type:** `Ipv4Cidr (custom validator)`
- **Required:** No
- **Create-only:** Yes

The IPv4 CIDR block assigned to the subnet. If you update this property, we create a new subnet, and then delete the existing one.

### `enable_dns64`

- **Type:** `Bool`
- **Required:** No

Indicates whether DNS queries made to the Amazon-provided DNS Resolver in this subnet should return synthetic IPv6 addresses for IPv4-only destinations. You must first configure a NAT gateway in a public subnet (separate from the subnet containing the IPv6-only workloads). For example, the subnet containing the NAT gateway should have a ``0.0.0.0/0`` route pointing to the internet gateway. For more information, see [Configure DNS64 and NAT64](https://docs.aws.amazon.com/vpc/latest/userguide/nat-gateway-nat64-dns64.html#nat-gateway-nat64-dns64-walkthrough) in the *User Guide*.

### `enable_lni_at_device_index`

- **Type:** `Int`
- **Required:** No
- **Write-only:** Yes

Indicates the device position for local network interfaces in this subnet. For example, ``1`` indicates local network interfaces in this subnet are the secondary network interface (eth1).

### `ipv4_ipam_pool_id`

- **Type:** `awscc.ec2.IpamPool.Id (pattern: /^ipam-pool-[0-9a-f]{8,}$/ (Full))`
- **Required:** No
- **Create-only:** Yes
- **Write-only:** Yes

An IPv4 IPAM pool ID for the subnet.

### `ipv4_netmask_length`

- **Type:** `Int (range: 16..=28)`
- **Required:** No
- **Create-only:** Yes
- **Write-only:** Yes

An IPv4 netmask length for the subnet.

### `ipv6_cidr_block`

- **Type:** `Ipv6Cidr (custom validator)`
- **Required:** No

The IPv6 CIDR block. If you specify ``AssignIpv6AddressOnCreation``, you must also specify an IPv6 CIDR block.

### `ipv6_ipam_pool_id`

- **Type:** `awscc.ec2.IpamPool.Id (pattern: /^ipam-pool-[0-9a-f]{8,}$/ (Full))`
- **Required:** No
- **Create-only:** Yes
- **Write-only:** Yes

An IPv6 IPAM pool ID for the subnet.

### `ipv6_native`

- **Type:** `Bool`
- **Required:** No
- **Create-only:** Yes

Indicates whether this is an IPv6 only subnet. For more information, see [Subnet basics](https://docs.aws.amazon.com/vpc/latest/userguide/VPC_Subnets.html#subnet-basics) in the *User Guide*.

### `ipv6_netmask_length`

- **Type:** `Int (one of: 44, 48, 52, 56, 60, 64)`
- **Required:** No
- **Create-only:** Yes
- **Write-only:** Yes

An IPv6 netmask length for the subnet.

### `map_public_ip_on_launch`

- **Type:** `Bool`
- **Required:** No

Indicates whether instances launched in this subnet receive a public IPv4 address. The default value is ``false``. AWS charges for all public IPv4 addresses, including public IPv4 addresses associated with running instances and Elastic IP addresses. For more information, see the *Public IPv4 Address* tab on the [VPC pricing page](https://docs.aws.amazon.com/vpc/pricing/).

### `outpost_arn`

- **Type:** `awscc.Arn (pattern: /^arn:(?:aws|aws-cn|aws-us-gov|aws-iso|aws-iso-b|aws-iso-e|aws-iso-f|aws-eusc):[^:]+:.*$/ (Full), custom validator)`
- **Required:** No
- **Create-only:** Yes

The Amazon Resource Name (ARN) of the Outpost.

### `private_dns_name_options_on_launch`

- **Type:** [Struct(PrivateDnsNameOptionsOnLaunch)](#private_dns_name_options_on_launch-1)
- **Required:** No

The hostname type for EC2 instances launched into this subnet and how DNS A and AAAA record queries to the instances should be handled. For more information, see [Amazon EC2 instance hostname types](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/ec2-instance-naming.html) in the *User Guide*. Available options: + EnableResourceNameDnsAAAARecord (true | false) + EnableResourceNameDnsARecord (true | false) + HostnameType (ip-name | resource-name)

### `tags`

- **Type:** Map\<`String (len: unbounded..=128)`, `String (len: unbounded..=256)`\>
- **Required:** No

Any tags assigned to the subnet.

### `vpc_id`

- **Type:** `awscc.ec2.Vpc.Id (pattern: /^vpc-[0-9a-f]{8,}$/ (Full))`
- **Required:** Yes
- **Create-only:** Yes

The ID of the VPC the subnet is in. If you update this property, you must also update the ``CidrBlock`` property.

## Enum Values

### block_public_access_states.internet_gateway_block_mode (InternetGatewayBlockMode)

| Value | DSL Identifier |
|-------|----------------|
| `off` | `awscc.ec2.Subnet.BlockPublicAccessStates.InternetGatewayBlockMode.off` |
| `block-bidirectional` | `awscc.ec2.Subnet.BlockPublicAccessStates.InternetGatewayBlockMode.block_bidirectional` |
| `block-ingress` | `awscc.ec2.Subnet.BlockPublicAccessStates.InternetGatewayBlockMode.block_ingress` |

Shorthand formats: `off` or `InternetGatewayBlockMode.off`

### private_dns_name_options_on_launch.hostname_type (HostnameType)

| Value | DSL Identifier |
|-------|----------------|
| `ip-name` | `awscc.ec2.Subnet.PrivateDnsNameOptionsOnLaunch.HostnameType.ip_name` |
| `resource-name` | `awscc.ec2.Subnet.PrivateDnsNameOptionsOnLaunch.HostnameType.resource_name` |

Shorthand formats: `ip_name` or `HostnameType.ip_name`

## Struct Definitions

### block_public_access_states

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `internet_gateway_block_mode` | [InternetGatewayBlockMode](#block_public_access_statesinternet_gateway_block_mode-internetgatewayblockmode) | No | The mode of VPC BPA. Options here are off, block-bidirectional, block-ingress  |

### private_dns_name_options_on_launch

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `enable_resource_name_dns_aaaa_record` | `Bool` | No |  |
| `enable_resource_name_dns_a_record` | `Bool` | No |  |
| `hostname_type` | [HostnameType](#private_dns_name_options_on_launchhostname_type-hostnametype) | No |  |

## Attribute Reference

### `block_public_access_states`

- **Type:** [Struct(BlockPublicAccessStates)](#block_public_access_states)



### `ipv6_cidr_blocks`

- **Type:** List\<`Ipv6Cidr (custom validator)`\> (ordered)



### `network_acl_association_id`

- **Type:** `String`



### `subnet_id`

- **Type:** `awscc.ec2.Subnet.Id (pattern: /^subnet-[0-9a-f]{8,}$/ (Full))`



## AWS API narrowings

These fields are narrower than or equal to CFN. Input rules combine documented AWS domains, recorded live observations, and Carina canonical spellings for stable state comparison. A canonical DSL spelling does not claim AWS rejects other spellings. Attaching a type name adds no structural constraints. Field names below use CFN spelling.

| CFN field | Relation to CFN | Evidence URL | Verbatim quote / exact observation | Checked / observed |
| --- | --- | --- | --- | --- |
| `/definitions/Tag/properties/Key` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/Using_Tags.html) | ` Maximum key length – 128 Unicode characters in UTF-8 ` | 2026-11-07 |
| `/definitions/Tag/properties/Value` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/AWSEC2/latest/APIReference/API_Tag.html) | ` The value of the tag. `<br>` Constraints: Tag values are case-sensitive and accept a maximum of 256 Unicode characters. ` | 2026-11-07 |
| `/properties/Ipv4NetmaskLength` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/vpc/latest/userguide/subnet-sizing.html) | ` The allowed IPv4 CIDR block size for a subnet is between a /28 netmask and /16 netmask. ` | 2026-11-07 |
| `/properties/Ipv6NetmaskLength` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/vpc/latest/userguide/subnet-sizing.html) | ` If you've associated an IPv6 CIDR block with your VPC, you can associate an IPv6 CIDR block with an existing subnet in your VPC, or when you create a new subnet. Possible IPv6 netmask lengths are between /44 and /64 in increments of /4. ` | 2026-11-07 |
| `/properties/PrivateDnsNameOptionsOnLaunch/properties/HostnameType` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/AWSCloudFormation/latest/TemplateReference/aws-properties-ec2-subnet-privatednsnameoptionsonlaunch.html#cfn-ec2-subnet-privatednsnameoptionsonlaunch-hostnametype) | ` The type of hostname for EC2 instances. For IPv4 only subnets, an instance DNS name must be based on the instance IPv4 address. For IPv6 only subnets, an instance DNS name must be based on the instance ID. For dual-stack subnets, you can specify whether DNS names use the instance IPv4 address or the instance ID. `<br>` Allowed values: ip-name \| resource-name ` | 2026-11-07 |

