//! group schema definition for AWS Cloud Control
//!
//! Auto-generated from CloudFormation schema: AWS::IdentityStore::Group
//!
//! DO NOT EDIT MANUALLY - regenerate with carina-codegen

use crate::schemas::config::AwsccSchemaConfig;
use carina_core::schema::{AttributeSchema, AttributeType, ResourceSchema};

/// Returns the schema config for identitystore_group (AWS::IdentityStore::Group)
#[rustfmt::skip]
pub fn identitystore_group_config() -> AwsccSchemaConfig {
    let mut schema = ResourceSchema::new("identitystore.Group")
        .with_description("Resource Type definition for AWS::IdentityStore::Group");
    #[inline(never)]
    fn build_description_attribute() -> AttributeSchema {
        AttributeSchema::optional("description", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[\\p{L}\\p{M}\\p{S}\\p{N}\\p{P}\\t\\n\\r  \u{3000}]+$", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(1024))), None))
                .with_description("A string containing the description of the group.")
                .with_provider_name("Description")
            .build()
    }
    schema = schema.attribute(build_description_attribute());
    #[inline(never)]
    fn build_display_name_attribute() -> AttributeSchema {
        AttributeSchema::required("display_name", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::IdentitystoreGroupDisplayName.identity_layer(), carina_core::schema::StringMemberConstraints::new(Some(carina_core::schema::PatternSpec::new("^[\\p{L}\\p{M}\\p{S}\\p{N}\\p{P}\\t\\n\\r  ]+$", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(1024))))))
                .with_description("A string containing the name of the group. This value is commonly displayed when the group is referenced.")
                .with_provider_name("DisplayName")
            .build()
    }
    schema = schema.attribute(build_display_name_attribute());
    #[inline(never)]
    fn build_group_id_attribute() -> AttributeSchema {
        AttributeSchema::provider_populated("group_id", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::SsoPrincipalId.identity_layer(), carina_core::schema::StringMemberConstraints::new(Some(carina_core::schema::PatternSpec::new("^([0-9a-f]{10}-|)[A-Fa-f0-9]{8}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{12}$", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(47))))))
                .with_description("The unique identifier for a group in the identity store. (read-only)")
                .with_provider_name("GroupId")
            .build()
    }
    schema = schema.attribute(build_group_id_attribute());
    #[inline(never)]
    fn build_identity_store_id_attribute() -> AttributeSchema {
        AttributeSchema::required("identity_store_id", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::IdentitystoreStoreId.identity_layer(), carina_core::schema::StringMemberConstraints::new(Some(carina_core::schema::PatternSpec::new("^d-[0-9a-f]{10}$|^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(36))))))
                .create_only()
                .with_description("The globally unique identifier for the identity store.")
                .with_provider_name("IdentityStoreId")
            .build()
    }
    schema = schema.attribute(build_identity_store_id_attribute());
    schema = schema
        .with_unique_name_attribute("display_name");
    AwsccSchemaConfig {
        aws_type_name: "AWS::IdentityStore::Group",
        resource_type_name: "identitystore.Group",
        primary_identifier: &[crate::schemas::config::PrimaryIdentifierAttribute { provider_name: "GroupId", dsl_name: "group_id", origin: crate::schemas::config::IdentifierOrigin::CallerDetermined }, crate::schemas::config::PrimaryIdentifierAttribute { provider_name: "IdentityStoreId", dsl_name: "identity_store_id", origin: crate::schemas::config::IdentifierOrigin::CallerDetermined }],
        exclusive_groups: &[],
        tags: None,
        await_on_read_back: vec![],
        schema: schema.validate().expect("generated schema must pass admission"),
    }
}

/// Returns the resource type name and all enum valid values for this module
pub fn enum_valid_values() -> (
    &'static str,
    &'static [(&'static str, &'static [&'static str])],
) {
    ("identitystore.Group", &[])
}

/// Returns the IAM permissions declared by the CloudFormation handler for this operation.
pub fn required_permissions(op: carina_core::effect::PlanOp) -> &'static [&'static str] {
    match op {
        carina_core::effect::PlanOp::Create => {
            &["identitystore:CreateGroup", "identitystore:DescribeGroup"]
        }
        carina_core::effect::PlanOp::Read => &["identitystore:DescribeGroup"],
        carina_core::effect::PlanOp::Update => {
            &["identitystore:DescribeGroup", "identitystore:UpdateGroup"]
        }
        carina_core::effect::PlanOp::Delete => {
            &["identitystore:DescribeGroup", "identitystore:DeleteGroup"]
        }
    }
}
