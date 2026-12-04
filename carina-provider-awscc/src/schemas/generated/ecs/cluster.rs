//! cluster schema definition for AWS Cloud Control
//!
//! Auto-generated from CloudFormation schema: AWS::ECS::Cluster
//!
//! DO NOT EDIT MANUALLY - regenerate with carina-codegen

use crate::schemas::config::{AwsccSchemaConfig, TagsProperty, TagsWire};
use carina_core::schema::{AttributeSchema, AttributeType, ResourceSchema, StructField};

pub fn arn() -> AttributeType {
    AttributeType::string_member(
        crate::schemas::string_identity::StringIdentity::EcsClusterArn.identity_layer(),
        carina_core::schema::StringMemberConstraints::new(None, None),
    )
}

const VALID_CLUSTER_SETTINGS_NAME: &[&str] = &["containerInsights"];

const VALID_CLUSTER_SETTINGS_VALUE: &[&str] = &["enhanced", "enabled", "disabled"];

const VALID_EXECUTE_COMMAND_CONFIGURATION_LOGGING: &[&str] = &["NONE", "DEFAULT", "OVERRIDE"];

/// Returns the schema config for ecs_cluster (AWS::ECS::Cluster)
#[rustfmt::skip]
pub fn ecs_cluster_config() -> AwsccSchemaConfig {
    let mut schema = ResourceSchema::new("ecs.Cluster")
        .with_description("The ``AWS::ECS::Cluster`` resource creates an Amazon Elastic Container Service (Amazon ECS) cluster.");
    #[inline(never)]
    fn build_arn_attribute() -> AttributeSchema {
        AttributeSchema::provider_populated("arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::EcsClusterArn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)))
                .with_description(" (read-only)")
                .with_provider_name("Arn")
            .build()
    }
    schema = schema.attribute(build_arn_attribute());
    #[inline(never)]
    fn build_capacity_providers_attribute() -> AttributeSchema {
        AttributeSchema::optional("capacity_providers", AttributeType::list(AttributeType::string()))
                .with_description("The short name of one or more capacity providers to associate with the cluster. A capacity provider must be associated with a cluster before it can be included as part of the default capacity provider strategy of the cluster or used in a capacity provider strategy when calling the [CreateService](https://docs.aws.amazon.com/AmazonECS/latest/APIReference/API_CreateService.html) or [RunTask](https://docs.aws.amazon.com/AmazonECS/latest/APIReference/API_RunTask.html) actions. If specifying a capacity provider that uses an Auto Scaling group, the capacity provider must be created but not associated with another cluster. New Auto Scaling group capacity providers can be created with the [CreateCapacityProvider](https://docs.aws.amazon.com/AmazonECS/latest/APIReference/API_CreateCapacityProvider.html) API operation. To use a FARGATElong capacity provider, specify either the ``FARGATE`` or ``FARGATE_SPOT`` capacity providers. The FARGATElong capacity providers are available to all accounts and only need to be associated with a cluster to be used. The [PutCapacityProvider](https://docs.aws.amazon.com/AmazonECS/latest/APIReference/API_PutCapacityProvider.html) API operation is used to update the list of available capacity providers for a cluster after the cluster is created.")
                .with_provider_name("CapacityProviders")
            .build()
    }
    schema = schema.attribute(build_capacity_providers_attribute());
    #[inline(never)]
    fn build_cluster_name_attribute() -> AttributeSchema {
        AttributeSchema::optional("cluster_name", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[a-zA-Z0-9_-]+\\z", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(255))), None))
                .create_only()
                .with_description("A user-generated string that you use to identify your cluster. If you don't specify a name, CFNlong generates a unique physical ID for the name.")
                .with_provider_name("ClusterName")
            .build()
    }
    schema = schema.attribute(build_cluster_name_attribute());
    #[inline(never)]
    fn build_cluster_settings_attribute() -> AttributeSchema {
        AttributeSchema::optional("cluster_settings", AttributeType::list(AttributeType::struct_("ClusterSettings".to_string(), vec![StructField::optional("name", AttributeType::enum_(crate::schemas::namespace::awscc_identity("Name", &crate::schemas::namespace::AwsccNamespace::new("ecs.Cluster.ClusterSettings").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["containerInsights".to_string()]), vec![("containerInsights".to_string(), "container_insights".to_string())], None, None)).with_description("The name of the cluster setting. The value is ``containerInsights``.").with_provider_name("Name").build(),
                    StructField::optional("value", AttributeType::enum_(crate::schemas::namespace::awscc_identity("Value", &crate::schemas::namespace::AwsccNamespace::new("ecs.Cluster.ClusterSettings").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["enhanced".to_string(), "enabled".to_string(), "disabled".to_string()]), vec![("enhanced".to_string(), "enhanced".to_string()), ("enabled".to_string(), "enabled".to_string()), ("disabled".to_string(), "disabled".to_string())], None, None)).with_description("The value to set for the cluster setting. The supported values are ``enhanced``, ``enabled``, and ``disabled``. To use Container Insights with enhanced observability, set the ``containerInsights`` account setting to ``enhanced``. To use Container Insights, set the ``containerInsights`` account setting to ``enabled``. If a cluster value is specified, it will override the ``containerInsights`` value set with [PutAccountSetting](https://docs.aws.amazon.com/AmazonECS/latest/APIReference/API_PutAccountSetting.html) or [PutAccountSettingDefault](https://docs.aws.amazon.com/AmazonECS/latest/APIReference/API_PutAccountSettingDefault.html).").with_provider_name("Value").build()])))
                .with_description("The settings to use when creating a cluster. This parameter is used to turn on CloudWatch Container Insights with enhanced observability or CloudWatch Container Insights for a cluster. Container Insights with enhanced observability provides all the Container Insights metrics, plus additional task and container metrics. This version supports enhanced observability for Amazon ECS clusters using the Amazon EC2 and Fargate launch types. After you configure Container Insights with enhanced observability on Amazon ECS, Container Insights auto-collects detailed infrastructure telemetry from the cluster level down to the container level in your environment and displays these critical performance data in curated dashboards removing the heavy lifting in observability set-up. For more information, see [Monitor Amazon ECS containers using Container Insights with enhanced observability](https://docs.aws.amazon.com/AmazonECS/latest/developerguide/cloudwatch-container-insights.html) in the *Amazon Elastic Container Service Developer Guide*.")
                .with_provider_name("ClusterSettings")
                .with_block_name("cluster_setting")
            .build()
    }
    schema = schema.attribute(build_cluster_settings_attribute());
    #[inline(never)]
    fn build_configuration_attribute() -> AttributeSchema {
        AttributeSchema::optional("configuration", AttributeType::struct_("ClusterConfiguration".to_string(), vec![StructField::optional("execute_command_configuration", AttributeType::struct_("ExecuteCommandConfiguration".to_string(), vec![StructField::optional("kms_key_id", crate::schemas::catalog::kms_key_reference()).with_description("Specify an KMSlong key ID to encrypt the data between the local client and the container.").with_provider_name("KmsKeyId").build(),
                    StructField::optional("log_configuration", AttributeType::struct_("ExecuteCommandLogConfiguration".to_string(), vec![StructField::optional("cloud_watch_encryption_enabled", AttributeType::bool()).with_description("Determines whether to use encryption on the CloudWatch logs. If not specified, encryption will be off.").with_provider_name("CloudWatchEncryptionEnabled").build(),
                    StructField::optional("cloud_watch_log_group_name", AttributeType::string()).with_description("The name of the CloudWatch log group to send logs to. The CloudWatch log group must already be created.").with_provider_name("CloudWatchLogGroupName").build(),
                    StructField::optional("s3_bucket_name", AttributeType::string()).with_description("The name of the S3 bucket to send logs to. The S3 bucket must already be created.").with_provider_name("S3BucketName").build(),
                    StructField::optional("s3_encryption_enabled", AttributeType::bool()).with_description("Determines whether to use encryption on the S3 logs. If not specified, encryption is not used.").with_provider_name("S3EncryptionEnabled").build(),
                    StructField::optional("s3_key_prefix", AttributeType::string()).with_description("An optional folder in the S3 bucket to place logs in.").with_provider_name("S3KeyPrefix").build()])).with_description("The log configuration for the results of the execute command actions. The logs can be sent to CloudWatch Logs or an Amazon S3 bucket. When ``logging=OVERRIDE`` is specified, a ``logConfiguration`` must be provided.").with_provider_name("LogConfiguration").build(),
                    StructField::optional("logging", AttributeType::enum_(crate::schemas::namespace::awscc_identity("Logging", &crate::schemas::namespace::AwsccNamespace::new("ecs.Cluster.ClusterConfiguration.ExecuteCommandConfiguration").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["NONE".to_string(), "DEFAULT".to_string(), "OVERRIDE".to_string()]), vec![("NONE".to_string(), "none".to_string()), ("DEFAULT".to_string(), "default".to_string()), ("OVERRIDE".to_string(), "override".to_string())], None, None)).with_description("The log setting to use for redirecting logs for your execute command results. The following log settings are available. + ``NONE``: The execute command session is not logged. + ``DEFAULT``: The ``awslogs`` configuration in the task definition is used. If no logging parameter is specified, it defaults to this value. If no ``awslogs`` log driver is configured in the task definition, the output won't be logged. + ``OVERRIDE``: Specify the logging details as a part of ``logConfiguration``. If the ``OVERRIDE`` logging option is specified, the ``logConfiguration`` is required.").with_provider_name("Logging").build()])).with_description("The details of the execute command configuration.").with_provider_name("ExecuteCommandConfiguration").build(),
                    StructField::optional("managed_storage_configuration", AttributeType::struct_("ManagedStorageConfiguration".to_string(), vec![StructField::optional("fargate_ephemeral_storage_kms_key_id", crate::schemas::catalog::kms_key_reference()).with_description("Specify the KMSlong key ID for Fargate ephemeral storage. When you specify a ``fargateEphemeralStorageKmsKeyId``, AWS Fargate uses the key to encrypt data at rest in ephemeral storage. For more information about Fargate ephemeral storage encryption, see [Customer managed keys for Fargate ephemeral storage for Amazon ECS](https://docs.aws.amazon.com/AmazonECS/latest/developerguide/fargate-storage-encryption.html) in the *Amazon Elastic Container Service Developer Guide*. The key must be a single Region key.").with_provider_name("FargateEphemeralStorageKmsKeyId").build(),
                    StructField::optional("kms_key_id", crate::schemas::catalog::kms_key_reference()).with_description("Specify a KMSlong key ID to encrypt Amazon ECS managed storage. When you specify a ``kmsKeyId``, Amazon ECS uses the key to encrypt data volumes managed by Amazon ECS that are attached to tasks in the cluster. The following data volumes are managed by Amazon ECS: Amazon EBS. For more information about encryption of Amazon EBS volumes attached to Amazon ECS tasks, see [Encrypt data stored in Amazon EBS volumes for Amazon ECS](https://docs.aws.amazon.com/AmazonECS/latest/developerguide/ebs-kms-encryption.html) in the *Amazon Elastic Container Service Developer Guide*. The key must be a single Region key.").with_provider_name("KmsKeyId").build()])).with_description("The details of the managed storage configuration.").with_provider_name("ManagedStorageConfiguration").build()]))
                .with_description("The execute command and managed storage configuration for the cluster.")
                .with_provider_name("Configuration")
            .build()
    }
    schema = schema.attribute(build_configuration_attribute());
    #[inline(never)]
    fn build_default_capacity_provider_strategy_attribute() -> AttributeSchema {
        AttributeSchema::optional("default_capacity_provider_strategy", AttributeType::list(AttributeType::struct_("CapacityProviderStrategyItem".to_string(), vec![StructField::optional("base", AttributeType::refined_int(None, Some((Some(0), Some(100000))))).with_description("The *base* value designates how many tasks, at a minimum, to run on the specified capacity provider for each service. Only one capacity provider in a capacity provider strategy can have a *base* defined. If no value is specified, the default value of ``0`` is used. Base value characteristics: + Only one capacity provider in a strategy can have a base defined + The default value is ``0`` if not specified + The valid range is 0 to 100,000 + Base requirements are satisfied first before weight distribution").with_provider_name("Base").build(),
                    StructField::optional("capacity_provider", AttributeType::string()).with_description("The short name of the capacity provider. This can be either an AWS managed capacity provider (``FARGATE`` or ``FARGATE_SPOT``) or the name of a custom capacity provider that you created.").with_provider_name("CapacityProvider").build(),
                    StructField::optional("weight", AttributeType::refined_int(None, Some((Some(0), Some(1000))))).with_description("The *weight* value designates the relative percentage of the total number of tasks launched that should use the specified capacity provider. The ``weight`` value is taken into consideration after the ``base`` value, if defined, is satisfied. If no ``weight`` value is specified, the default value of ``0`` is used. When multiple capacity providers are specified within a capacity provider strategy, at least one of the capacity providers must have a weight value greater than zero and any capacity providers with a weight of ``0`` can't be used to place tasks. If you specify multiple capacity providers in a strategy that all have a weight of ``0``, any ``RunTask`` or ``CreateService`` actions using the capacity provider strategy will fail. Weight value characteristics: + Weight is considered after the base value is satisfied + The default value is ``0`` if not specified + The valid range is 0 to 1,000 + At least one capacity provider must have a weight greater than zero + Capacity providers with weight of ``0`` cannot place tasks Task distribution logic: 1. Base satisfaction: The minimum number of tasks specified by the base value are placed on that capacity provider 1. Weight distribution: After base requirements are met, additional tasks are distributed according to weight ratios Examples: Equal Distribution: Two capacity providers both with weight ``1`` will split tasks evenly after base requirements are met. Weighted Distribution: If capacityProviderA has weight ``1`` and capacityProviderB has weight ``4``, then for every 1 task on A, 4 tasks will run on B.").with_provider_name("Weight").build()])))
                .with_description("The default capacity provider strategy for the cluster. When services or tasks are run in the cluster with no launch type or capacity provider strategy specified, the default capacity provider strategy is used.")
                .with_provider_name("DefaultCapacityProviderStrategy")
                .with_block_name("default_capacity_provider_strategy")
            .build()
    }
    schema = schema.attribute(build_default_capacity_provider_strategy_attribute());
    #[inline(never)]
    fn build_service_connect_defaults_attribute() -> AttributeSchema {
        AttributeSchema::optional("service_connect_defaults", AttributeType::struct_("ServiceConnectDefaults".to_string(), vec![StructField::optional("namespace", AttributeType::string()).with_description("The namespace name or full Amazon Resource Name (ARN) of the CMAPlong namespace that's used when you create a service and don't specify a Service Connect configuration. The namespace name can include up to 1024 characters. The name is case-sensitive. The name can't include greater than (>), less than (<), double quotation marks (\"), or slash (/). If you enter an existing namespace name or ARN, then that namespace will be used. Any namespace type is supported. The namespace must be in this account and this AWS Region. If you enter a new name, a CMAPlong namespace will be created. Amazon ECS creates a CMAP namespace with the \"API calls\" method of instance discovery only. This instance discovery method is the \"HTTP\" namespace type in the CLIlong. Other types of instance discovery aren't used by Service Connect. If you update the cluster with an empty string ``\"\"`` for the namespace name, the cluster configuration for Service Connect is removed. Note that the namespace will remain in CMAP and must be deleted separately. For more information about CMAPlong, see [Working with Services](https://docs.aws.amazon.com/cloud-map/latest/dg/working-with-services.html) in the *Developer Guide*.").with_provider_name("Namespace").build()]))
                .write_only()
                .with_description("Use this parameter to set a default Service Connect namespace. After you set a default Service Connect namespace, any new services with Service Connect turned on that are created in the cluster are added as client services in the namespace. This setting only applies to new services that set the ``enabled`` parameter to ``true`` in the ``ServiceConnectConfiguration``. You can set the namespace of each service individually in the ``ServiceConnectConfiguration`` to override this default parameter. Tasks that run in a namespace can use short names to connect to services in the namespace. Tasks can connect to services across all of the clusters in the namespace. Tasks connect through a managed proxy container that collects logs and metrics for increased visibility. Only the tasks that Amazon ECS services create are supported with Service Connect. For more information, see [Service Connect](https://docs.aws.amazon.com/AmazonECS/latest/developerguide/service-connect.html) in the *Amazon Elastic Container Service Developer Guide*.")
                .with_provider_name("ServiceConnectDefaults")
            .build()
    }
    schema = schema.attribute(build_service_connect_defaults_attribute());
    #[inline(never)]
    fn build_tags_attribute() -> AttributeSchema {
        AttributeSchema::optional("tags", AttributeType::map_with_key(AttributeType::string(), AttributeType::string()))
                .with_description("The metadata that you apply to the cluster to help you categorize and organize them. Each tag consists of a key and an optional value. You define both. The following basic restrictions apply to tags: + Maximum number of tags per resource - 50 + For each resource, each tag key must be unique, and each tag key can have only one value. + Maximum key length - 128 Unicode characters in UTF-8 + Maximum value length - 256 Unicode characters in UTF-8 + If your tagging schema is used across multiple services and resources, remember that other services may have restrictions on allowed characters. Generally allowed characters are: letters, numbers, and spaces representable in UTF-8, and the following characters: + - = . _ : / @. + Tag keys and values are case-sensitive. + Do not use ``aws:``, ``AWS:``, or any upper or lowercase combination of such as a prefix for either keys or values as it is reserved for AWS use. You cannot edit or delete tag keys or values with this prefix. Tags with this prefix do not count against your tags per resource limit.")
                .with_provider_name("Tags")
                .with_block_name("tag")
            .build()
    }
    schema = schema.attribute(build_tags_attribute());
    schema = schema
        .with_unique_name_attribute("cluster_name");
    schema = schema.with_declared_validators(vec![carina_provider_protocol::types::ValidatorType::TagsKeyValueCheck]);
    #[inline(never)]
    fn build_schema_def_0() -> AttributeType { AttributeType::struct_("ClusterConfiguration".to_string(), vec![StructField::optional("execute_command_configuration", AttributeType::struct_("ExecuteCommandConfiguration".to_string(), vec![StructField::optional("kms_key_id", crate::schemas::catalog::kms_key_reference()).with_description("Specify an KMSlong key ID to encrypt the data between the local client and the container.").with_provider_name("KmsKeyId").build(),
                    StructField::optional("log_configuration", AttributeType::struct_("ExecuteCommandLogConfiguration".to_string(), vec![StructField::optional("cloud_watch_encryption_enabled", AttributeType::bool()).with_description("Determines whether to use encryption on the CloudWatch logs. If not specified, encryption will be off.").with_provider_name("CloudWatchEncryptionEnabled").build(),
                    StructField::optional("cloud_watch_log_group_name", AttributeType::string()).with_description("The name of the CloudWatch log group to send logs to. The CloudWatch log group must already be created.").with_provider_name("CloudWatchLogGroupName").build(),
                    StructField::optional("s3_bucket_name", AttributeType::string()).with_description("The name of the S3 bucket to send logs to. The S3 bucket must already be created.").with_provider_name("S3BucketName").build(),
                    StructField::optional("s3_encryption_enabled", AttributeType::bool()).with_description("Determines whether to use encryption on the S3 logs. If not specified, encryption is not used.").with_provider_name("S3EncryptionEnabled").build(),
                    StructField::optional("s3_key_prefix", AttributeType::string()).with_description("An optional folder in the S3 bucket to place logs in.").with_provider_name("S3KeyPrefix").build()])).with_description("The log configuration for the results of the execute command actions. The logs can be sent to CloudWatch Logs or an Amazon S3 bucket. When ``logging=OVERRIDE`` is specified, a ``logConfiguration`` must be provided.").with_provider_name("LogConfiguration").build(),
                    StructField::optional("logging", AttributeType::enum_(crate::schemas::namespace::awscc_identity("Logging", &crate::schemas::namespace::AwsccNamespace::new("ecs.Cluster.ClusterConfiguration.ExecuteCommandConfiguration").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["NONE".to_string(), "DEFAULT".to_string(), "OVERRIDE".to_string()]), vec![("NONE".to_string(), "none".to_string()), ("DEFAULT".to_string(), "default".to_string()), ("OVERRIDE".to_string(), "override".to_string())], None, None)).with_description("The log setting to use for redirecting logs for your execute command results. The following log settings are available. + ``NONE``: The execute command session is not logged. + ``DEFAULT``: The ``awslogs`` configuration in the task definition is used. If no logging parameter is specified, it defaults to this value. If no ``awslogs`` log driver is configured in the task definition, the output won't be logged. + ``OVERRIDE``: Specify the logging details as a part of ``logConfiguration``. If the ``OVERRIDE`` logging option is specified, the ``logConfiguration`` is required.").with_provider_name("Logging").build()])).with_description("The details of the execute command configuration.").with_provider_name("ExecuteCommandConfiguration").build(),
                    StructField::optional("managed_storage_configuration", AttributeType::struct_("ManagedStorageConfiguration".to_string(), vec![StructField::optional("fargate_ephemeral_storage_kms_key_id", crate::schemas::catalog::kms_key_reference()).with_description("Specify the KMSlong key ID for Fargate ephemeral storage. When you specify a ``fargateEphemeralStorageKmsKeyId``, AWS Fargate uses the key to encrypt data at rest in ephemeral storage. For more information about Fargate ephemeral storage encryption, see [Customer managed keys for Fargate ephemeral storage for Amazon ECS](https://docs.aws.amazon.com/AmazonECS/latest/developerguide/fargate-storage-encryption.html) in the *Amazon Elastic Container Service Developer Guide*. The key must be a single Region key.").with_provider_name("FargateEphemeralStorageKmsKeyId").build(),
                    StructField::optional("kms_key_id", crate::schemas::catalog::kms_key_reference()).with_description("Specify a KMSlong key ID to encrypt Amazon ECS managed storage. When you specify a ``kmsKeyId``, Amazon ECS uses the key to encrypt data volumes managed by Amazon ECS that are attached to tasks in the cluster. The following data volumes are managed by Amazon ECS: Amazon EBS. For more information about encryption of Amazon EBS volumes attached to Amazon ECS tasks, see [Encrypt data stored in Amazon EBS volumes for Amazon ECS](https://docs.aws.amazon.com/AmazonECS/latest/developerguide/ebs-kms-encryption.html) in the *Amazon Elastic Container Service Developer Guide*. The key must be a single Region key.").with_provider_name("KmsKeyId").build()])).with_description("The details of the managed storage configuration.").with_provider_name("ManagedStorageConfiguration").build()]) }
    schema = schema.with_def("ClusterConfiguration", build_schema_def_0());
    #[inline(never)]
    fn build_schema_def_1() -> AttributeType { AttributeType::struct_("ExecuteCommandConfiguration".to_string(), vec![StructField::optional("kms_key_id", crate::schemas::catalog::kms_key_reference()).with_description("Specify an KMSlong key ID to encrypt the data between the local client and the container.").with_provider_name("KmsKeyId").build(),
                    StructField::optional("log_configuration", AttributeType::struct_("ExecuteCommandLogConfiguration".to_string(), vec![StructField::optional("cloud_watch_encryption_enabled", AttributeType::bool()).with_description("Determines whether to use encryption on the CloudWatch logs. If not specified, encryption will be off.").with_provider_name("CloudWatchEncryptionEnabled").build(),
                    StructField::optional("cloud_watch_log_group_name", AttributeType::string()).with_description("The name of the CloudWatch log group to send logs to. The CloudWatch log group must already be created.").with_provider_name("CloudWatchLogGroupName").build(),
                    StructField::optional("s3_bucket_name", AttributeType::string()).with_description("The name of the S3 bucket to send logs to. The S3 bucket must already be created.").with_provider_name("S3BucketName").build(),
                    StructField::optional("s3_encryption_enabled", AttributeType::bool()).with_description("Determines whether to use encryption on the S3 logs. If not specified, encryption is not used.").with_provider_name("S3EncryptionEnabled").build(),
                    StructField::optional("s3_key_prefix", AttributeType::string()).with_description("An optional folder in the S3 bucket to place logs in.").with_provider_name("S3KeyPrefix").build()])).with_description("The log configuration for the results of the execute command actions. The logs can be sent to CloudWatch Logs or an Amazon S3 bucket. When ``logging=OVERRIDE`` is specified, a ``logConfiguration`` must be provided.").with_provider_name("LogConfiguration").build(),
                    StructField::optional("logging", AttributeType::enum_(crate::schemas::namespace::awscc_identity("Logging", &crate::schemas::namespace::AwsccNamespace::new("ecs.Cluster.ClusterConfiguration.ExecuteCommandConfiguration").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["NONE".to_string(), "DEFAULT".to_string(), "OVERRIDE".to_string()]), vec![("NONE".to_string(), "none".to_string()), ("DEFAULT".to_string(), "default".to_string()), ("OVERRIDE".to_string(), "override".to_string())], None, None)).with_description("The log setting to use for redirecting logs for your execute command results. The following log settings are available. + ``NONE``: The execute command session is not logged. + ``DEFAULT``: The ``awslogs`` configuration in the task definition is used. If no logging parameter is specified, it defaults to this value. If no ``awslogs`` log driver is configured in the task definition, the output won't be logged. + ``OVERRIDE``: Specify the logging details as a part of ``logConfiguration``. If the ``OVERRIDE`` logging option is specified, the ``logConfiguration`` is required.").with_provider_name("Logging").build()]) }
    schema = schema.with_def("ExecuteCommandConfiguration", build_schema_def_1());
    #[inline(never)]
    fn build_schema_def_2() -> AttributeType { AttributeType::struct_("ExecuteCommandLogConfiguration".to_string(), vec![StructField::optional("cloud_watch_encryption_enabled", AttributeType::bool()).with_description("Determines whether to use encryption on the CloudWatch logs. If not specified, encryption will be off.").with_provider_name("CloudWatchEncryptionEnabled").build(),
                    StructField::optional("cloud_watch_log_group_name", AttributeType::string()).with_description("The name of the CloudWatch log group to send logs to. The CloudWatch log group must already be created.").with_provider_name("CloudWatchLogGroupName").build(),
                    StructField::optional("s3_bucket_name", AttributeType::string()).with_description("The name of the S3 bucket to send logs to. The S3 bucket must already be created.").with_provider_name("S3BucketName").build(),
                    StructField::optional("s3_encryption_enabled", AttributeType::bool()).with_description("Determines whether to use encryption on the S3 logs. If not specified, encryption is not used.").with_provider_name("S3EncryptionEnabled").build(),
                    StructField::optional("s3_key_prefix", AttributeType::string()).with_description("An optional folder in the S3 bucket to place logs in.").with_provider_name("S3KeyPrefix").build()]) }
    schema = schema.with_def("ExecuteCommandLogConfiguration", build_schema_def_2());
    #[inline(never)]
    fn build_schema_def_3() -> AttributeType { AttributeType::struct_("ManagedStorageConfiguration".to_string(), vec![StructField::optional("fargate_ephemeral_storage_kms_key_id", crate::schemas::catalog::kms_key_reference()).with_description("Specify the KMSlong key ID for Fargate ephemeral storage. When you specify a ``fargateEphemeralStorageKmsKeyId``, AWS Fargate uses the key to encrypt data at rest in ephemeral storage. For more information about Fargate ephemeral storage encryption, see [Customer managed keys for Fargate ephemeral storage for Amazon ECS](https://docs.aws.amazon.com/AmazonECS/latest/developerguide/fargate-storage-encryption.html) in the *Amazon Elastic Container Service Developer Guide*. The key must be a single Region key.").with_provider_name("FargateEphemeralStorageKmsKeyId").build(),
                    StructField::optional("kms_key_id", crate::schemas::catalog::kms_key_reference()).with_description("Specify a KMSlong key ID to encrypt Amazon ECS managed storage. When you specify a ``kmsKeyId``, Amazon ECS uses the key to encrypt data volumes managed by Amazon ECS that are attached to tasks in the cluster. The following data volumes are managed by Amazon ECS: Amazon EBS. For more information about encryption of Amazon EBS volumes attached to Amazon ECS tasks, see [Encrypt data stored in Amazon EBS volumes for Amazon ECS](https://docs.aws.amazon.com/AmazonECS/latest/developerguide/ebs-kms-encryption.html) in the *Amazon Elastic Container Service Developer Guide*. The key must be a single Region key.").with_provider_name("KmsKeyId").build()]) }
    schema = schema.with_def("ManagedStorageConfiguration", build_schema_def_3());
    #[inline(never)]
    fn build_schema_def_4() -> AttributeType { AttributeType::struct_("ServiceConnectDefaults".to_string(), vec![StructField::optional("namespace", AttributeType::string()).with_description("The namespace name or full Amazon Resource Name (ARN) of the CMAPlong namespace that's used when you create a service and don't specify a Service Connect configuration. The namespace name can include up to 1024 characters. The name is case-sensitive. The name can't include greater than (>), less than (<), double quotation marks (\"), or slash (/). If you enter an existing namespace name or ARN, then that namespace will be used. Any namespace type is supported. The namespace must be in this account and this AWS Region. If you enter a new name, a CMAPlong namespace will be created. Amazon ECS creates a CMAP namespace with the \"API calls\" method of instance discovery only. This instance discovery method is the \"HTTP\" namespace type in the CLIlong. Other types of instance discovery aren't used by Service Connect. If you update the cluster with an empty string ``\"\"`` for the namespace name, the cluster configuration for Service Connect is removed. Note that the namespace will remain in CMAP and must be deleted separately. For more information about CMAPlong, see [Working with Services](https://docs.aws.amazon.com/cloud-map/latest/dg/working-with-services.html) in the *Developer Guide*.").with_provider_name("Namespace").build()]) }
    schema = schema.with_def("ServiceConnectDefaults", build_schema_def_4());
    AwsccSchemaConfig {
        aws_type_name: "AWS::ECS::Cluster",
        resource_type_name: "ecs.Cluster",
        primary_identifier: &[crate::schemas::config::PrimaryIdentifierAttribute { provider_name: "ClusterName", dsl_name: "cluster_name", origin: crate::schemas::config::IdentifierOrigin::CallerDetermined }],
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
        "ecs.Cluster",
        &[
            ("name", VALID_CLUSTER_SETTINGS_NAME),
            ("value", VALID_CLUSTER_SETTINGS_VALUE),
            ("logging", VALID_EXECUTE_COMMAND_CONFIGURATION_LOGGING),
        ],
    )
}

/// Returns the IAM permissions declared by the CloudFormation handler for this operation.
pub fn required_permissions(op: carina_core::effect::PlanOp) -> &'static [&'static str] {
    match op {
        carina_core::effect::PlanOp::Create => &[
            "ecs:CreateCluster",
            "ecs:DescribeClusters",
            "iam:CreateServiceLinkedRole",
            "ecs:TagResource",
            "kms:DescribeKey",
        ],
        carina_core::effect::PlanOp::Read => &["ecs:DescribeClusters", "kms:DescribeKey"],
        carina_core::effect::PlanOp::Update => &[
            "ecs:PutAccountSettingDefault",
            "ecs:DescribeClusters",
            "ecs:TagResource",
            "ecs:UntagResource",
            "ecs:PutAccountSetting",
            "ecs:ListTagsForResource",
            "ecs:UpdateCluster",
            "ecs:UpdateClusterSettings",
            "ecs:PutClusterCapacityProviders",
            "kms:DescribeKey",
        ],
        carina_core::effect::PlanOp::Delete => &[
            "ecs:DeleteCluster",
            "ecs:DescribeClusters",
            "kms:DescribeKey",
        ],
    }
}
