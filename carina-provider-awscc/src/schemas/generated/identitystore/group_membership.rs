//! group_membership schema definition for AWS Cloud Control
//!
//! Auto-generated from CloudFormation schema: AWS::IdentityStore::GroupMembership
//!
//! DO NOT EDIT MANUALLY - regenerate with carina-codegen

use crate::schemas::config::AwsccSchemaConfig;
use carina_core::schema::{AttributeSchema, AttributeType, ResourceSchema, StructField};

/// Returns the schema config for identitystore_group_membership (AWS::IdentityStore::GroupMembership)
#[rustfmt::skip]
pub fn identitystore_group_membership_config() -> AwsccSchemaConfig {
    let mut schema = ResourceSchema::new("identitystore.GroupMembership")
        .with_description("Resource Type Definition for AWS:IdentityStore::GroupMembership");
    #[inline(never)]
    fn build_group_id_attribute() -> AttributeSchema {
        AttributeSchema::required("group_id", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::SsoPrincipalId.identity_layer(), carina_core::schema::StringMemberConstraints::new(Some(carina_core::schema::PatternSpec::new("^([0-9a-f]{10}-|)[A-Fa-f0-9]{8}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{12}$", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(47))))))
                .create_only()
                .with_description("The unique identifier for a group in the identity store.")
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
    #[inline(never)]
    fn build_member_id_attribute() -> AttributeSchema {
        AttributeSchema::required("member_id", AttributeType::struct_("MemberId".to_string(), vec![StructField::required("user_id", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^([0-9a-f]{10}-|)[A-Fa-f0-9]{8}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{12}$", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(47))), None)).with_description("The identifier for a user in the identity store.").with_provider_name("UserId").build()]))
                .create_only()
                .with_description("An object containing the identifier of a group member.")
                .with_provider_name("MemberId")
            .build()
    }
    schema = schema.attribute(build_member_id_attribute());
    #[inline(never)]
    fn build_membership_id_attribute() -> AttributeSchema {
        AttributeSchema::provider_populated("membership_id", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^([0-9a-f]{10}-|)[A-Fa-f0-9]{8}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{12}$", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(47))), None))
                .with_description("The identifier for a GroupMembership in the identity store. (read-only)")
                .with_provider_name("MembershipId")
            .build()
    }
    schema = schema.attribute(build_membership_id_attribute());
    schema = schema
        .with_coexisting_replacement();
    #[inline(never)]
    fn build_schema_def_0() -> AttributeType { AttributeType::struct_("MemberId".to_string(), vec![StructField::required("user_id", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^([0-9a-f]{10}-|)[A-Fa-f0-9]{8}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{12}$", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(47))), None)).with_description("The identifier for a user in the identity store.").with_provider_name("UserId").build()]) }
    schema = schema.with_def("MemberId", build_schema_def_0());
    AwsccSchemaConfig {
        aws_type_name: "AWS::IdentityStore::GroupMembership",
        resource_type_name: "identitystore.GroupMembership",
        primary_identifier: &[crate::schemas::config::PrimaryIdentifierAttribute { provider_name: "MembershipId", dsl_name: "membership_id", origin: crate::schemas::config::IdentifierOrigin::CallerDetermined }, crate::schemas::config::PrimaryIdentifierAttribute { provider_name: "IdentityStoreId", dsl_name: "identity_store_id", origin: crate::schemas::config::IdentifierOrigin::CallerDetermined }],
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
    ("identitystore.GroupMembership", &[])
}

/// Returns the IAM permissions declared by the CloudFormation handler for this operation.
pub fn required_permissions(op: carina_core::effect::PlanOp) -> &'static [&'static str] {
    match op {
        carina_core::effect::PlanOp::Create => &[
            "identitystore:CreateGroupMembership",
            "identitystore:DescribeGroupMembership",
        ],
        carina_core::effect::PlanOp::Read => &["identitystore:DescribeGroupMembership"],
        carina_core::effect::PlanOp::Update => &[],
        carina_core::effect::PlanOp::Delete => &[
            "identitystore:DeleteGroupMembership",
            "identitystore:DescribeGroupMembership",
        ],
    }
}
