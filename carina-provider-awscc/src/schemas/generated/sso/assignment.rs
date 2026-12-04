//! assignment schema definition for AWS Cloud Control
//!
//! Auto-generated from CloudFormation schema: AWS::SSO::Assignment
//!
//! DO NOT EDIT MANUALLY - regenerate with carina-codegen

use crate::schemas::config::AwsccSchemaConfig;
use carina_core::schema::{AttributeSchema, AttributeType, ResourceSchema};

const VALID_PRINCIPAL_TYPE: &[&str] = &["USER", "GROUP"];

const VALID_TARGET_TYPE: &[&str] = &["AWS_ACCOUNT"];

/// Returns the schema config for sso_assignment (AWS::SSO::Assignment)
#[rustfmt::skip]
pub fn sso_assignment_config() -> AwsccSchemaConfig {
    let mut schema = ResourceSchema::new("sso.Assignment")
        .with_description("Resource Type definition for SSO assignmet");
    #[inline(never)]
    fn build_instance_arn_attribute() -> AttributeSchema {
        AttributeSchema::required("instance_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::SsoInstanceArn.identity_layer(), carina_core::schema::StringMemberConstraints::new(Some(carina_core::schema::PatternSpec::new("^arn:aws(-[a-z]{1,5}){0,3}:sso:::instance/(sso)?ins-[a-zA-Z0-9-.]{16}\\z", carina_core::schema::PatternMatch::Full)), Some((Some(10), Some(1224))))))
                .create_only()
                .with_description("The sso instance that the permission set is owned.")
                .with_provider_name("InstanceArn")
            .build()
    }
    schema = schema.attribute(build_instance_arn_attribute());
    #[inline(never)]
    fn build_permission_set_arn_attribute() -> AttributeSchema {
        AttributeSchema::required("permission_set_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::SsoPermissionSetArn.identity_layer(), carina_core::schema::StringMemberConstraints::new(Some(carina_core::schema::PatternSpec::new("^arn:aws(-[a-z]{1,5}){0,3}:sso:::permissionSet/(sso)?ins-[a-zA-Z0-9-.]{16}/ps-[a-zA-Z0-9-./]{16}\\z", carina_core::schema::PatternMatch::Full)), Some((Some(10), Some(1224))))))
                .create_only()
                .with_description("The permission set that the assignment will be assigned")
                .with_provider_name("PermissionSetArn")
            .build()
    }
    schema = schema.attribute(build_permission_set_arn_attribute());
    #[inline(never)]
    fn build_principal_id_attribute() -> AttributeSchema {
        AttributeSchema::required("principal_id", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::SsoPrincipalId.identity_layer(), carina_core::schema::StringMemberConstraints::new(Some(carina_core::schema::PatternSpec::new("^([0-9a-f]{10}-|)[A-Fa-f0-9]{8}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{4}-[A-Fa-f0-9]{12}$", carina_core::schema::PatternMatch::Full)), Some((Some(1), Some(47))))))
                .create_only()
                .with_description("The assignee's identifier, user id/group id")
                .with_provider_name("PrincipalId")
            .build()
    }
    schema = schema.attribute(build_principal_id_attribute());
    #[inline(never)]
    fn build_principal_type_attribute() -> AttributeSchema {
        AttributeSchema::required("principal_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("PrincipalType", &crate::schemas::namespace::AwsccNamespace::new("sso.Assignment").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["USER".to_string(), "GROUP".to_string()]), vec![("USER".to_string(), "user".to_string()), ("GROUP".to_string(), "group".to_string())], None, None))
                .create_only()
                .with_description("The assignee's type, user/group")
                .with_provider_name("PrincipalType")
            .build()
    }
    schema = schema.attribute(build_principal_type_attribute());
    #[inline(never)]
    fn build_target_id_attribute() -> AttributeSchema {
        AttributeSchema::required("target_id", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::AccountId.identity_layer(), carina_core::schema::StringMemberConstraints::new(Some(carina_core::schema::PatternSpec::new("\\d{12}", carina_core::schema::PatternMatch::Full)), None)))
                .create_only()
                .with_description("The account id to be provisioned.")
                .with_provider_name("TargetId")
            .build()
    }
    schema = schema.attribute(build_target_id_attribute());
    #[inline(never)]
    fn build_target_type_attribute() -> AttributeSchema {
        AttributeSchema::required("target_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("TargetType", &crate::schemas::namespace::AwsccNamespace::new("sso.Assignment").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["AWS_ACCOUNT".to_string()]), vec![("AWS_ACCOUNT".to_string(), "aws_account".to_string())], None, None))
                .create_only()
                .with_description("The type of resource to be provisioned to, only aws account now")
                .with_provider_name("TargetType")
            .build()
    }
    schema = schema.attribute(build_target_type_attribute());
    schema = schema
        .with_coexisting_replacement();
    AwsccSchemaConfig {
        aws_type_name: "AWS::SSO::Assignment",
        resource_type_name: "sso.Assignment",
        primary_identifier: &[crate::schemas::config::PrimaryIdentifierAttribute { provider_name: "InstanceArn", dsl_name: "instance_arn", origin: crate::schemas::config::IdentifierOrigin::CallerDetermined }, crate::schemas::config::PrimaryIdentifierAttribute { provider_name: "TargetId", dsl_name: "target_id", origin: crate::schemas::config::IdentifierOrigin::CallerDetermined }, crate::schemas::config::PrimaryIdentifierAttribute { provider_name: "TargetType", dsl_name: "target_type", origin: crate::schemas::config::IdentifierOrigin::CallerDetermined }, crate::schemas::config::PrimaryIdentifierAttribute { provider_name: "PermissionSetArn", dsl_name: "permission_set_arn", origin: crate::schemas::config::IdentifierOrigin::CallerDetermined }, crate::schemas::config::PrimaryIdentifierAttribute { provider_name: "PrincipalType", dsl_name: "principal_type", origin: crate::schemas::config::IdentifierOrigin::CallerDetermined }, crate::schemas::config::PrimaryIdentifierAttribute { provider_name: "PrincipalId", dsl_name: "principal_id", origin: crate::schemas::config::IdentifierOrigin::CallerDetermined }],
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
    (
        "sso.Assignment",
        &[
            ("principal_type", VALID_PRINCIPAL_TYPE),
            ("target_type", VALID_TARGET_TYPE),
        ],
    )
}

/// Returns the IAM permissions declared by the CloudFormation handler for this operation.
pub fn required_permissions(op: carina_core::effect::PlanOp) -> &'static [&'static str] {
    match op {
        carina_core::effect::PlanOp::Create => &[
            "sso:CreateAccountAssignment",
            "sso:DescribeAccountAssignmentCreationStatus",
            "sso:ListAccountAssignments",
            "iam:GetSAMLProvider",
            "iam:CreateSAMLProvider",
            "iam:AttachRolePolicy",
            "iam:PutRolePolicy",
            "iam:CreateRole",
            "iam:ListRolePolicies",
        ],
        carina_core::effect::PlanOp::Read => &[
            "sso:ListAccountAssignments",
            "iam:GetSAMLProvider",
            "iam:ListRolePolicies",
        ],
        carina_core::effect::PlanOp::Update => &[],
        carina_core::effect::PlanOp::Delete => &[
            "sso:ListAccountAssignments",
            "sso:DeleteAccountAssignment",
            "sso:DescribeAccountAssignmentDeletionStatus",
            "iam:GetSAMLProvider",
            "iam:ListRolePolicies",
        ],
    }
}
