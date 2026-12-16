use carina_core::provider::ProviderFactory;
use carina_core::schema::RawShape;
use carina_core::schema::StringIdentityParts;
use serde_json::json;

use crate::provider::conversion::{aws_value_to_dsl_with_defs, dsl_value_to_aws_with_defs};
use crate::test_support::{
    enum_identifier, field, string, try_validate_fixtures, validate_fixtures,
};

#[test]
fn issue_639_subnet_az_accepts_identifier_and_string_spellings() {
    let schema = super::generated::ec2::subnet::ec2_subnet_config().schema;
    let az = field(&schema, "availability_zone");
    for value in [
        enum_identifier("awscc.AvailabilityZone.ZoneName.ap_northeast_1a"),
        string("ap-northeast-1a"),
    ] {
        az.validate(&value).unwrap();
    }
    for value in [
        enum_identifier("aws.AvailabilityZone.ZoneName.ap_northeast_1a"),
        enum_identifier("awscc.AvailabilityZone.ZoneName.invalid"),
        string("invalid"),
    ] {
        assert!(az.validate(&value).is_err(), "{value:?}");
    }
    validate_fixtures(&[(
        "az_spellings.crn",
        include_str!("../../../acceptance-tests/ec2_subnet/az_spellings.crn"),
    )]);
}

#[test]
fn issue_639_subscription_region_accepts_identifier_and_string_spellings() {
    let schema = super::generated::sns::subscription::sns_subscription_config().schema;
    let region = field(&schema, "region");
    for value in [
        enum_identifier("awscc.Region.ap_northeast_1"),
        string("ap-northeast-1"),
    ] {
        region.validate(&value).unwrap();
    }
    for value in [
        enum_identifier("aws.Region.ap_northeast_1"),
        enum_identifier("awscc.Region.invalid"),
        string("invalid"),
    ] {
        assert!(region.validate(&value).is_err(), "{value:?}");
    }
    for spelling in ["awscc.Region.ap_northeast_1", "'ap-northeast-1'"] {
        let source = format!(
            r#"
provider awscc {{ region = awscc.Region.ap_northeast_1 }}
awscc.sns.Subscription {{
  protocol = https
  endpoint = 'https://example.com/events'
  topic_arn = 'arn:aws:sns:ap-northeast-1:123456789012:events'
  region = {spelling}
}}
"#
        );
        validate_fixtures(&[("region_spellings.crn", &source)]);
    }
}

#[test]
fn issue_639_open_enum_spellings_canonicalize_to_the_same_stored_value() {
    use carina_core::resource::{ConcreteValue, Resource, Value};
    use carina_core::value::canonicalize_resources_with_schemas;

    let registry = super::schema_registry();
    for (resource_type, path, identifier, wire) in [
        (
            "ec2.Subnet",
            "availability_zone",
            "awscc.AvailabilityZone.ZoneName.ap_northeast_1a",
            "ap-northeast-1a",
        ),
        (
            "sns.Subscription",
            "region",
            "awscc.Region.ap_northeast_1",
            "ap-northeast-1",
        ),
    ] {
        let schema = &super::generated::get_config_by_type(resource_type)
            .unwrap()
            .schema;
        let attr = field(schema, path);
        // State read-back and desired inputs use the host's schema-driven
        // canonicalization paths before the differ compares their values.
        let stored = attr
            .canonicalize_state(string(wire))
            .into_present()
            .unwrap();
        assert!(matches!(
            &stored,
            Value::Concrete(ConcreteValue::CanonicalEnum(value)) if value.api_value() == wire
        ));
        for spelling in [enum_identifier(identifier), string(wire)] {
            let mut desired = vec![
                Resource::pending_with_provider("awscc", resource_type, None)
                    .with_attribute(path, spelling),
            ];
            canonicalize_resources_with_schemas(&mut desired, &registry).unwrap();
            carina_core::assert_differ_eq!(
                desired[0].attributes.get(path).unwrap().to_snapshot(),
                stored.to_snapshot(),
                "{resource_type}.{path}: switching spelling must preserve state"
            );
            assert_eq!(
                dsl_value_to_aws_with_defs(
                    &crate::test_support::diagnostics(),
                    desired[0].attributes.get(path).unwrap(),
                    attr.as_type(),
                    resource_type,
                    path,
                    schema.as_schema().defs(),
                ),
                Some(json!(wire))
            );
        }
    }
}

#[test]
fn issue_639_typed_module_argument_declarations_accept_enum_identifiers() {
    use carina_core::parser::{IdentifiedCustomTypeDeclaration, ProviderContext};
    use carina_core::provider::{
        ProviderValidationInputs, provider_custom_types_from_factories,
        validate_custom_type_with_factory,
    };
    use carina_core::resource::Value;
    use carina_core::resource::knowledge::KnowledgeContext;
    use std::sync::Arc;

    // This is the host catalog used to resolve `arguments { x: awscc.Region }`:
    // factory schemas/config -> FactoryCustomTypeResolver -> annotation declarations.
    let factories: Arc<Vec<Box<dyn ProviderFactory>>> =
        Arc::new(vec![Box::new(crate::AwsccProviderFactory)]);
    let context = ProviderContext {
        custom_types: provider_custom_types_from_factories(factories),
        ..ProviderContext::new(carina_core::EnvironmentSnapshot::empty())
    };
    for (name, identifier, wire) in [
        (
            "awscc.AvailabilityZone.ZoneName",
            "awscc.AvailabilityZone.ZoneName.ap_northeast_1a",
            "ap-northeast-1a",
        ),
        (
            "awscc.Region",
            "awscc.Region.ap_northeast_1",
            "ap-northeast-1",
        ),
    ] {
        let owned = context
            .known_custom_types()
            .iter()
            .find(|owned| owned.identity().to_string() == name)
            .unwrap();
        context
            .custom_type_resolver()
            .annotation_declaration(owned)
            .unwrap();
        let declarations = context
            .custom_type_resolver()
            .annotation_declarations(owned)
            .unwrap();
        assert!(!declarations["awscc"].is_empty());
        for declaration in &declarations["awscc"] {
            assert!(
                matches!(declaration.raw_shape(), RawShape::Enum { values: None, .. }),
                "{name} must have one declaration kind throughout the provider: {declaration:?}"
            );
            let declaration = IdentifiedCustomTypeDeclaration::new(declaration).unwrap();
            let validate = |value: &Value| {
                let known = value
                    .knowledge(&KnowledgeContext::validation())
                    .unwrap()
                    .into_classification()
                    .into_known()
                    .unwrap();
                validate_custom_type_with_factory(
                    &crate::AwsccProviderFactory,
                    declaration,
                    &known,
                    &ProviderValidationInputs::for_schema("awscc"),
                )
            };
            validate(&enum_identifier(identifier)).unwrap();
            validate(&string(wire)).unwrap();
            assert!(validate(&string("invalid")).is_err());
            assert!(validate(&enum_identifier(&identifier.replacen("awscc.", "aws.", 1))).is_err());
        }
    }
}

// In the order published by both sources:
// https://docs.aws.amazon.com/Route53/latest/APIReference/API_VPC.html
// https://docs.aws.amazon.com/AWSCloudFormation/latest/TemplateReference/aws-properties-route53-hostedzone-vpc.html
const VPC_REGIONS: &str = "us-east-1 | us-east-2 | us-west-1 | us-west-2 | eu-west-1 | eu-west-2 | eu-west-3 | eu-central-1 | eu-central-2 | ap-east-1 | me-south-1 | us-gov-west-1 | us-gov-east-1 | us-iso-east-1 | us-iso-west-1 | us-isob-east-1 | me-central-1 | ap-southeast-1 | ap-southeast-2 | ap-southeast-3 | ap-south-1 | ap-south-2 | ap-northeast-1 | ap-northeast-2 | ap-northeast-3 | eu-north-1 | sa-east-1 | ca-central-1 | cn-north-1 | cn-northwest-1 | af-south-1 | eu-south-1 | eu-south-2 | ap-southeast-4 | il-central-1 | ca-west-1 | ap-southeast-5 | mx-central-1 | us-isof-south-1 | us-isof-east-1 | ap-southeast-7 | ap-east-2 | eu-isoe-west-1 | ap-southeast-6 | us-isob-west-1";

fn hosted_zone_source(region: &str) -> String {
    format!(
        r#"
provider awscc {{ region = awscc.Region.ap_northeast_1 }}
awscc.route53.HostedZone {{
  name = 'example.com.'
  vp_c {{
    vpc_id = 'vpc-12345678'
    vpc_region = {region}
  }}
}}
"#
    )
}

#[test]
fn vpc_region_has_exact_documented_enum_and_round_trips_all_45_values() {
    let schema = super::generated::route53::hosted_zone::route53_hosted_zone_config().schema;
    let region = field(&schema, "vp_cs.vpc_region");
    let (identity, values, _, _, spellings) = region.as_type().enum_parts().unwrap();
    assert_eq!(identity.to_string(), "awscc.route53.HostedZone.VPCRegion");
    let expected = VPC_REGIONS.split(" | ").collect::<Vec<_>>();
    assert_eq!(expected.len(), 45);
    assert_eq!(
        values
            .unwrap()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(
        super::generated::get_enum_valid_values("route53.HostedZone", "vpc_region").unwrap(),
        expected
    );
    for wire in expected {
        let dsl = wire.replace('-', "_");
        assert_eq!(spellings.dsl_for(wire), dsl);
        assert_eq!(spellings.api_for(&dsl), wire);
        region.validate(&enum_identifier(&dsl)).unwrap();
        let read = aws_value_to_dsl_with_defs(
            &crate::test_support::diagnostics(),
            "vpc_region",
            &json!(wire),
            region.as_type(),
            "route53.HostedZone",
            schema.as_schema().defs(),
        )
        .unwrap();
        let canonical = region.canonicalize_state(read).into_present().unwrap();
        assert_eq!(
            dsl_value_to_aws_with_defs(
                &crate::test_support::diagnostics(),
                &canonical,
                region.as_type(),
                "route53.HostedZone",
                "vpc_region",
                schema.as_schema().defs(),
            ),
            Some(json!(wire))
        );
    }
    assert!(
        region
            .validate(&enum_identifier("us_not_a_region_1"))
            .is_err()
    );
}

#[test]
fn vpc_region_accepts_iso_and_commercial_regions_in_dsl() {
    for region in [
        "us_isob_east_1",
        "awscc.route53.HostedZone.VPCRegion.us_isob_east_1",
        "ap_northeast_1",
        "VPCRegion.ap_northeast_1",
        "awscc.route53.HostedZone.VPCRegion.ap_northeast_1",
    ] {
        validate_fixtures(&[("vpc_region.crn", &hosted_zone_source(region))]);
    }
    assert!(
        try_validate_fixtures(&[(
            "invalid_vpc_region.crn",
            &hosted_zone_source("us_not_a_region_1"),
        )])
        .is_err()
    );
}

#[test]
fn vpc_region_closed_enum_reports_the_previous_shared_types_dsl_migration() {
    // Before #588, the open aws.Region accepted bare ap_northeast_1,
    // Region.ap_northeast_1, aws.Region.ap_northeast_1, and quoted API strings.
    // A normal field-owned closed enum preserves the bare spelling, but uses
    // VPCRegion qualifiers and requires enum identifiers instead of strings.
    // awscc.Region.ap_northeast_1 was already rejected for this resource field.
    for region in [
        "Region.ap_northeast_1",
        "aws.Region.ap_northeast_1",
        "awscc.Region.ap_northeast_1",
        "'ap-northeast-1'",
        "\"ap-northeast-1\"",
    ] {
        let error = try_validate_fixtures(&[("region_spellings.crn", &hosted_zone_source(region))])
            .expect_err("old qualifiers and quoted API strings require migration");
        assert!(error.contains("vpc_region"), "{region}: {error}");
    }
}

#[test]
fn other_region_fields_and_provider_configuration_keep_the_awscc_region_domain() {
    for (resource_type, path) in [
        ("ec2.Ipam", "operating_regions.region_name"),
        ("ec2.IpamPool", "source_resource.resource_region"),
        ("ec2.VpcEndpoint", "service_region"),
        ("ec2.VpcPeeringConnection", "peer_region"),
        ("ec2.VpcPeeringConnection", "assume_role_region"),
        ("sns.Subscription", "region"),
        (
            "cloudfront.Distribution",
            "distribution_config.origins.origin_shield.origin_shield_region",
        ),
    ] {
        let schema = &super::generated::get_config_by_type(resource_type)
            .unwrap()
            .schema;
        let region = field(schema, path);
        assert!(
            matches!(region.as_type().raw_shape(), RawShape::Enum { identity, values: None, .. } if identity.to_string() == "awscc.Region")
        );
        region.validate(&string("ap-northeast-1")).unwrap();
        region
            .validate(&enum_identifier("awscc.Region.ap_northeast_1"))
            .unwrap();
        assert!(
            region.validate(&string("us-isob-east-1")).is_err(),
            "{path}"
        );
    }
    let config = crate::AwsccProviderFactory
        .schema_witness()
        .config()
        .clone();
    let region = config.rootless_type("region").unwrap();
    assert_eq!(
        config
            .parts()
            .get("region")
            .unwrap()
            .enum_parts()
            .unwrap()
            .0
            .to_string(),
        "awscc.Region"
    );
    region.validate(&enum_identifier("ap_northeast_1")).unwrap();
    assert!(region.validate(&enum_identifier("us_isob_east_1")).is_err());
}

#[test]
fn ipam_pool_locale_is_plain_string_accepting_regions_and_local_zone_border_groups() {
    let schema = super::generated::ec2::ipam_pool::ec2_ipam_pool_config().schema;
    let locale = field(&schema, "locale");
    assert!(matches!(
        locale.as_type().raw_shape(),
        RawShape::String {
            identity_layer: StringIdentityParts {
                identity: None,
                pattern: None,
                length: None,
                validate: None,
                to_dsl: None
            },
            ..
        }
    ));
    for value in ["us-west-2-lax-1", "ap-northeast-1"] {
        locale.validate(&string(value)).unwrap();
        let source = format!(
            r#"
provider awscc {{ region = awscc.Region.ap_northeast_1 }}
awscc.ec2.IpamPool {{
  address_family = ipv4
  ipam_scope_id = 'ipam-scope-12345678'
  locale = '{value}'
}}
"#
        );
        validate_fixtures(&[("ipam_locale.crn", &source)]);
    }
}
