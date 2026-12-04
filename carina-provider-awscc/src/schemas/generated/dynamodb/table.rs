//! table schema definition for AWS Cloud Control
//!
//! Auto-generated from CloudFormation schema: AWS::DynamoDB::Table
//!
//! DO NOT EDIT MANUALLY - regenerate with carina-codegen

use crate::schemas::awscc_types::DocumentedIamGrammar;
use crate::schemas::config::{AwsccSchemaConfig, TagsProperty, TagsWire};
use carina_core::schema::{
    AttributeSchema, AttributeType, FieldGroup, ResourceSchema, StructField,
};

pub fn arn() -> AttributeType {
    AttributeType::string_member(
        crate::schemas::string_identity::StringIdentity::DynamodbTableArn.identity_layer(),
        carina_core::schema::StringMemberConstraints::new(None, None),
    )
}

const VALID_ATTRIBUTE_DEFINITION_ATTRIBUTE_TYPE: &[&str] = &["S", "N", "B"];

const VALID_BILLING_MODE: &[&str] = &["PAY_PER_REQUEST", "PROVISIONED"];

const VALID_CONTRIBUTOR_INSIGHTS_SPECIFICATION_MODE: &[&str] =
    &["ACCESSED_AND_THROTTLED_KEYS", "THROTTLED_KEYS"];

const VALID_IMPORT_SOURCE_SPECIFICATION_INPUT_COMPRESSION_TYPE: &[&str] = &["GZIP", "ZSTD", "NONE"];

const VALID_IMPORT_SOURCE_SPECIFICATION_INPUT_FORMAT: &[&str] = &["CSV", "DYNAMODB_JSON", "ION"];

const VALID_KEY_SCHEMA_KEY_TYPE: &[&str] = &["HASH", "RANGE"];

const VALID_KINESIS_STREAM_SPECIFICATION_APPROXIMATE_CREATION_DATE_TIME_PRECISION: &[&str] =
    &["MICROSECOND", "MILLISECOND"];

const VALID_PROJECTION_PROJECTION_TYPE: &[&str] = &["KEYS_ONLY", "INCLUDE", "ALL"];

const VALID_SSE_SPECIFICATION_SSE_TYPE: &[&str] = &["AES256", "KMS"];

const VALID_STREAM_SPECIFICATION_STREAM_VIEW_TYPE: &[&str] =
    &["KEYS_ONLY", "NEW_IMAGE", "OLD_IMAGE", "NEW_AND_OLD_IMAGES"];

const VALID_TABLE_CLASS: &[&str] = &["STANDARD", "STANDARD_INFREQUENT_ACCESS"];

/// Returns the schema config for dynamodb_table (AWS::DynamoDB::Table)
#[rustfmt::skip]
pub fn dynamodb_table_config() -> AwsccSchemaConfig {
    let mut schema = ResourceSchema::new("dynamodb.Table")
        .with_description("The ``AWS::DynamoDB::Table`` resource creates a DDB table. For more information, see [CreateTable](https://docs.aws.amazon.com/amazondynamodb/latest/APIReference/API_CreateTable.html) in the *API Reference*.  You should be aware of the following behaviors when working with DDB tables:   +  CFNlong typically creates DDB tables in parallel. However, if your template includes multiple DDB tables with indexes, you must declare dependencies so that the tables are created sequentially. DDBlong limits the number of tables with secondary indexes that are in the creating state. If you create multiple tables with indexes at the same time, DDB returns an error and the stack operation fails. For an example, see [DynamoDB Table with a DependsOn Attribute](https://docs.aws.amazon.com/AWSCloudFormation/latest/UserGuide/aws-resource-dynamodb-table.html#aws-resource-dynamodb-table--examples--DynamoDB_Table_with_a_DependsOn_Attribute).       Our guidance is to use the latest schema documented for your CFNlong templates. This schema supports the provisioning of all table settings below. When using this schema in your CFNlong templates, please ensure that your Identity and Access Management (IAM) policies are updated with appropriate permissions to allow for the authorization of these setting changes.");
    #[inline(never)]
    fn build_arn_attribute() -> AttributeSchema {
        AttributeSchema::provider_populated("arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::DynamodbTableArn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)))
                .with_description(" (read-only)")
                .with_provider_name("Arn")
            .build()
    }
    schema = schema.attribute(build_arn_attribute());
    #[inline(never)]
    fn build_attribute_definitions_attribute() -> AttributeSchema {
        AttributeSchema::optional("attribute_definitions", AttributeType::refined_list(AttributeType::struct_("AttributeDefinition".to_string(), vec![StructField::required("attribute_name", AttributeType::refined_string(None, None, Some((Some(1), Some(255))), None)).with_description("A name for the attribute.").with_provider_name("AttributeName").build(),
                    StructField::required("attribute_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("AttributeType", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.AttributeDefinition").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["S".to_string(), "N".to_string(), "B".to_string()]), vec![("S".to_string(), "s".to_string()), ("N".to_string(), "n".to_string()), ("B".to_string(), "b".to_string())], None, None)).with_description("The data type for the attribute, where: + ``S`` - the attribute is of type String + ``N`` - the attribute is of type Number + ``B`` - the attribute is of type Binary").with_provider_name("AttributeType").build()]), true, None, carina_core::schema::ListElements::Unique))
                .with_description("A list of attributes that describe the key schema for the table and indexes. This property is required to create a DDB table. Update requires: [Some interruptions](https://docs.aws.amazon.com/AWSCloudFormation/latest/UserGuide/using-cfn-updating-stacks-update-behaviors.html#update-some-interrupt). Replacement if you edit an existing AttributeDefinition.")
                .with_provider_name("AttributeDefinitions")
                .with_block_name("attribute_definition")
            .build()
    }
    schema = schema.attribute(build_attribute_definitions_attribute());
    #[inline(never)]
    fn build_billing_mode_attribute() -> AttributeSchema {
        AttributeSchema::optional("billing_mode", AttributeType::enum_(crate::schemas::namespace::awscc_identity("BillingMode", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["PAY_PER_REQUEST".to_string(), "PROVISIONED".to_string()]), vec![("PAY_PER_REQUEST".to_string(), "pay_per_request".to_string()), ("PROVISIONED".to_string(), "provisioned".to_string())], None, None))
                .with_description("Specify how you are charged for read and write throughput and how you manage capacity. Valid values include: + ``PAY_PER_REQUEST`` - We recommend using ``PAY_PER_REQUEST`` for most DynamoDB workloads. ``PAY_PER_REQUEST`` sets the billing mode to [On-demand capacity mode](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/on-demand-capacity-mode.html). + ``PROVISIONED`` - We recommend using ``PROVISIONED`` for steady workloads with predictable growth where capacity requirements can be reliably forecasted. ``PROVISIONED`` sets the billing mode to [Provisioned capacity mode](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/provisioned-capacity-mode.html). If not specified, the default is ``PROVISIONED``.")
                .with_provider_name("BillingMode")
            .build()
    }
    schema = schema.attribute(build_billing_mode_attribute());
    #[inline(never)]
    fn build_contributor_insights_specification_attribute() -> AttributeSchema {
        AttributeSchema::optional("contributor_insights_specification", AttributeType::struct_("ContributorInsightsSpecification".to_string(), vec![StructField::required("enabled", AttributeType::bool()).with_description("Indicates whether CloudWatch Contributor Insights are to be enabled (true) or disabled (false).").with_provider_name("Enabled").build(),
                    StructField::optional("mode", AttributeType::enum_(crate::schemas::namespace::awscc_identity("Mode", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.ContributorInsightsSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["ACCESSED_AND_THROTTLED_KEYS".to_string(), "THROTTLED_KEYS".to_string()]), vec![("ACCESSED_AND_THROTTLED_KEYS".to_string(), "accessed_and_throttled_keys".to_string()), ("THROTTLED_KEYS".to_string(), "throttled_keys".to_string())], None, None)).with_description("Specifies the CloudWatch Contributor Insights mode for a table. Valid values are ``ACCESSED_AND_THROTTLED_KEYS`` (tracks all access and throttled events) or ``THROTTLED_KEYS`` (tracks only throttled events). This setting determines what type of contributor insights data is collected for the table.").with_provider_name("Mode").build()]))
                .with_description("The settings used to specify whether to enable CloudWatch Contributor Insights for the table and define which events to monitor.")
                .with_provider_name("ContributorInsightsSpecification")
            .build()
    }
    schema = schema.attribute(build_contributor_insights_specification_attribute());
    #[inline(never)]
    fn build_deletion_protection_enabled_attribute() -> AttributeSchema {
        AttributeSchema::optional("deletion_protection_enabled", AttributeType::bool())
                .with_description("Determines if a table is protected from deletion. When enabled, the table cannot be deleted by any user or process. This setting is disabled by default. For more information, see [Using deletion protection](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/WorkingWithTables.Basics.html#WorkingWithTables.Basics.DeletionProtection) in the *Developer Guide*.")
                .with_provider_name("DeletionProtectionEnabled")
            .build()
    }
    schema = schema.attribute(build_deletion_protection_enabled_attribute());
    #[inline(never)]
    fn build_global_secondary_indexes_attribute() -> AttributeSchema {
        AttributeSchema::optional("global_secondary_indexes", AttributeType::list(AttributeType::struct_("GlobalSecondaryIndex".to_string(), vec![StructField::optional("contributor_insights_specification", AttributeType::ref_("ContributorInsightsSpecification".to_string())).with_description("The settings used to specify whether to enable CloudWatch Contributor Insights for the global table and define which events to monitor.").with_provider_name("ContributorInsightsSpecification").build(),
                    StructField::required("index_name", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[a-zA-Z0-9_.-]+\\z", carina_core::schema::PatternMatch::Full)), Some((Some(3), Some(255))), None)).with_description("The name of the global secondary index. The name must be unique among all other indexes on this table.").with_provider_name("IndexName").build(),
                    StructField::required("key_schema", AttributeType::refined_list(AttributeType::struct_("KeySchema".to_string(), vec![StructField::required("attribute_name", AttributeType::refined_string(None, None, Some((Some(1), Some(255))), None)).with_description("The name of a key attribute.").with_provider_name("AttributeName").build(),
                    StructField::required("key_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("KeyType", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.GlobalSecondaryIndex.KeySchema").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["HASH".to_string(), "RANGE".to_string()]), vec![("HASH".to_string(), "hash".to_string()), ("RANGE".to_string(), "range".to_string())], None, None)).with_description("The role that this key attribute will assume: + ``HASH`` - partition key + ``RANGE`` - sort key The partition key of an item is also known as its *hash attribute*. The term \"hash attribute\" derives from DynamoDB's usage of an internal hash function to evenly distribute data items across partitions, based on their partition key values. The sort key of an item is also known as its *range attribute*. The term \"range attribute\" derives from the way DynamoDB stores items with the same partition key physically close together, in sorted order by the sort key value.").with_provider_name("KeyType").build()]), true, Some((Some(1), None)), carina_core::schema::ListElements::Unique)).with_description("The complete key schema for a global secondary index, which consists of one or more pairs of attribute names and key types: + ``HASH`` - partition key + ``RANGE`` - sort key The partition key of an item is also known as its *hash attribute*. The term \"hash attribute\" derives from DynamoDB's usage of an internal hash function to evenly distribute data items across partitions, based on their partition key values. The sort key of an item is also known as its *range attribute*. The term \"range attribute\" derives from the way DynamoDB stores items with the same partition key physically close together, in sorted order by the sort key value.").with_provider_name("KeySchema").with_block_name("key_schema").build(),
                    StructField::optional("on_demand_throughput", AttributeType::struct_("OnDemandThroughput".to_string(), vec![StructField::optional("max_read_request_units", AttributeType::refined_int(None, Some((Some(1), None)))).with_description("Maximum number of read request units for the specified table. To specify a maximum ``OnDemandThroughput`` on your table, set the value of ``MaxReadRequestUnits`` as greater than or equal to 1. To remove the maximum ``OnDemandThroughput`` that is currently set on your table, set the value of ``MaxReadRequestUnits`` to -1.").with_provider_name("MaxReadRequestUnits").build(),
                    StructField::optional("max_write_request_units", AttributeType::refined_int(None, Some((Some(1), None)))).with_description("Maximum number of write request units for the specified table. To specify a maximum ``OnDemandThroughput`` on your table, set the value of ``MaxWriteRequestUnits`` as greater than or equal to 1. To remove the maximum ``OnDemandThroughput`` that is currently set on your table, set the value of ``MaxWriteRequestUnits`` to -1.").with_provider_name("MaxWriteRequestUnits").build()])).with_description("The maximum number of read and write units for the specified global secondary index. If you use this parameter, you must specify ``MaxReadRequestUnits``, ``MaxWriteRequestUnits``, or both. You must use either ``OnDemandThroughput`` or ``ProvisionedThroughput`` based on your table's capacity mode.").with_provider_name("OnDemandThroughput").build(),
                    StructField::required("projection", AttributeType::struct_("Projection".to_string(), vec![StructField::optional("non_key_attributes", AttributeType::refined_list(AttributeType::refined_string(None, None, Some((Some(1), Some(255))), None), true, Some((Some(1), Some(20))), carina_core::schema::ListElements::AllowDuplicates)).with_description("Represents the non-key attribute names which will be projected into the index. For global and local secondary indexes, the total count of ``NonKeyAttributes`` summed across all of the secondary indexes, must not exceed 100. If you project the same attribute into two different indexes, this counts as two distinct attributes when determining the total. This limit only applies when you specify the ProjectionType of ``INCLUDE``. You still can specify the ProjectionType of ``ALL`` to project all attributes from the source table, even if the table has more than 100 attributes.").with_provider_name("NonKeyAttributes").build(),
                    StructField::optional("projection_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("ProjectionType", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.GlobalSecondaryIndex.Projection").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["KEYS_ONLY".to_string(), "INCLUDE".to_string(), "ALL".to_string()]), vec![("KEYS_ONLY".to_string(), "keys_only".to_string()), ("INCLUDE".to_string(), "include".to_string()), ("ALL".to_string(), "all".to_string())], None, None)).with_description("The set of attributes that are projected into the index: + ``KEYS_ONLY`` - Only the index and primary keys are projected into the index. + ``INCLUDE`` - In addition to the attributes described in ``KEYS_ONLY``, the secondary index will include other non-key attributes that you specify. + ``ALL`` - All of the table attributes are projected into the index. When using the DynamoDB console, ``ALL`` is selected by default.").with_provider_name("ProjectionType").build()])).with_description("Represents attributes that are copied (projected) from the table into the global secondary index. These are in addition to the primary key attributes and index key attributes, which are automatically projected.").with_provider_name("Projection").build(),
                    StructField::optional("provisioned_throughput", AttributeType::struct_("ProvisionedThroughput".to_string(), vec![StructField::required("read_capacity_units", AttributeType::refined_int(None, Some((Some(1), None)))).with_description("The maximum number of strongly consistent reads consumed per second before DynamoDB returns a ``ThrottlingException``. For more information, see [Specifying Read and Write Requirements](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/ProvisionedThroughput.html) in the *Amazon DynamoDB Developer Guide*. If read/write capacity mode is ``PAY_PER_REQUEST`` the value is set to 0.").with_provider_name("ReadCapacityUnits").build(),
                    StructField::required("write_capacity_units", AttributeType::refined_int(None, Some((Some(1), None)))).with_description("The maximum number of writes consumed per second before DynamoDB returns a ``ThrottlingException``. For more information, see [Specifying Read and Write Requirements](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/ProvisionedThroughput.html) in the *Amazon DynamoDB Developer Guide*. If read/write capacity mode is ``PAY_PER_REQUEST`` the value is set to 0.").with_provider_name("WriteCapacityUnits").build()])).with_description("Represents the provisioned throughput settings for the specified global secondary index. You must use either ``OnDemandThroughput`` or ``ProvisionedThroughput`` based on your table's capacity mode. For current minimum and maximum provisioned throughput values, see [Service, Account, and Table Quotas](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/Limits.html) in the *Amazon DynamoDB Developer Guide*.").with_provider_name("ProvisionedThroughput").build(),
                    StructField::optional("warm_throughput", AttributeType::struct_with_field_groups("WarmThroughput".to_string(), vec![StructField::optional("read_units_per_second", AttributeType::refined_int(None, Some((Some(1), None)))).with_description("Represents the number of read operations your base table can instantaneously support.").with_provider_name("ReadUnitsPerSecond").build(),
                    StructField::optional("write_units_per_second", AttributeType::refined_int(None, Some((Some(1), None)))).with_description("Represents the number of write operations your base table can instantaneously support.").with_provider_name("WriteUnitsPerSecond").build()], vec![FieldGroup::at_least_one(["read_units_per_second", "write_units_per_second"]).expect("generated at-least-one field group must be valid")])).with_description("Represents the warm throughput value (in read units per second and write units per second) for the specified secondary index. If you use this parameter, you must specify ``ReadUnitsPerSecond``, ``WriteUnitsPerSecond``, or both.").with_provider_name("WarmThroughput").build()])))
                .with_description("Global secondary indexes to be created on the table. You can create up to 20 global secondary indexes. If you update a table to include a new global secondary index, CFNlong initiates the index creation and then proceeds with the stack update. CFNlong doesn't wait for the index to complete creation because the backfilling phase can take a long time, depending on the size of the table. You can't use the index or update the table until the index's status is ``ACTIVE``. You can track its status by using the DynamoDB [DescribeTable](https://docs.aws.amazon.com/cli/latest/reference/dynamodb/describe-table.html) command. If you add or delete an index during an update, we recommend that you don't update any other resources. If your stack fails to update and is rolled back while adding a new index, you must manually delete the index. Updates are not supported. The following are exceptions: + If you update either the contributor insights specification or the provisioned throughput values of global secondary indexes, you can update the table without interruption. + You can delete or add one global secondary index without interruption. If you do both in the same update (for example, by changing the index's logical ID), the update fails.")
                .with_provider_name("GlobalSecondaryIndexes")
                .with_block_name("global_secondary_index")
            .build()
    }
    schema = schema.attribute(build_global_secondary_indexes_attribute());
    #[inline(never)]
    fn build_import_source_specification_attribute() -> AttributeSchema {
        AttributeSchema::optional("import_source_specification", AttributeType::struct_("ImportSourceSpecification".to_string(), vec![StructField::optional("input_compression_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("InputCompressionType", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.ImportSourceSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["GZIP".to_string(), "ZSTD".to_string(), "NONE".to_string()]), vec![("GZIP".to_string(), "gzip".to_string()), ("ZSTD".to_string(), "zstd".to_string()), ("NONE".to_string(), "none".to_string())], None, None)).with_description("Type of compression to be used on the input coming from the imported table.").with_provider_name("InputCompressionType").build(),
                    StructField::required("input_format", AttributeType::enum_(crate::schemas::namespace::awscc_identity("InputFormat", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.ImportSourceSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["CSV".to_string(), "DYNAMODB_JSON".to_string(), "ION".to_string()]), vec![("CSV".to_string(), "csv".to_string()), ("DYNAMODB_JSON".to_string(), "dynamodb_json".to_string()), ("ION".to_string(), "ion".to_string())], None, None)).with_description("The format of the source data. Valid values for ``ImportFormat`` are ``CSV``, ``DYNAMODB_JSON`` or ``ION``.").with_provider_name("InputFormat").build(),
                    StructField::optional("input_format_options", AttributeType::struct_("InputFormatOptions".to_string(), vec![StructField::optional("csv", AttributeType::struct_("Csv".to_string(), vec![StructField::optional("delimiter", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[,;:|\\t ]\\z", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(1))), None)).with_description("The delimiter used for separating items in the CSV file being imported.").with_provider_name("Delimiter").build(),
                    StructField::optional("header_list", AttributeType::refined_list(AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[\\x20-\\x21\\x23-\\x2B\\x2D-\\x7E]*\\z", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(65536))), None), true, Some((Some(1), Some(255))), carina_core::schema::ListElements::Unique)).with_description("List of the headers used to specify a common header for all source CSV files being imported. If this field is specified then the first line of each CSV file is treated as data instead of the header. If this field is not specified the the first line of each CSV file is treated as the header.").with_provider_name("HeaderList").build()])).with_description("The options for imported source files in CSV format. The values are Delimiter and HeaderList.").with_provider_name("Csv").build()])).with_description("Additional properties that specify how the input is formatted,").with_provider_name("InputFormatOptions").build(),
                    StructField::required("s3_bucket_source", AttributeType::struct_("S3BucketSource".to_string(), vec![StructField::required("s3_bucket", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[a-z0-9A-Z]+[\\.\\-\\w]*[a-z0-9A-Z]+\\z", carina_core::schema::PatternMatch::Full)), Some((None, Some(255))), None)).with_description("The S3 bucket that is being imported from.").with_provider_name("S3Bucket").build(),
                    StructField::optional("s3_bucket_owner", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::AccountId.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The account number of the S3 bucket that is being imported from. If the bucket is owned by the requester this is optional.").with_provider_name("S3BucketOwner").build(),
                    StructField::optional("s3_key_prefix", AttributeType::refined_string(None, None, Some((None, Some(1024))), None)).with_description("The key prefix shared by all S3 Objects that are being imported.").with_provider_name("S3KeyPrefix").build()])).with_description("The S3 bucket that provides the source for the import.").with_provider_name("S3BucketSource").build()]))
                .create_only()
                .write_only()
                .with_description("Specifies the properties of data being imported from the S3 bucket source to the\" table. If you specify the ``ImportSourceSpecification`` property, and also specify either the ``StreamSpecification``, the ``TableClass`` property, the ``DeletionProtectionEnabled`` property, or the ``WarmThroughput`` property, the IAM entity creating/updating stack must have ``UpdateTable`` permission.")
                .with_provider_name("ImportSourceSpecification")
            .build()
    }
    schema = schema.attribute(build_import_source_specification_attribute());
    #[inline(never)]
    fn build_key_schema_attribute() -> AttributeSchema {
        AttributeSchema::required("key_schema", AttributeType::refined_list(AttributeType::struct_("KeySchema".to_string(), vec![StructField::required("attribute_name", AttributeType::refined_string(None, None, Some((Some(1), Some(255))), None)).with_description("The name of a key attribute.").with_provider_name("AttributeName").build(),
                    StructField::required("key_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("KeyType", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.KeySchema").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["HASH".to_string(), "RANGE".to_string()]), vec![("HASH".to_string(), "hash".to_string()), ("RANGE".to_string(), "range".to_string())], None, None)).with_description("The role that this key attribute will assume: + ``HASH`` - partition key + ``RANGE`` - sort key The partition key of an item is also known as its *hash attribute*. The term \"hash attribute\" derives from DynamoDB's usage of an internal hash function to evenly distribute data items across partitions, based on their partition key values. The sort key of an item is also known as its *range attribute*. The term \"range attribute\" derives from the way DynamoDB stores items with the same partition key physically close together, in sorted order by the sort key value.").with_provider_name("KeyType").build()]), true, Some((Some(1), Some(2))), carina_core::schema::ListElements::Unique))
                .with_description("Specifies the attributes that make up the primary key for the table. The attributes in the ``KeySchema`` property must also be defined in the ``AttributeDefinitions`` property.")
                .with_provider_name("KeySchema")
                .with_block_name("key_schema")
            .build()
    }
    schema = schema.attribute(build_key_schema_attribute());
    #[inline(never)]
    fn build_kinesis_stream_specification_attribute() -> AttributeSchema {
        AttributeSchema::optional("kinesis_stream_specification", AttributeType::struct_("KinesisStreamSpecification".to_string(), vec![StructField::optional("approximate_creation_date_time_precision", AttributeType::enum_(crate::schemas::namespace::awscc_identity("ApproximateCreationDateTimePrecision", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.KinesisStreamSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["MICROSECOND".to_string(), "MILLISECOND".to_string()]), vec![("MICROSECOND".to_string(), "microsecond".to_string()), ("MILLISECOND".to_string(), "millisecond".to_string())], None, None)).with_description("The precision for the time and date that the stream was created.").with_provider_name("ApproximateCreationDateTimePrecision").build(),
                    StructField::required("stream_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The ARN for a specific Kinesis data stream. Length Constraints: Minimum length of 37. Maximum length of 1024.").with_provider_name("StreamArn").build()]))
                .with_description("The Kinesis Data Streams configuration for the specified table.")
                .with_provider_name("KinesisStreamSpecification")
            .build()
    }
    schema = schema.attribute(build_kinesis_stream_specification_attribute());
    #[inline(never)]
    fn build_local_secondary_indexes_attribute() -> AttributeSchema {
        AttributeSchema::optional("local_secondary_indexes", AttributeType::refined_list(AttributeType::struct_("LocalSecondaryIndex".to_string(), vec![StructField::required("index_name", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[a-zA-Z0-9_.-]+\\z", carina_core::schema::PatternMatch::Full)), Some((Some(3), Some(255))), None)).with_description("The name of the local secondary index. The name must be unique among all other indexes on this table.").with_provider_name("IndexName").build(),
                    StructField::required("key_schema", AttributeType::refined_list(AttributeType::struct_("KeySchema".to_string(), vec![StructField::required("attribute_name", AttributeType::refined_string(None, None, Some((Some(1), Some(255))), None)).with_description("The name of a key attribute.").with_provider_name("AttributeName").build(),
                    StructField::required("key_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("KeyType", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.LocalSecondaryIndex.KeySchema").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["HASH".to_string(), "RANGE".to_string()]), vec![("HASH".to_string(), "hash".to_string()), ("RANGE".to_string(), "range".to_string())], None, None)).with_description("The role that this key attribute will assume: + ``HASH`` - partition key + ``RANGE`` - sort key The partition key of an item is also known as its *hash attribute*. The term \"hash attribute\" derives from DynamoDB's usage of an internal hash function to evenly distribute data items across partitions, based on their partition key values. The sort key of an item is also known as its *range attribute*. The term \"range attribute\" derives from the way DynamoDB stores items with the same partition key physically close together, in sorted order by the sort key value.").with_provider_name("KeyType").build()]), true, Some((Some(1), None)), carina_core::schema::ListElements::Unique)).with_description("The complete key schema for the local secondary index, consisting of one or more pairs of attribute names and key types: + ``HASH`` - partition key + ``RANGE`` - sort key The partition key of an item is also known as its *hash attribute*. The term \"hash attribute\" derives from DynamoDB's usage of an internal hash function to evenly distribute data items across partitions, based on their partition key values. The sort key of an item is also known as its *range attribute*. The term \"range attribute\" derives from the way DynamoDB stores items with the same partition key physically close together, in sorted order by the sort key value.").with_provider_name("KeySchema").with_block_name("key_schema").build(),
                    StructField::required("projection", AttributeType::ref_("Projection".to_string())).with_description("Represents attributes that are copied (projected) from the table into the local secondary index. These are in addition to the primary key attributes and index key attributes, which are automatically projected.").with_provider_name("Projection").build()]), true, Some((Some(1), Some(5))), carina_core::schema::ListElements::AllowDuplicates))
                .with_description("Local secondary indexes to be created on the table. You can create up to 5 local secondary indexes. Each index is scoped to a given hash key value. The size of each hash key can be up to 10 gigabytes.")
                .with_provider_name("LocalSecondaryIndexes")
                .with_block_name("local_secondary_index")
            .build()
    }
    schema = schema.attribute(build_local_secondary_indexes_attribute());
    #[inline(never)]
    fn build_on_demand_throughput_attribute() -> AttributeSchema {
        AttributeSchema::optional("on_demand_throughput", AttributeType::ref_("OnDemandThroughput".to_string()))
                .with_description("Sets the maximum number of read and write units for the specified on-demand table. If you use this property, you must specify ``MaxReadRequestUnits``, ``MaxWriteRequestUnits``, or both.")
                .with_provider_name("OnDemandThroughput")
            .build()
    }
    schema = schema.attribute(build_on_demand_throughput_attribute());
    #[inline(never)]
    fn build_point_in_time_recovery_specification_attribute() -> AttributeSchema {
        AttributeSchema::optional("point_in_time_recovery_specification", AttributeType::struct_("PointInTimeRecoverySpecification".to_string(), vec![StructField::optional("point_in_time_recovery_enabled", AttributeType::bool()).with_description("Indicates whether point in time recovery is enabled (true) or disabled (false) on the table.").with_provider_name("PointInTimeRecoveryEnabled").build(),
                    StructField::optional("recovery_period_in_days", AttributeType::refined_int(None, Some((Some(1), Some(35))))).with_description("The number of preceding days for which continuous backups are taken and maintained. Your table data is only recoverable to any point-in-time from within the configured recovery period. This parameter is optional. If no value is provided, the value will default to 35.").with_provider_name("RecoveryPeriodInDays").build()]))
                .with_description("The settings used to enable point in time recovery.")
                .with_provider_name("PointInTimeRecoverySpecification")
            .build()
    }
    schema = schema.attribute(build_point_in_time_recovery_specification_attribute());
    #[inline(never)]
    fn build_provisioned_throughput_attribute() -> AttributeSchema {
        AttributeSchema::optional("provisioned_throughput", AttributeType::ref_("ProvisionedThroughput".to_string()))
                .with_description("Throughput for the specified table, which consists of values for ``ReadCapacityUnits`` and ``WriteCapacityUnits``. For more information about the contents of a provisioned throughput structure, see [Amazon DynamoDB Table ProvisionedThroughput](https://docs.aws.amazon.com/amazondynamodb/latest/APIReference/API_ProvisionedThroughput.html). If you set ``BillingMode`` as ``PROVISIONED``, you must specify this property. If you set ``BillingMode`` as ``PAY_PER_REQUEST``, you cannot specify this property.")
                .with_provider_name("ProvisionedThroughput")
            .build()
    }
    schema = schema.attribute(build_provisioned_throughput_attribute());
    #[inline(never)]
    fn build_resource_policy_attribute() -> AttributeSchema {
        AttributeSchema::optional("resource_policy", AttributeType::struct_("ResourcePolicy".to_string(), vec![StructField::required("policy_document", crate::schemas::type_helpers::policy_seed::iam_policy_document()).with_documented_iam_grammar().with_description("A resource-based policy document that contains permissions to add to the specified DDB table, index, or both. In a CFNshort template, you can provide the policy in JSON or YAML format because CFNshort converts YAML to JSON before submitting it to DDB. For more information about resource-based policies, see [Using resource-based policies for](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/access-control-resource-based.html) and [Resource-based policy examples](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/rbac-examples.html).").with_provider_name("PolicyDocument").build()]))
                .with_description("An AWS resource-based policy document in JSON format that will be attached to the table. When you attach a resource-based policy while creating a table, the policy application is *strongly consistent*. The maximum size supported for a resource-based policy document is 20 KB. DynamoDB counts whitespaces when calculating the size of a policy against this limit. For a full list of all considerations that apply for resource-based policies, see [Resource-based policy considerations](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/rbac-considerations.html). You need to specify the ``CreateTable`` and ``PutResourcePolicy`` IAM actions for authorizing a user to create a table with a resource-based policy.")
                .with_provider_name("ResourcePolicy")
            .build()
    }
    schema = schema.attribute(build_resource_policy_attribute());
    #[inline(never)]
    fn build_sse_specification_attribute() -> AttributeSchema {
        AttributeSchema::optional("sse_specification", AttributeType::struct_("SSESpecification".to_string(), vec![StructField::optional("kms_master_key_id", crate::schemas::catalog::kms_key_reference()).with_description("The KMS key that should be used for the KMS encryption. To specify a key, use its key ID, Amazon Resource Name (ARN), alias name, or alias ARN. Note that you should only provide this parameter if the key is different from the default DynamoDB key ``alias/aws/dynamodb``.").with_provider_name("KMSMasterKeyId").build(),
                    StructField::required("sse_enabled", AttributeType::bool()).with_description("Indicates whether server-side encryption is done using an AWS managed key or an AWS owned key. If enabled (true), server-side encryption type is set to ``KMS`` and an AWS managed key is used (KMS charges apply). If disabled (false) or not specified, server-side encryption is set to AWS owned key.").with_provider_name("SSEEnabled").build(),
                    StructField::optional("sse_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("SseType", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.SseSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["AES256".to_string(), "KMS".to_string()]), vec![("AES256".to_string(), "aes256".to_string()), ("KMS".to_string(), "kms".to_string())], None, None)).with_description("Server-side encryption type. The only supported value is: + ``KMS`` - Server-side encryption that uses KMSlong. The key is stored in your account and is managed by KMS (KMS charges apply).").with_provider_name("SSEType").build()]))
                .with_description("Specifies the settings to enable server-side encryption.")
                .with_provider_name("SSESpecification")
            .build()
    }
    schema = schema.attribute(build_sse_specification_attribute());
    #[inline(never)]
    fn build_stream_arn_attribute() -> AttributeSchema {
        AttributeSchema::provider_populated("stream_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)))
                .with_description(" (read-only)")
                .with_provider_name("StreamArn")
            .build()
    }
    schema = schema.attribute(build_stream_arn_attribute());
    #[inline(never)]
    fn build_stream_specification_attribute() -> AttributeSchema {
        AttributeSchema::optional("stream_specification", AttributeType::struct_("StreamSpecification".to_string(), vec![StructField::optional("resource_policy", AttributeType::ref_("ResourcePolicy".to_string())).with_description("Creates or updates a resource-based policy document that contains the permissions for DDB resources, such as a table's streams. Resource-based policies let you define access permissions by specifying who has access to each resource, and the actions they are allowed to perform on each resource. When you remove the ``StreamSpecification`` property from the template, DynamoDB disables the stream but retains any attached resource policy until the stream is deleted after 24 hours. When you modify the ``StreamViewType`` property, DynamoDB creates a new stream and retains the old stream's resource policy. The old stream and its resource policy are deleted after the 24-hour retention period. In a CFNshort template, you can provide the policy in JSON or YAML format because CFNshort converts YAML to JSON before submitting it to DDB. For more information about resource-based policies, see [Using resource-based policies for](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/access-control-resource-based.html) and [Resource-based policy examples](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/rbac-examples.html).").with_provider_name("ResourcePolicy").build(),
                    StructField::required("stream_view_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("StreamViewType", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.StreamSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["KEYS_ONLY".to_string(), "NEW_IMAGE".to_string(), "OLD_IMAGE".to_string(), "NEW_AND_OLD_IMAGES".to_string()]), vec![("KEYS_ONLY".to_string(), "keys_only".to_string()), ("NEW_IMAGE".to_string(), "new_image".to_string()), ("OLD_IMAGE".to_string(), "old_image".to_string()), ("NEW_AND_OLD_IMAGES".to_string(), "new_and_old_images".to_string())], None, None)).with_description("When an item in the table is modified, ``StreamViewType`` determines what information is written to the stream for this table. Valid values for ``StreamViewType`` are: + ``KEYS_ONLY`` - Only the key attributes of the modified item are written to the stream. + ``NEW_IMAGE`` - The entire item, as it appears after it was modified, is written to the stream. + ``OLD_IMAGE`` - The entire item, as it appeared before it was modified, is written to the stream. + ``NEW_AND_OLD_IMAGES`` - Both the new and the old item images of the item are written to the stream.").with_provider_name("StreamViewType").build()]))
                .with_description("The settings for the DDB table stream, which captures changes to items stored in the table. Including this property in your CFNlong template automatically enables streaming.")
                .with_provider_name("StreamSpecification")
            .build()
    }
    schema = schema.attribute(build_stream_specification_attribute());
    #[inline(never)]
    fn build_table_class_attribute() -> AttributeSchema {
        AttributeSchema::optional("table_class", AttributeType::enum_(crate::schemas::namespace::awscc_identity("TableClass", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["STANDARD".to_string(), "STANDARD_INFREQUENT_ACCESS".to_string()]), vec![("STANDARD".to_string(), "standard".to_string()), ("STANDARD_INFREQUENT_ACCESS".to_string(), "standard_infrequent_access".to_string())], None, None))
                .with_description("The table class of the new table. Valid values are ``STANDARD`` and ``STANDARD_INFREQUENT_ACCESS``.")
                .with_provider_name("TableClass")
            .build()
    }
    schema = schema.attribute(build_table_class_attribute());
    #[inline(never)]
    fn build_table_name_attribute() -> AttributeSchema {
        AttributeSchema::optional("table_name", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[a-zA-Z0-9_.-]+\\z", carina_core::schema::PatternMatch::Full)), Some((Some(3), Some(255))), None))
                .create_only()
                .with_description("A name for the table. If you don't specify a name, CFNlong generates a unique physical ID and uses that ID for the table name. For more information, see [Name Type](https://docs.aws.amazon.com/AWSCloudFormation/latest/UserGuide/aws-properties-name.html). If you specify a name, you cannot perform updates that require replacement of this resource. You can perform updates that require no or some interruption. If you must replace the resource, specify a new name.")
                .with_provider_name("TableName")
            .build()
    }
    schema = schema.attribute(build_table_name_attribute());
    #[inline(never)]
    fn build_tags_attribute() -> AttributeSchema {
        AttributeSchema::optional("tags", AttributeType::map_with_key(AttributeType::string(), AttributeType::string()))
                .with_description("An array of key-value pairs to apply to this resource. For more information, see [Tag](https://docs.aws.amazon.com/AWSCloudFormation/latest/UserGuide/aws-properties-resource-tags.html).")
                .with_provider_name("Tags")
                .with_block_name("tag")
            .build()
    }
    schema = schema.attribute(build_tags_attribute());
    #[inline(never)]
    fn build_time_to_live_specification_attribute() -> AttributeSchema {
        AttributeSchema::optional("time_to_live_specification", AttributeType::struct_("TimeToLiveSpecification".to_string(), vec![StructField::optional("attribute_name", AttributeType::refined_string(None, None, Some((Some(1), Some(255))), None)).with_description("The name of the TTL attribute used to store the expiration time for items in the table. + The ``AttributeName`` property is required when enabling the TTL, or when TTL is already enabled. + To update this property, you must first disable TTL and then enable TTL with the new attribute name.").with_provider_name("AttributeName").build(),
                    StructField::required("enabled", AttributeType::bool()).with_description("Indicates whether TTL is to be enabled (true) or disabled (false) on the table.").with_provider_name("Enabled").build()]))
                .with_description("Specifies the Time to Live (TTL) settings for the table. For detailed information about the limits in DynamoDB, see [Limits in Amazon DynamoDB](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/Limits.html) in the Amazon DynamoDB Developer Guide.")
                .with_provider_name("TimeToLiveSpecification")
            .build()
    }
    schema = schema.attribute(build_time_to_live_specification_attribute());
    #[inline(never)]
    fn build_warm_throughput_attribute() -> AttributeSchema {
        AttributeSchema::optional("warm_throughput", AttributeType::ref_("WarmThroughput".to_string()))
                .with_description("Represents the warm throughput (in read units per second and write units per second) for creating a table.")
                .with_provider_name("WarmThroughput")
            .build()
    }
    schema = schema.attribute(build_warm_throughput_attribute());
    schema = schema
        .with_unique_name_attribute("table_name");
    schema = schema.with_declared_validators(vec![carina_provider_protocol::types::ValidatorType::TagsKeyValueCheck]);
    #[inline(never)]
    fn build_schema_def_0() -> AttributeType { AttributeType::struct_("ContributorInsightsSpecification".to_string(), vec![StructField::required("enabled", AttributeType::bool()).with_description("Indicates whether CloudWatch Contributor Insights are to be enabled (true) or disabled (false).").with_provider_name("Enabled").build(),
                    StructField::optional("mode", AttributeType::enum_(crate::schemas::namespace::awscc_identity("Mode", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.ContributorInsightsSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["ACCESSED_AND_THROTTLED_KEYS".to_string(), "THROTTLED_KEYS".to_string()]), vec![("ACCESSED_AND_THROTTLED_KEYS".to_string(), "accessed_and_throttled_keys".to_string()), ("THROTTLED_KEYS".to_string(), "throttled_keys".to_string())], None, None)).with_description("Specifies the CloudWatch Contributor Insights mode for a table. Valid values are ``ACCESSED_AND_THROTTLED_KEYS`` (tracks all access and throttled events) or ``THROTTLED_KEYS`` (tracks only throttled events). This setting determines what type of contributor insights data is collected for the table.").with_provider_name("Mode").build()]) }
    schema = schema.with_def("ContributorInsightsSpecification", build_schema_def_0());
    #[inline(never)]
    fn build_schema_def_1() -> AttributeType { AttributeType::struct_("Csv".to_string(), vec![StructField::optional("delimiter", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[,;:|\\t ]\\z", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(1))), None)).with_description("The delimiter used for separating items in the CSV file being imported.").with_provider_name("Delimiter").build(),
                    StructField::optional("header_list", AttributeType::refined_list(AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[\\x20-\\x21\\x23-\\x2B\\x2D-\\x7E]*\\z", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(65536))), None), true, Some((Some(1), Some(255))), carina_core::schema::ListElements::Unique)).with_description("List of the headers used to specify a common header for all source CSV files being imported. If this field is specified then the first line of each CSV file is treated as data instead of the header. If this field is not specified the the first line of each CSV file is treated as the header.").with_provider_name("HeaderList").build()]) }
    schema = schema.with_def("Csv", build_schema_def_1());
    #[inline(never)]
    fn build_schema_def_2() -> AttributeType { AttributeType::struct_("ImportSourceSpecification".to_string(), vec![StructField::optional("input_compression_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("InputCompressionType", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.ImportSourceSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["GZIP".to_string(), "ZSTD".to_string(), "NONE".to_string()]), vec![("GZIP".to_string(), "gzip".to_string()), ("ZSTD".to_string(), "zstd".to_string()), ("NONE".to_string(), "none".to_string())], None, None)).with_description("Type of compression to be used on the input coming from the imported table.").with_provider_name("InputCompressionType").build(),
                    StructField::required("input_format", AttributeType::enum_(crate::schemas::namespace::awscc_identity("InputFormat", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.ImportSourceSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["CSV".to_string(), "DYNAMODB_JSON".to_string(), "ION".to_string()]), vec![("CSV".to_string(), "csv".to_string()), ("DYNAMODB_JSON".to_string(), "dynamodb_json".to_string()), ("ION".to_string(), "ion".to_string())], None, None)).with_description("The format of the source data. Valid values for ``ImportFormat`` are ``CSV``, ``DYNAMODB_JSON`` or ``ION``.").with_provider_name("InputFormat").build(),
                    StructField::optional("input_format_options", AttributeType::struct_("InputFormatOptions".to_string(), vec![StructField::optional("csv", AttributeType::struct_("Csv".to_string(), vec![StructField::optional("delimiter", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[,;:|\\t ]\\z", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(1))), None)).with_description("The delimiter used for separating items in the CSV file being imported.").with_provider_name("Delimiter").build(),
                    StructField::optional("header_list", AttributeType::refined_list(AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[\\x20-\\x21\\x23-\\x2B\\x2D-\\x7E]*\\z", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(65536))), None), true, Some((Some(1), Some(255))), carina_core::schema::ListElements::Unique)).with_description("List of the headers used to specify a common header for all source CSV files being imported. If this field is specified then the first line of each CSV file is treated as data instead of the header. If this field is not specified the the first line of each CSV file is treated as the header.").with_provider_name("HeaderList").build()])).with_description("The options for imported source files in CSV format. The values are Delimiter and HeaderList.").with_provider_name("Csv").build()])).with_description("Additional properties that specify how the input is formatted,").with_provider_name("InputFormatOptions").build(),
                    StructField::required("s3_bucket_source", AttributeType::struct_("S3BucketSource".to_string(), vec![StructField::required("s3_bucket", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[a-z0-9A-Z]+[\\.\\-\\w]*[a-z0-9A-Z]+\\z", carina_core::schema::PatternMatch::Full)), Some((None, Some(255))), None)).with_description("The S3 bucket that is being imported from.").with_provider_name("S3Bucket").build(),
                    StructField::optional("s3_bucket_owner", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::AccountId.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The account number of the S3 bucket that is being imported from. If the bucket is owned by the requester this is optional.").with_provider_name("S3BucketOwner").build(),
                    StructField::optional("s3_key_prefix", AttributeType::refined_string(None, None, Some((None, Some(1024))), None)).with_description("The key prefix shared by all S3 Objects that are being imported.").with_provider_name("S3KeyPrefix").build()])).with_description("The S3 bucket that provides the source for the import.").with_provider_name("S3BucketSource").build()]) }
    schema = schema.with_def("ImportSourceSpecification", build_schema_def_2());
    #[inline(never)]
    fn build_schema_def_3() -> AttributeType { AttributeType::struct_("InputFormatOptions".to_string(), vec![StructField::optional("csv", AttributeType::struct_("Csv".to_string(), vec![StructField::optional("delimiter", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[,;:|\\t ]\\z", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(1))), None)).with_description("The delimiter used for separating items in the CSV file being imported.").with_provider_name("Delimiter").build(),
                    StructField::optional("header_list", AttributeType::refined_list(AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[\\x20-\\x21\\x23-\\x2B\\x2D-\\x7E]*\\z", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(65536))), None), true, Some((Some(1), Some(255))), carina_core::schema::ListElements::Unique)).with_description("List of the headers used to specify a common header for all source CSV files being imported. If this field is specified then the first line of each CSV file is treated as data instead of the header. If this field is not specified the the first line of each CSV file is treated as the header.").with_provider_name("HeaderList").build()])).with_description("The options for imported source files in CSV format. The values are Delimiter and HeaderList.").with_provider_name("Csv").build()]) }
    schema = schema.with_def("InputFormatOptions", build_schema_def_3());
    #[inline(never)]
    fn build_schema_def_4() -> AttributeType { AttributeType::struct_("KinesisStreamSpecification".to_string(), vec![StructField::optional("approximate_creation_date_time_precision", AttributeType::enum_(crate::schemas::namespace::awscc_identity("ApproximateCreationDateTimePrecision", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.KinesisStreamSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["MICROSECOND".to_string(), "MILLISECOND".to_string()]), vec![("MICROSECOND".to_string(), "microsecond".to_string()), ("MILLISECOND".to_string(), "millisecond".to_string())], None, None)).with_description("The precision for the time and date that the stream was created.").with_provider_name("ApproximateCreationDateTimePrecision").build(),
                    StructField::required("stream_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The ARN for a specific Kinesis data stream. Length Constraints: Minimum length of 37. Maximum length of 1024.").with_provider_name("StreamArn").build()]) }
    schema = schema.with_def("KinesisStreamSpecification", build_schema_def_4());
    #[inline(never)]
    fn build_schema_def_5() -> AttributeType { AttributeType::struct_("OnDemandThroughput".to_string(), vec![StructField::optional("max_read_request_units", AttributeType::refined_int(None, Some((Some(1), None)))).with_description("Maximum number of read request units for the specified table. To specify a maximum ``OnDemandThroughput`` on your table, set the value of ``MaxReadRequestUnits`` as greater than or equal to 1. To remove the maximum ``OnDemandThroughput`` that is currently set on your table, set the value of ``MaxReadRequestUnits`` to -1.").with_provider_name("MaxReadRequestUnits").build(),
                    StructField::optional("max_write_request_units", AttributeType::refined_int(None, Some((Some(1), None)))).with_description("Maximum number of write request units for the specified table. To specify a maximum ``OnDemandThroughput`` on your table, set the value of ``MaxWriteRequestUnits`` as greater than or equal to 1. To remove the maximum ``OnDemandThroughput`` that is currently set on your table, set the value of ``MaxWriteRequestUnits`` to -1.").with_provider_name("MaxWriteRequestUnits").build()]) }
    schema = schema.with_def("OnDemandThroughput", build_schema_def_5());
    #[inline(never)]
    fn build_schema_def_6() -> AttributeType { AttributeType::struct_("PointInTimeRecoverySpecification".to_string(), vec![StructField::optional("point_in_time_recovery_enabled", AttributeType::bool()).with_description("Indicates whether point in time recovery is enabled (true) or disabled (false) on the table.").with_provider_name("PointInTimeRecoveryEnabled").build(),
                    StructField::optional("recovery_period_in_days", AttributeType::refined_int(None, Some((Some(1), Some(35))))).with_description("The number of preceding days for which continuous backups are taken and maintained. Your table data is only recoverable to any point-in-time from within the configured recovery period. This parameter is optional. If no value is provided, the value will default to 35.").with_provider_name("RecoveryPeriodInDays").build()]) }
    schema = schema.with_def("PointInTimeRecoverySpecification", build_schema_def_6());
    #[inline(never)]
    fn build_schema_def_7() -> AttributeType { AttributeType::struct_("Projection".to_string(), vec![StructField::optional("non_key_attributes", AttributeType::refined_list(AttributeType::refined_string(None, None, Some((Some(1), Some(255))), None), true, Some((Some(1), Some(20))), carina_core::schema::ListElements::AllowDuplicates)).with_description("Represents the non-key attribute names which will be projected into the index. For global and local secondary indexes, the total count of ``NonKeyAttributes`` summed across all of the secondary indexes, must not exceed 100. If you project the same attribute into two different indexes, this counts as two distinct attributes when determining the total. This limit only applies when you specify the ProjectionType of ``INCLUDE``. You still can specify the ProjectionType of ``ALL`` to project all attributes from the source table, even if the table has more than 100 attributes.").with_provider_name("NonKeyAttributes").build(),
                    StructField::optional("projection_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("ProjectionType", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.GlobalSecondaryIndex.Projection").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["KEYS_ONLY".to_string(), "INCLUDE".to_string(), "ALL".to_string()]), vec![("KEYS_ONLY".to_string(), "keys_only".to_string()), ("INCLUDE".to_string(), "include".to_string()), ("ALL".to_string(), "all".to_string())], None, None)).with_description("The set of attributes that are projected into the index: + ``KEYS_ONLY`` - Only the index and primary keys are projected into the index. + ``INCLUDE`` - In addition to the attributes described in ``KEYS_ONLY``, the secondary index will include other non-key attributes that you specify. + ``ALL`` - All of the table attributes are projected into the index. When using the DynamoDB console, ``ALL`` is selected by default.").with_provider_name("ProjectionType").build()]) }
    schema = schema.with_def("Projection", build_schema_def_7());
    #[inline(never)]
    fn build_schema_def_8() -> AttributeType { AttributeType::struct_("ProvisionedThroughput".to_string(), vec![StructField::required("read_capacity_units", AttributeType::refined_int(None, Some((Some(1), None)))).with_description("The maximum number of strongly consistent reads consumed per second before DynamoDB returns a ``ThrottlingException``. For more information, see [Specifying Read and Write Requirements](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/ProvisionedThroughput.html) in the *Amazon DynamoDB Developer Guide*. If read/write capacity mode is ``PAY_PER_REQUEST`` the value is set to 0.").with_provider_name("ReadCapacityUnits").build(),
                    StructField::required("write_capacity_units", AttributeType::refined_int(None, Some((Some(1), None)))).with_description("The maximum number of writes consumed per second before DynamoDB returns a ``ThrottlingException``. For more information, see [Specifying Read and Write Requirements](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/ProvisionedThroughput.html) in the *Amazon DynamoDB Developer Guide*. If read/write capacity mode is ``PAY_PER_REQUEST`` the value is set to 0.").with_provider_name("WriteCapacityUnits").build()]) }
    schema = schema.with_def("ProvisionedThroughput", build_schema_def_8());
    #[inline(never)]
    fn build_schema_def_9() -> AttributeType { AttributeType::struct_("ResourcePolicy".to_string(), vec![StructField::required("policy_document", crate::schemas::type_helpers::policy_seed::iam_policy_document()).with_documented_iam_grammar().with_description("A resource-based policy document that contains permissions to add to the specified DDB table, index, or both. In a CFNshort template, you can provide the policy in JSON or YAML format because CFNshort converts YAML to JSON before submitting it to DDB. For more information about resource-based policies, see [Using resource-based policies for](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/access-control-resource-based.html) and [Resource-based policy examples](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/rbac-examples.html).").with_provider_name("PolicyDocument").build()]) }
    schema = schema.with_def("ResourcePolicy", build_schema_def_9());
    #[inline(never)]
    fn build_schema_def_10() -> AttributeType { AttributeType::struct_("S3BucketSource".to_string(), vec![StructField::required("s3_bucket", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[a-z0-9A-Z]+[\\.\\-\\w]*[a-z0-9A-Z]+\\z", carina_core::schema::PatternMatch::Full)), Some((None, Some(255))), None)).with_description("The S3 bucket that is being imported from.").with_provider_name("S3Bucket").build(),
                    StructField::optional("s3_bucket_owner", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::AccountId.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The account number of the S3 bucket that is being imported from. If the bucket is owned by the requester this is optional.").with_provider_name("S3BucketOwner").build(),
                    StructField::optional("s3_key_prefix", AttributeType::refined_string(None, None, Some((None, Some(1024))), None)).with_description("The key prefix shared by all S3 Objects that are being imported.").with_provider_name("S3KeyPrefix").build()]) }
    schema = schema.with_def("S3BucketSource", build_schema_def_10());
    #[inline(never)]
    fn build_schema_def_11() -> AttributeType { AttributeType::struct_("SSESpecification".to_string(), vec![StructField::optional("kms_master_key_id", crate::schemas::catalog::kms_key_reference()).with_description("The KMS key that should be used for the KMS encryption. To specify a key, use its key ID, Amazon Resource Name (ARN), alias name, or alias ARN. Note that you should only provide this parameter if the key is different from the default DynamoDB key ``alias/aws/dynamodb``.").with_provider_name("KMSMasterKeyId").build(),
                    StructField::required("sse_enabled", AttributeType::bool()).with_description("Indicates whether server-side encryption is done using an AWS managed key or an AWS owned key. If enabled (true), server-side encryption type is set to ``KMS`` and an AWS managed key is used (KMS charges apply). If disabled (false) or not specified, server-side encryption is set to AWS owned key.").with_provider_name("SSEEnabled").build(),
                    StructField::optional("sse_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("SseType", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.SseSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["AES256".to_string(), "KMS".to_string()]), vec![("AES256".to_string(), "aes256".to_string()), ("KMS".to_string(), "kms".to_string())], None, None)).with_description("Server-side encryption type. The only supported value is: + ``KMS`` - Server-side encryption that uses KMSlong. The key is stored in your account and is managed by KMS (KMS charges apply).").with_provider_name("SSEType").build()]) }
    schema = schema.with_def("SSESpecification", build_schema_def_11());
    #[inline(never)]
    fn build_schema_def_12() -> AttributeType { AttributeType::struct_("StreamSpecification".to_string(), vec![StructField::optional("resource_policy", AttributeType::ref_("ResourcePolicy".to_string())).with_description("Creates or updates a resource-based policy document that contains the permissions for DDB resources, such as a table's streams. Resource-based policies let you define access permissions by specifying who has access to each resource, and the actions they are allowed to perform on each resource. When you remove the ``StreamSpecification`` property from the template, DynamoDB disables the stream but retains any attached resource policy until the stream is deleted after 24 hours. When you modify the ``StreamViewType`` property, DynamoDB creates a new stream and retains the old stream's resource policy. The old stream and its resource policy are deleted after the 24-hour retention period. In a CFNshort template, you can provide the policy in JSON or YAML format because CFNshort converts YAML to JSON before submitting it to DDB. For more information about resource-based policies, see [Using resource-based policies for](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/access-control-resource-based.html) and [Resource-based policy examples](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/rbac-examples.html).").with_provider_name("ResourcePolicy").build(),
                    StructField::required("stream_view_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("StreamViewType", &crate::schemas::namespace::AwsccNamespace::new("dynamodb.Table.StreamSpecification").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["KEYS_ONLY".to_string(), "NEW_IMAGE".to_string(), "OLD_IMAGE".to_string(), "NEW_AND_OLD_IMAGES".to_string()]), vec![("KEYS_ONLY".to_string(), "keys_only".to_string()), ("NEW_IMAGE".to_string(), "new_image".to_string()), ("OLD_IMAGE".to_string(), "old_image".to_string()), ("NEW_AND_OLD_IMAGES".to_string(), "new_and_old_images".to_string())], None, None)).with_description("When an item in the table is modified, ``StreamViewType`` determines what information is written to the stream for this table. Valid values for ``StreamViewType`` are: + ``KEYS_ONLY`` - Only the key attributes of the modified item are written to the stream. + ``NEW_IMAGE`` - The entire item, as it appears after it was modified, is written to the stream. + ``OLD_IMAGE`` - The entire item, as it appeared before it was modified, is written to the stream. + ``NEW_AND_OLD_IMAGES`` - Both the new and the old item images of the item are written to the stream.").with_provider_name("StreamViewType").build()]) }
    schema = schema.with_def("StreamSpecification", build_schema_def_12());
    #[inline(never)]
    fn build_schema_def_13() -> AttributeType { AttributeType::struct_("TimeToLiveSpecification".to_string(), vec![StructField::optional("attribute_name", AttributeType::refined_string(None, None, Some((Some(1), Some(255))), None)).with_description("The name of the TTL attribute used to store the expiration time for items in the table. + The ``AttributeName`` property is required when enabling the TTL, or when TTL is already enabled. + To update this property, you must first disable TTL and then enable TTL with the new attribute name.").with_provider_name("AttributeName").build(),
                    StructField::required("enabled", AttributeType::bool()).with_description("Indicates whether TTL is to be enabled (true) or disabled (false) on the table.").with_provider_name("Enabled").build()]) }
    schema = schema.with_def("TimeToLiveSpecification", build_schema_def_13());
    #[inline(never)]
    fn build_schema_def_14() -> AttributeType { AttributeType::struct_with_field_groups("WarmThroughput".to_string(), vec![StructField::optional("read_units_per_second", AttributeType::refined_int(None, Some((Some(1), None)))).with_description("Represents the number of read operations your base table can instantaneously support.").with_provider_name("ReadUnitsPerSecond").build(),
                    StructField::optional("write_units_per_second", AttributeType::refined_int(None, Some((Some(1), None)))).with_description("Represents the number of write operations your base table can instantaneously support.").with_provider_name("WriteUnitsPerSecond").build()], vec![FieldGroup::at_least_one(["read_units_per_second", "write_units_per_second"]).expect("generated at-least-one field group must be valid")]) }
    schema = schema.with_def("WarmThroughput", build_schema_def_14());
    AwsccSchemaConfig {
        aws_type_name: "AWS::DynamoDB::Table",
        resource_type_name: "dynamodb.Table",
        primary_identifier: &[crate::schemas::config::PrimaryIdentifierAttribute { provider_name: "TableName", dsl_name: "table_name", origin: crate::schemas::config::IdentifierOrigin::CallerDetermined }],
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
        "dynamodb.Table",
        &[
            ("attribute_type", VALID_ATTRIBUTE_DEFINITION_ATTRIBUTE_TYPE),
            ("billing_mode", VALID_BILLING_MODE),
            ("mode", VALID_CONTRIBUTOR_INSIGHTS_SPECIFICATION_MODE),
            (
                "input_compression_type",
                VALID_IMPORT_SOURCE_SPECIFICATION_INPUT_COMPRESSION_TYPE,
            ),
            (
                "input_format",
                VALID_IMPORT_SOURCE_SPECIFICATION_INPUT_FORMAT,
            ),
            ("key_type", VALID_KEY_SCHEMA_KEY_TYPE),
            (
                "approximate_creation_date_time_precision",
                VALID_KINESIS_STREAM_SPECIFICATION_APPROXIMATE_CREATION_DATE_TIME_PRECISION,
            ),
            ("projection_type", VALID_PROJECTION_PROJECTION_TYPE),
            ("sse_type", VALID_SSE_SPECIFICATION_SSE_TYPE),
            (
                "stream_view_type",
                VALID_STREAM_SPECIFICATION_STREAM_VIEW_TYPE,
            ),
            ("table_class", VALID_TABLE_CLASS),
        ],
    )
}

/// Returns the IAM permissions declared by the CloudFormation handler for this operation.
pub fn required_permissions(op: carina_core::effect::PlanOp) -> &'static [&'static str] {
    match op {
        carina_core::effect::PlanOp::Create => &[
            "dynamodb:CreateTable",
            "dynamodb:DescribeImport",
            "dynamodb:DescribeTable",
            "dynamodb:DescribeTimeToLive",
            "dynamodb:UpdateTimeToLive",
            "dynamodb:UpdateContributorInsights",
            "dynamodb:UpdateContinuousBackups",
            "dynamodb:DescribeContinuousBackups",
            "dynamodb:DescribeContributorInsights",
            "dynamodb:EnableKinesisStreamingDestination",
            "dynamodb:DisableKinesisStreamingDestination",
            "dynamodb:DescribeKinesisStreamingDestination",
            "dynamodb:ImportTable",
            "dynamodb:ListTagsOfResource",
            "dynamodb:TagResource",
            "dynamodb:UpdateTable",
            "dynamodb:GetResourcePolicy",
            "dynamodb:PutResourcePolicy",
            "dynamodb:CreateTableReplica",
            "dynamodb:Scan",
            "dynamodb:Query",
            "dynamodb:UpdateItem",
            "dynamodb:PutItem",
            "dynamodb:GetItem",
            "dynamodb:DeleteItem",
            "dynamodb:BatchWriteItem",
            "dynamodb:AssociateTableReplica",
            "kinesis:DescribeStream",
            "kinesis:PutRecords",
            "iam:CreateServiceLinkedRole",
            "kms:CreateGrant",
            "kms:Decrypt",
            "kms:DescribeKey",
            "kms:ListAliases",
            "kms:Encrypt",
            "kms:RevokeGrant",
            "logs:CreateLogGroup",
            "logs:CreateLogStream",
            "logs:DescribeLogGroups",
            "logs:DescribeLogStreams",
            "logs:PutLogEvents",
            "logs:PutRetentionPolicy",
            "s3:GetObject",
            "s3:GetObjectMetadata",
            "s3:ListBucket",
        ],
        carina_core::effect::PlanOp::Read => &[
            "dynamodb:DescribeTable",
            "dynamodb:DescribeContinuousBackups",
            "dynamodb:DescribeContributorInsights",
            "dynamodb:DescribeKinesisStreamingDestination",
            "dynamodb:ListTagsOfResource",
            "dynamodb:GetResourcePolicy",
            "dynamodb:DescribeTimeToLive",
        ],
        carina_core::effect::PlanOp::Update => &[
            "dynamodb:UpdateTable",
            "dynamodb:DescribeTable",
            "dynamodb:DescribeTimeToLive",
            "dynamodb:UpdateTimeToLive",
            "dynamodb:UpdateContinuousBackups",
            "dynamodb:UpdateContributorInsights",
            "dynamodb:UpdateKinesisStreamingDestination",
            "dynamodb:DescribeContinuousBackups",
            "dynamodb:DescribeKinesisStreamingDestination",
            "dynamodb:ListTagsOfResource",
            "dynamodb:TagResource",
            "dynamodb:UntagResource",
            "dynamodb:DescribeContributorInsights",
            "dynamodb:EnableKinesisStreamingDestination",
            "dynamodb:DisableKinesisStreamingDestination",
            "dynamodb:GetResourcePolicy",
            "dynamodb:PutResourcePolicy",
            "dynamodb:DeleteResourcePolicy",
            "dynamodb:CreateTable",
            "dynamodb:CreateTableReplica",
            "dynamodb:Scan",
            "dynamodb:Query",
            "dynamodb:UpdateItem",
            "dynamodb:PutItem",
            "dynamodb:GetItem",
            "dynamodb:DeleteItem",
            "dynamodb:BatchWriteItem",
            "dynamodb:AssociateTableReplica",
            "kinesis:DescribeStream",
            "kinesis:PutRecords",
            "iam:CreateServiceLinkedRole",
            "kms:CreateGrant",
            "kms:DescribeKey",
            "kms:ListAliases",
            "kms:RevokeGrant",
        ],
        carina_core::effect::PlanOp::Delete => &["dynamodb:DeleteTable", "dynamodb:DescribeTable"],
    }
}
