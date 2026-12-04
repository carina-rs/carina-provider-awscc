//! flow_log schema definition for AWS Cloud Control
//!
//! Auto-generated from CloudFormation schema: AWS::EC2::FlowLog
//!
//! DO NOT EDIT MANUALLY - regenerate with carina-codegen

use crate::schemas::config::{AwsccSchemaConfig, TagsProperty, TagsWire};
use carina_core::schema::{AttributeSchema, AttributeType, ResourceSchema, StructField};

const VALID_LOG_DESTINATION_TYPE: &[&str] = &["cloud-watch-logs", "s3", "kinesis-data-firehose"];

const VALID_RESOURCE_TYPE: &[&str] = &[
    "NetworkInterface",
    "Subnet",
    "VPC",
    "TransitGateway",
    "TransitGatewayAttachment",
    "RegionalNatGateway",
];

const VALID_TRAFFIC_TYPE: &[&str] = &["ACCEPT", "ALL", "REJECT"];

/// Returns the schema config for ec2_flow_log (AWS::EC2::FlowLog)
#[rustfmt::skip]
pub fn ec2_flow_log_config() -> AwsccSchemaConfig {
    let mut schema = ResourceSchema::new("ec2.FlowLog")
        .with_description("Specifies a VPC flow log, which enables you to capture IP traffic for a specific network interface, subnet, or VPC.");
    #[inline(never)]
    fn build_deliver_cross_account_role_attribute() -> AttributeSchema {
        AttributeSchema::optional("deliver_cross_account_role", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::IamRoleArn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)))
                .create_only()
                .with_description("The ARN of the IAM role that allows Amazon EC2 to publish flow logs across accounts.")
                .with_provider_name("DeliverCrossAccountRole")
            .build()
    }
    schema = schema.attribute(build_deliver_cross_account_role_attribute());
    #[inline(never)]
    fn build_deliver_logs_permission_arn_attribute() -> AttributeSchema {
        AttributeSchema::optional("deliver_logs_permission_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::IamRoleArn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)))
                .create_only()
                .with_description("The ARN for the IAM role that permits Amazon EC2 to publish flow logs to a CloudWatch Logs log group in your account. If you specify LogDestinationType as s3 or kinesis-data-firehose, do not specify DeliverLogsPermissionArn or LogGroupName.")
                .with_provider_name("DeliverLogsPermissionArn")
            .build()
    }
    schema = schema.attribute(build_deliver_logs_permission_arn_attribute());
    #[inline(never)]
    fn build_destination_options_attribute() -> AttributeSchema {
        AttributeSchema::optional("destination_options", AttributeType::struct_("DestinationOptions".to_string(), vec![StructField::required("file_format", AttributeType::enum_(crate::schemas::namespace::awscc_identity("FileFormat", &crate::schemas::namespace::AwsccNamespace::new("ec2.FlowLog.DestinationOptions").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["plain-text".to_string(), "parquet".to_string()]), vec![("plain-text".to_string(), "plain_text".to_string()), ("parquet".to_string(), "parquet".to_string())], None, None)).with_provider_name("FileFormat").build(),
                    StructField::required("hive_compatible_partitions", AttributeType::bool()).with_provider_name("HiveCompatiblePartitions").build(),
                    StructField::required("per_hour_partition", AttributeType::bool()).with_provider_name("PerHourPartition").build()]))
                .create_only()
                .with_provider_name("DestinationOptions")
            .build()
    }
    schema = schema.attribute(build_destination_options_attribute());
    #[inline(never)]
    fn build_id_attribute() -> AttributeSchema {
        AttributeSchema::provider_populated("id", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Ec2FlowLogId.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)))
                .with_description("The Flow Log ID (read-only)")
                .with_provider_name("Id")
            .build()
    }
    schema = schema.attribute(build_id_attribute());
    #[inline(never)]
    fn build_log_destination_attribute() -> AttributeSchema {
        AttributeSchema::optional("log_destination", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)))
                .create_only()
                .with_description("Specifies the destination to which the flow log data is to be published. Flow log data can be published to a CloudWatch Logs log group, an Amazon S3 bucket, or a Kinesis Firehose stream. The value specified for this parameter depends on the value specified for LogDestinationType.")
                .with_provider_name("LogDestination")
            .build()
    }
    schema = schema.attribute(build_log_destination_attribute());
    #[inline(never)]
    fn build_log_destination_type_attribute() -> AttributeSchema {
        AttributeSchema::optional("log_destination_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("LogDestinationType", &crate::schemas::namespace::AwsccNamespace::new("ec2.FlowLog").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["cloud-watch-logs".to_string(), "s3".to_string(), "kinesis-data-firehose".to_string()]), vec![("cloud-watch-logs".to_string(), "cloud_watch_logs".to_string()), ("s3".to_string(), "s3".to_string()), ("kinesis-data-firehose".to_string(), "kinesis_data_firehose".to_string())], None, None))
                .create_only()
                .with_description("Specifies the type of destination to which the flow log data is to be published. Flow log data can be published to CloudWatch Logs or Amazon S3.")
                .with_provider_name("LogDestinationType")
            .build()
    }
    schema = schema.attribute(build_log_destination_type_attribute());
    #[inline(never)]
    fn build_log_format_attribute() -> AttributeSchema {
        AttributeSchema::optional("log_format", AttributeType::string())
                .create_only()
                .with_description("The fields to include in the flow log record, in the order in which they should appear.")
                .with_provider_name("LogFormat")
            .build()
    }
    schema = schema.attribute(build_log_format_attribute());
    #[inline(never)]
    fn build_log_group_name_attribute() -> AttributeSchema {
        AttributeSchema::optional("log_group_name", AttributeType::string())
                .create_only()
                .with_description("The name of a new or existing CloudWatch Logs log group where Amazon EC2 publishes your flow logs. If you specify LogDestinationType as s3 or kinesis-data-firehose, do not specify DeliverLogsPermissionArn or LogGroupName.")
                .with_provider_name("LogGroupName")
            .build()
    }
    schema = schema.attribute(build_log_group_name_attribute());
    #[inline(never)]
    fn build_max_aggregation_interval_attribute() -> AttributeSchema {
        AttributeSchema::optional("max_aggregation_interval", crate::schemas::catalog::ec2_flow_log_max_aggregation_interval())
                .create_only()
                .with_description("The maximum interval of time during which a flow of packets is captured and aggregated into a flow log record. You can specify 60 seconds (1 minute) or 600 seconds (10 minutes).")
                .with_provider_name("MaxAggregationInterval")
            .build()
    }
    schema = schema.attribute(build_max_aggregation_interval_attribute());
    #[inline(never)]
    fn build_resource_id_attribute() -> AttributeSchema {
        AttributeSchema::required("resource_id", AttributeType::string())
                .create_only()
                .with_description("The ID of the subnet, network interface, or VPC for which you want to create a flow log.")
                .with_provider_name("ResourceId")
            .build()
    }
    schema = schema.attribute(build_resource_id_attribute());
    #[inline(never)]
    fn build_resource_type_attribute() -> AttributeSchema {
        AttributeSchema::required("resource_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("ResourceType", &crate::schemas::namespace::AwsccNamespace::new("ec2.FlowLog").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["NetworkInterface".to_string(), "Subnet".to_string(), "VPC".to_string(), "TransitGateway".to_string(), "TransitGatewayAttachment".to_string(), "RegionalNatGateway".to_string()]), vec![("NetworkInterface".to_string(), "network_interface".to_string()), ("Subnet".to_string(), "subnet".to_string()), ("VPC".to_string(), "vpc".to_string()), ("TransitGateway".to_string(), "transit_gateway".to_string()), ("TransitGatewayAttachment".to_string(), "transit_gateway_attachment".to_string()), ("RegionalNatGateway".to_string(), "regional_nat_gateway".to_string())], None, None))
                .create_only()
                .with_description("The type of resource for which to create the flow log. For example, if you specified a VPC ID for the ResourceId property, specify VPC for this property.")
                .with_provider_name("ResourceType")
            .build()
    }
    schema = schema.attribute(build_resource_type_attribute());
    #[inline(never)]
    fn build_tags_attribute() -> AttributeSchema {
        AttributeSchema::optional("tags", AttributeType::map_with_key(AttributeType::refined_string(None, None, Some((None, Some(128))), None), AttributeType::refined_string(None, None, Some((None, Some(256))), None)))
                .with_description("The tags to apply to the flow logs.")
                .with_provider_name("Tags")
                .with_block_name("tag")
            .build()
    }
    schema = schema.attribute(build_tags_attribute());
    #[inline(never)]
    fn build_traffic_type_attribute() -> AttributeSchema {
        AttributeSchema::optional("traffic_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("TrafficType", &crate::schemas::namespace::AwsccNamespace::new("ec2.FlowLog").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["ACCEPT".to_string(), "ALL".to_string(), "REJECT".to_string()]), vec![("ACCEPT".to_string(), "accept".to_string()), ("ALL".to_string(), "all".to_string()), ("REJECT".to_string(), "reject".to_string())], None, None))
                .create_only()
                .with_description("The type of traffic to log. You can log traffic that the resource accepts or rejects, or all traffic.")
                .with_provider_name("TrafficType")
            .build()
    }
    schema = schema.attribute(build_traffic_type_attribute());
    schema = schema
        .with_conflicting_replacement();
    schema = schema.with_declared_validators(vec![carina_provider_protocol::types::ValidatorType::TagsKeyValueCheck]);
    AwsccSchemaConfig {
        aws_type_name: "AWS::EC2::FlowLog",
        resource_type_name: "ec2.FlowLog",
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
        "ec2.FlowLog",
        &[
            ("log_destination_type", VALID_LOG_DESTINATION_TYPE),
            ("resource_type", VALID_RESOURCE_TYPE),
            ("traffic_type", VALID_TRAFFIC_TYPE),
        ],
    )
}

/// Returns the IAM permissions declared by the CloudFormation handler for this operation.
pub fn required_permissions(op: carina_core::effect::PlanOp) -> &'static [&'static str] {
    match op {
        carina_core::effect::PlanOp::Create => &[
            "ec2:CreateFlowLogs",
            "ec2:DescribeFlowLogs",
            "ec2:CreateTags",
            "iam:PassRole",
            "logs:CreateLogDelivery",
            "s3:GetBucketPolicy",
            "s3:PutBucketPolicy",
        ],
        carina_core::effect::PlanOp::Read => &["ec2:DescribeFlowLogs"],
        carina_core::effect::PlanOp::Update => {
            &["ec2:CreateTags", "ec2:DeleteTags", "ec2:DescribeFlowLogs"]
        }
        carina_core::effect::PlanOp::Delete => &[
            "ec2:DeleteFlowLogs",
            "ec2:DescribeFlowLogs",
            "logs:DeleteLogDelivery",
        ],
    }
}
