//! vpc_endpoint schema definition for AWS Cloud Control
//!
//! Auto-generated from CloudFormation schema: AWS::EC2::VPCEndpoint
//!
//! DO NOT EDIT MANUALLY - regenerate with carina-codegen

use crate::schemas::awscc_types::DocumentedIamGrammar;
use crate::schemas::config::{AwsccSchemaConfig, TagsProperty, TagsWire};
use carina_core::schema::{AttributeSchema, AttributeType, ResourceSchema, StructField};

const VALID_DNS_OPTIONS_SPECIFICATION_DNS_RECORD_IP_TYPE: &[&str] = &[
    "ipv4",
    "ipv6",
    "dualstack",
    "service-defined",
    "not-specified",
];

const VALID_DNS_OPTIONS_SPECIFICATION_PRIVATE_DNS_ONLY_FOR_INBOUND_RESOLVER_ENDPOINT: &[&str] =
    &["OnlyInboundResolver", "AllResolvers", "NotSpecified"];

const VALID_DNS_OPTIONS_SPECIFICATION_PRIVATE_DNS_PREFERENCE: &[&str] = &[
    "VERIFIED_DOMAINS_ONLY",
    "ALL_DOMAINS",
    "VERIFIED_DOMAINS_AND_SPECIFIED_DOMAINS",
    "SPECIFIED_DOMAINS_ONLY",
];

const VALID_IP_ADDRESS_TYPE: &[&str] = &["ipv4", "ipv6", "dualstack", "not-specified"];

const VALID_VPC_ENDPOINT_TYPE: &[&str] = &[
    "Interface",
    "Gateway",
    "GatewayLoadBalancer",
    "ServiceNetwork",
    "Resource",
];

/// Returns the schema config for ec2_vpc_endpoint (AWS::EC2::VPCEndpoint)
#[rustfmt::skip]
pub fn ec2_vpc_endpoint_config() -> AwsccSchemaConfig {
    let mut schema = ResourceSchema::new("ec2.VpcEndpoint")
        .with_description("Specifies a VPC endpoint. A VPC endpoint provides a private connection between your VPC and an endpoint service. You can use an endpoint service provided by AWS, an MKT Partner, or another AWS accounts in your organization. For more information, see the [User Guide](https://docs.aws.amazon.com/vpc/latest/privatelink/).  An endpoint of type ``Interface`` establishes connections between the subnets in your VPC and an AWS-service, your own service, or a service hosted by another AWS-account. With an interface VPC endpoint, you specify the subnets in which to create the endpoint and the security groups to associate with the endpoint network interfaces.  An endpoint of type ``gateway`` serves as a target for a route in your route table for traffic destined for S3 or DDB. You can specify an endpoint policy for the endpoint, which controls access to the service from your VPC. You can also specify the VPC route tables that use the endpoint. For more information about connectivity to S3, see [Why can't I connect to an S3 bucket using a gateway VPC endpoint?](https://docs.aws.amazon.com/premiumsupport/knowledge-center/connect-s3-vpc-endpoint)  An endpoint of type ``GatewayLoadBalancer`` provides private connectivity between your VPC and virtual appliances from a service provider.");
    #[inline(never)]
    fn build_creation_timestamp_attribute() -> AttributeSchema {
        AttributeSchema::provider_populated("creation_timestamp", AttributeType::string())
                .with_description(" (read-only)")
                .with_provider_name("CreationTimestamp")
            .build()
    }
    schema = schema.attribute(build_creation_timestamp_attribute());
    #[inline(never)]
    fn build_dns_entries_attribute() -> AttributeSchema {
        AttributeSchema::provider_populated("dns_entries", AttributeType::unordered_list(AttributeType::string()))
                .with_description(" (read-only)")
                .with_provider_name("DnsEntries")
            .build()
    }
    schema = schema.attribute(build_dns_entries_attribute());
    #[inline(never)]
    fn build_dns_options_attribute() -> AttributeSchema {
        AttributeSchema::optional("dns_options", AttributeType::struct_("DnsOptionsSpecification".to_string(), vec![StructField::optional("dns_record_ip_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("DnsRecordIpType", &crate::schemas::namespace::AwsccNamespace::new("ec2.VpcEndpoint.DnsOptionsSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["ipv4".to_string(), "ipv6".to_string(), "dualstack".to_string(), "service-defined".to_string(), "not-specified".to_string()]), vec![("ipv4".to_string(), "ipv4".to_string()), ("ipv6".to_string(), "ipv6".to_string()), ("dualstack".to_string(), "dualstack".to_string()), ("service-defined".to_string(), "service_defined".to_string()), ("not-specified".to_string(), "not_specified".to_string())], None, None)).with_description("The DNS records created for the endpoint.").with_provider_name("DnsRecordIpType").build(),
                    StructField::optional("private_dns_only_for_inbound_resolver_endpoint", AttributeType::enum_(crate::schemas::namespace::awscc_identity("PrivateDnsOnlyForInboundResolverEndpoint", &crate::schemas::namespace::AwsccNamespace::new("ec2.VpcEndpoint.DnsOptionsSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["OnlyInboundResolver".to_string(), "AllResolvers".to_string(), "NotSpecified".to_string()]), vec![("OnlyInboundResolver".to_string(), "only_inbound_resolver".to_string()), ("AllResolvers".to_string(), "all_resolvers".to_string()), ("NotSpecified".to_string(), "not_specified".to_string())], None, None)).with_description("Indicates whether to enable private DNS only for inbound endpoints. This option is available only for services that support both gateway and interface endpoints. It routes traffic that originates from the VPC to the gateway endpoint and traffic that originates from on-premises to the interface endpoint.").with_provider_name("PrivateDnsOnlyForInboundResolverEndpoint").build(),
                    StructField::optional("private_dns_preference", AttributeType::enum_(crate::schemas::namespace::awscc_identity("PrivateDnsPreference", &crate::schemas::namespace::AwsccNamespace::new("ec2.VpcEndpoint.DnsOptionsSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["VERIFIED_DOMAINS_ONLY".to_string(), "ALL_DOMAINS".to_string(), "VERIFIED_DOMAINS_AND_SPECIFIED_DOMAINS".to_string(), "SPECIFIED_DOMAINS_ONLY".to_string()]), vec![("VERIFIED_DOMAINS_ONLY".to_string(), "verified_domains_only".to_string()), ("ALL_DOMAINS".to_string(), "all_domains".to_string()), ("VERIFIED_DOMAINS_AND_SPECIFIED_DOMAINS".to_string(), "verified_domains_and_specified_domains".to_string()), ("SPECIFIED_DOMAINS_ONLY".to_string(), "specified_domains_only".to_string())], None, None)).with_description("The preference for which private domains have a private hosted zone created for and associated with the specified VPC. Only supported when private DNS is enabled and when the VPC endpoint type is ServiceNetwork or Resource.").with_provider_name("PrivateDnsPreference").build(),
                    StructField::optional("private_dns_specified_domains", AttributeType::refined_list(AttributeType::refined_string(None, None, Some((Some(1), Some(255))), None), true, Some((Some(1), Some(10))), carina_core::schema::ListElements::AllowDuplicates)).with_description("Indicates which of the private domains to create private hosted zones for and associate with the specified VPC. Only supported when private DNS is enabled and the private DNS preference is ``VERIFIED_DOMAINS_AND_SPECIFIED_DOMAINS`` or ``SPECIFIED_DOMAINS_ONLY``.").with_provider_name("PrivateDnsSpecifiedDomains").build()]))
                .create_only()
                .with_description("Describes the DNS options for an endpoint.")
                .with_provider_name("DnsOptions")
            .build()
    }
    schema = schema.attribute(build_dns_options_attribute());
    #[inline(never)]
    fn build_id_attribute() -> AttributeSchema {
        AttributeSchema::provider_populated("id", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Ec2VpcEndpointId.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)))
                .with_description(" (read-only)")
                .with_provider_name("Id")
            .build()
    }
    schema = schema.attribute(build_id_attribute());
    #[inline(never)]
    fn build_ip_address_type_attribute() -> AttributeSchema {
        AttributeSchema::optional("ip_address_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("IpAddressType", &crate::schemas::namespace::AwsccNamespace::new("ec2.VpcEndpoint").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["ipv4".to_string(), "ipv6".to_string(), "dualstack".to_string(), "not-specified".to_string()]), vec![("ipv4".to_string(), "ipv4".to_string()), ("ipv6".to_string(), "ipv6".to_string()), ("dualstack".to_string(), "dualstack".to_string()), ("not-specified".to_string(), "not_specified".to_string())], None, None))
                .with_description("The supported IP address types.")
                .with_provider_name("IpAddressType")
            .build()
    }
    schema = schema.attribute(build_ip_address_type_attribute());
    #[inline(never)]
    fn build_network_interface_ids_attribute() -> AttributeSchema {
        AttributeSchema::provider_populated("network_interface_ids", AttributeType::unordered_list(AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Ec2NetworkInterfaceId.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))))
                .with_description(" (read-only)")
                .with_provider_name("NetworkInterfaceIds")
            .build()
    }
    schema = schema.attribute(build_network_interface_ids_attribute());
    #[inline(never)]
    fn build_policy_document_attribute() -> AttributeSchema {
        AttributeSchema::optional("policy_document", crate::schemas::type_helpers::policy_seed::iam_policy_document())
                .with_documented_iam_grammar()
                .with_description("An endpoint policy, which controls access to the service from the VPC. The default endpoint policy allows full access to the service. Endpoint policies are supported only for gateway and interface endpoints. For CloudFormation templates in YAML, you can provide the policy in JSON or YAML format. For example, if you have a JSON policy, you can convert it to YAML before including it in the YAML template, and CFNlong converts the policy to JSON format before calling the API actions for privatelink. Alternatively, you can include the JSON directly in the YAML, as shown in the following ``Properties`` section: ``Properties: VpcEndpointType: 'Interface' ServiceName: !Sub 'com.amazonaws.${AWS::Region}.logs' PolicyDocument: '{ \"Version\":\"2012-10-17\", \"Statement\": [{ \"Effect\":\"Allow\", \"Principal\":\"*\", \"Action\":[\"logs:Describe*\",\"logs:Get*\",\"logs:List*\",\"logs:FilterLogEvents\"], \"Resource\":\"*\" }] }'``")
                .with_provider_name("PolicyDocument")
            .build()
    }
    schema = schema.attribute(build_policy_document_attribute());
    #[inline(never)]
    fn build_private_dns_enabled_attribute() -> AttributeSchema {
        AttributeSchema::optional("private_dns_enabled", AttributeType::bool())
                .with_description("Indicate whether to associate a private hosted zone with the specified VPC. The private hosted zone contains a record set for the default public DNS name for the service for the Region (for example, ``kinesis.us-east-1.amazonaws.com``), which resolves to the private IP addresses of the endpoint network interfaces in the VPC. This enables you to make requests to the default public DNS name for the service instead of the public DNS names that are automatically generated by the VPC endpoint service. To use a private hosted zone, you must set the following VPC attributes to ``true``: ``enableDnsHostnames`` and ``enableDnsSupport``. This property is supported only for interface endpoints. Default: ``false``")
                .with_provider_name("PrivateDnsEnabled")
            .build()
    }
    schema = schema.attribute(build_private_dns_enabled_attribute());
    #[inline(never)]
    fn build_resource_configuration_arn_attribute() -> AttributeSchema {
        AttributeSchema::optional("resource_configuration_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)))
                .create_only()
                .with_description("The Amazon Resource Name (ARN) of the resource configuration.")
                .with_provider_name("ResourceConfigurationArn")
            .build()
    }
    schema = schema.attribute(build_resource_configuration_arn_attribute());
    #[inline(never)]
    fn build_route_table_ids_attribute() -> AttributeSchema {
        AttributeSchema::optional("route_table_ids", AttributeType::refined_list(AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Ec2RouteTableId.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)), false, None, carina_core::schema::ListElements::Unique))
                .with_description("The IDs of the route tables. Routing is supported only for gateway endpoints.")
                .with_provider_name("RouteTableIds")
            .build()
    }
    schema = schema.attribute(build_route_table_ids_attribute());
    #[inline(never)]
    fn build_security_group_ids_attribute() -> AttributeSchema {
        AttributeSchema::optional("security_group_ids", AttributeType::refined_list(AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Ec2SecurityGroupId.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)), false, None, carina_core::schema::ListElements::Unique))
                .with_description("The IDs of the security groups to associate with the endpoint network interfaces. If this parameter is not specified, we use the default security group for the VPC. Security groups are supported only for interface endpoints.")
                .with_provider_name("SecurityGroupIds")
            .build()
    }
    schema = schema.attribute(build_security_group_ids_attribute());
    #[inline(never)]
    fn build_service_name_attribute() -> AttributeSchema {
        AttributeSchema::optional("service_name", AttributeType::string())
                .create_only()
                .with_description("The name of the endpoint service.")
                .with_provider_name("ServiceName")
            .build()
    }
    schema = schema.attribute(build_service_name_attribute());
    #[inline(never)]
    fn build_service_network_arn_attribute() -> AttributeSchema {
        AttributeSchema::optional("service_network_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)))
                .create_only()
                .with_description("The Amazon Resource Name (ARN) of the service network.")
                .with_provider_name("ServiceNetworkArn")
            .build()
    }
    schema = schema.attribute(build_service_network_arn_attribute());
    #[inline(never)]
    fn build_service_region_attribute() -> AttributeSchema {
        AttributeSchema::optional("service_region", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Region.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)))
                .create_only()
                .with_description("Describes a Region.")
                .with_provider_name("ServiceRegion")
            .build()
    }
    schema = schema.attribute(build_service_region_attribute());
    #[inline(never)]
    fn build_subnet_ids_attribute() -> AttributeSchema {
        AttributeSchema::optional("subnet_ids", AttributeType::refined_list(AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Ec2SubnetId.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)), false, None, carina_core::schema::ListElements::Unique))
                .with_description("The IDs of the subnets in which to create endpoint network interfaces. You must specify this property for an interface endpoint or a Gateway Load Balancer endpoint. You can't specify this property for a gateway endpoint. For a Gateway Load Balancer endpoint, you can specify only one subnet.")
                .with_provider_name("SubnetIds")
            .build()
    }
    schema = schema.attribute(build_subnet_ids_attribute());
    #[inline(never)]
    fn build_tags_attribute() -> AttributeSchema {
        AttributeSchema::optional("tags", AttributeType::map_with_key(AttributeType::refined_string(None, None, Some((None, Some(128))), None), AttributeType::refined_string(None, None, Some((None, Some(256))), None)))
                .with_description("The tags to associate with the endpoint.")
                .with_provider_name("Tags")
                .with_block_name("tag")
            .build()
    }
    schema = schema.attribute(build_tags_attribute());
    #[inline(never)]
    fn build_vpc_endpoint_type_attribute() -> AttributeSchema {
        AttributeSchema::optional("vpc_endpoint_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("VpcEndpointType", &crate::schemas::namespace::AwsccNamespace::new("ec2.VpcEndpoint").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["Interface".to_string(), "Gateway".to_string(), "GatewayLoadBalancer".to_string(), "ServiceNetwork".to_string(), "Resource".to_string()]), vec![("Interface".to_string(), "interface".to_string()), ("Gateway".to_string(), "gateway".to_string()), ("GatewayLoadBalancer".to_string(), "gateway_load_balancer".to_string()), ("ServiceNetwork".to_string(), "service_network".to_string()), ("Resource".to_string(), "resource".to_string())], None, None))
                .create_only()
                .with_description("The type of endpoint. Default: Gateway")
                .with_provider_name("VpcEndpointType")
            .build()
    }
    schema = schema.attribute(build_vpc_endpoint_type_attribute());
    #[inline(never)]
    fn build_vpc_id_attribute() -> AttributeSchema {
        AttributeSchema::required("vpc_id", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Ec2VpcId.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)))
                .create_only()
                .with_description("The ID of the VPC.")
                .with_provider_name("VpcId")
            .build()
    }
    schema = schema.attribute(build_vpc_id_attribute());
    schema = schema
        .with_conflicting_replacement();
    schema = schema.with_declared_validators(vec![carina_provider_protocol::types::ValidatorType::TagsKeyValueCheck]);
    #[inline(never)]
    fn build_schema_def_0() -> AttributeType { AttributeType::struct_("DnsOptionsSpecification".to_string(), vec![StructField::optional("dns_record_ip_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("DnsRecordIpType", &crate::schemas::namespace::AwsccNamespace::new("ec2.VpcEndpoint.DnsOptionsSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["ipv4".to_string(), "ipv6".to_string(), "dualstack".to_string(), "service-defined".to_string(), "not-specified".to_string()]), vec![("ipv4".to_string(), "ipv4".to_string()), ("ipv6".to_string(), "ipv6".to_string()), ("dualstack".to_string(), "dualstack".to_string()), ("service-defined".to_string(), "service_defined".to_string()), ("not-specified".to_string(), "not_specified".to_string())], None, None)).with_description("The DNS records created for the endpoint.").with_provider_name("DnsRecordIpType").build(),
                    StructField::optional("private_dns_only_for_inbound_resolver_endpoint", AttributeType::enum_(crate::schemas::namespace::awscc_identity("PrivateDnsOnlyForInboundResolverEndpoint", &crate::schemas::namespace::AwsccNamespace::new("ec2.VpcEndpoint.DnsOptionsSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["OnlyInboundResolver".to_string(), "AllResolvers".to_string(), "NotSpecified".to_string()]), vec![("OnlyInboundResolver".to_string(), "only_inbound_resolver".to_string()), ("AllResolvers".to_string(), "all_resolvers".to_string()), ("NotSpecified".to_string(), "not_specified".to_string())], None, None)).with_description("Indicates whether to enable private DNS only for inbound endpoints. This option is available only for services that support both gateway and interface endpoints. It routes traffic that originates from the VPC to the gateway endpoint and traffic that originates from on-premises to the interface endpoint.").with_provider_name("PrivateDnsOnlyForInboundResolverEndpoint").build(),
                    StructField::optional("private_dns_preference", AttributeType::enum_(crate::schemas::namespace::awscc_identity("PrivateDnsPreference", &crate::schemas::namespace::AwsccNamespace::new("ec2.VpcEndpoint.DnsOptionsSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["VERIFIED_DOMAINS_ONLY".to_string(), "ALL_DOMAINS".to_string(), "VERIFIED_DOMAINS_AND_SPECIFIED_DOMAINS".to_string(), "SPECIFIED_DOMAINS_ONLY".to_string()]), vec![("VERIFIED_DOMAINS_ONLY".to_string(), "verified_domains_only".to_string()), ("ALL_DOMAINS".to_string(), "all_domains".to_string()), ("VERIFIED_DOMAINS_AND_SPECIFIED_DOMAINS".to_string(), "verified_domains_and_specified_domains".to_string()), ("SPECIFIED_DOMAINS_ONLY".to_string(), "specified_domains_only".to_string())], None, None)).with_description("The preference for which private domains have a private hosted zone created for and associated with the specified VPC. Only supported when private DNS is enabled and when the VPC endpoint type is ServiceNetwork or Resource.").with_provider_name("PrivateDnsPreference").build(),
                    StructField::optional("private_dns_specified_domains", AttributeType::refined_list(AttributeType::refined_string(None, None, Some((Some(1), Some(255))), None), true, Some((Some(1), Some(10))), carina_core::schema::ListElements::AllowDuplicates)).with_description("Indicates which of the private domains to create private hosted zones for and associate with the specified VPC. Only supported when private DNS is enabled and the private DNS preference is ``VERIFIED_DOMAINS_AND_SPECIFIED_DOMAINS`` or ``SPECIFIED_DOMAINS_ONLY``.").with_provider_name("PrivateDnsSpecifiedDomains").build()]) }
    schema = schema.with_def("DnsOptionsSpecification", build_schema_def_0());
    AwsccSchemaConfig {
        aws_type_name: "AWS::EC2::VPCEndpoint",
        resource_type_name: "ec2.VpcEndpoint",
        primary_identifier: &[crate::schemas::config::PrimaryIdentifierAttribute { provider_name: "Id", dsl_name: "id", origin: crate::schemas::config::IdentifierOrigin::CallerDetermined }],
        exclusive_groups: &[],
        tags: Some(TagsProperty { provider_name: "Tags", wire: TagsWire::KeyValueList }),
        await_on_read_back: vec![],
        schema: schema.validate().expect("generated schema must pass admission"),
    }
}

/// Returns the resource type name and all enum valid values for this module
pub fn enum_valid_values() -> (
    &'static str,
    &'static [(&'static str, &'static [&'static str])],
) {
    (
        "ec2.VpcEndpoint",
        &[
            (
                "dns_record_ip_type",
                VALID_DNS_OPTIONS_SPECIFICATION_DNS_RECORD_IP_TYPE,
            ),
            (
                "private_dns_only_for_inbound_resolver_endpoint",
                VALID_DNS_OPTIONS_SPECIFICATION_PRIVATE_DNS_ONLY_FOR_INBOUND_RESOLVER_ENDPOINT,
            ),
            (
                "private_dns_preference",
                VALID_DNS_OPTIONS_SPECIFICATION_PRIVATE_DNS_PREFERENCE,
            ),
            ("ip_address_type", VALID_IP_ADDRESS_TYPE),
            ("vpc_endpoint_type", VALID_VPC_ENDPOINT_TYPE),
        ],
    )
}

/// Returns the IAM permissions declared by the CloudFormation handler for this operation.
pub fn required_permissions(op: carina_core::effect::PlanOp) -> &'static [&'static str] {
    match op {
        carina_core::effect::PlanOp::Create => &[
            "ec2:CreateVpcEndpoint",
            "ec2:DescribeVpcEndpoints",
            "ec2:DescribeSubnets",
            "ec2:DescribeSecurityGroups",
            "vpc-lattice:CreateServiceNetworkVpcEndpointAssociation",
            "vpc-lattice:DescribeServiceNetworkVpcEndpointAssociation",
            "ec2:CreateTags",
            "ec2:DeleteTags",
            "vpce:AllowMultiRegion",
            "ec2:DescribeVpcs",
        ],
        carina_core::effect::PlanOp::Read => &[
            "ec2:DescribeVpcEndpoints",
            "ec2:DescribeSubnets",
            "ec2:DescribeSecurityGroups",
            "vpc-lattice:DescribeServiceNetworkVpcEndpointAssociation",
            "ec2:DescribeVpcs",
        ],
        carina_core::effect::PlanOp::Update => &[
            "ec2:ModifyVpcEndpoint",
            "ec2:DescribeVpcEndpoints",
            "ec2:DescribeSubnets",
            "ec2:DescribeSecurityGroups",
            "vpc-lattice:CreateServiceNetworkVpcEndpointAssociation",
            "vpc-lattice:DescribeServiceNetworkVpcEndpointAssociation",
            "ec2:CreateTags",
            "ec2:DeleteTags",
            "vpce:AllowMultiRegion",
            "ec2:DescribeVpcs",
        ],
        carina_core::effect::PlanOp::Delete => &[
            "ec2:DeleteVpcEndpoints",
            "ec2:DescribeVpcEndpoints",
            "ec2:DescribeSubnets",
            "ec2:DescribeSecurityGroups",
            "vpc-lattice:DescribeServiceNetworkVpcEndpointAssociation",
            "ec2:CreateTags",
            "ec2:DeleteTags",
            "vpce:AllowMultiRegion",
            "ec2:DescribeVpcs",
        ],
    }
}
