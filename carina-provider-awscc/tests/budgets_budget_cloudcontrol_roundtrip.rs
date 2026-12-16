//! Integration coverage for Budgets Budget through the provider's real
//! Provider-trait apply path against an in-process winterbaume CloudControl
//! mock.
//!
//! winterbaume-cloudcontrol 1.0.1 does not register a shaper for
//! `AWS::Budgets::Budget`, so the mock returns the create-time DesiredState
//! verbatim. This test therefore asserts structural preservation only. In
//! particular, the recursive `Expression.And` and `Expression.Not` branches,
//! decimal money/notification fields, subscribers, and resource tags must all
//! survive as structured values. Upgrade this to full shaped equality once
//! winterbaume registers this resource type.

mod common;

use std::sync::Arc;

use carina_core::differ::{Diff, diff};
use carina_core::parser::{ConfigurationAttributes, ProviderConfig};
use carina_core::provider::{
    CreateOutcomeKind, Provider, RawSavedAttrs, ReadRequest, merge_default_tags,
};
use carina_core::resource::{ConcreteValue, Resource, Value};
use carina_core::schema::RawShape;
use carina_provider_awscc::AwsccProvider;
use carina_provider_awscc::provider::AwsccProviderConfig;
use carina_provider_awscc::schemas::generated::budgets::budget::budgets_budget_config;
use indexmap::IndexMap;
use winterbaume_cloudcontrol::CloudControlService;
use winterbaume_core::{MockAws, StatefulService};

const TYPE_NAME: &str = "AWS::Budgets::Budget";
const ACCOUNT_ID: &str = "123456789012";
const REGION: &str = "us-east-1";
const BUDGET_NAME: &str = "carina-registry-monthly-cost";

fn string(value: &str) -> Value {
    Value::Concrete(ConcreteValue::String(value.to_string().into()))
}

fn enum_value(wire: &str) -> Value {
    Value::Concrete(ConcreteValue::enum_identifier(
        carina_provider_awscc::schemas::type_helpers::dsl_enum_value(wire),
    ))
}

fn float(value: f64) -> Value {
    Value::Concrete(ConcreteValue::Float(
        carina_core::FiniteF64::new(value).expect("finite test value"),
    ))
}

fn map(entries: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::Concrete(ConcreteValue::Map(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect::<IndexMap<_, _>>(),
    ))
}

fn list(items: impl IntoIterator<Item = Value>) -> Value {
    Value::Concrete(ConcreteValue::List(items.into_iter().collect()))
}

fn filter_expression(enum_value: fn(&str) -> Value) -> Value {
    map([(
        "and",
        list([
            map([(
                "dimensions",
                map([
                    ("key", enum_value("REGION")),
                    ("match_options", list([enum_value("EQUALS")])),
                    ("values", list([string("ap-northeast-1")])),
                ]),
            )]),
            map([(
                "not",
                map([(
                    "tags",
                    map([
                        ("key", string("Environment")),
                        ("match_options", list([enum_value("EQUALS")])),
                        ("values", list([string("production")])),
                    ]),
                )]),
            )]),
        ]),
    )])
}

fn budget_resource() -> Resource {
    Resource::with_provider("awscc", "budgets.Budget", "monthly_cost", None)
        .with_attribute(
            "budget",
            map([
                (
                    "budget_limit",
                    map([("amount", float(5.25)), ("unit", string("USD"))]),
                ),
                ("budget_name", string(BUDGET_NAME)),
                ("budget_type", enum_value("COST")),
                ("filter_expression", filter_expression(enum_value)),
                ("time_unit", enum_value("MONTHLY")),
            ]),
        )
        .with_attribute(
            "notifications_with_subscribers",
            list([map([
                (
                    "notification",
                    map([
                        ("comparison_operator", enum_value("GREATER_THAN")),
                        ("notification_type", enum_value("ACTUAL")),
                        ("threshold", float(80.5)),
                        ("threshold_type", enum_value("PERCENTAGE")),
                    ]),
                ),
                (
                    "subscribers",
                    list([map([
                        ("address", string("budget@example.com")),
                        ("subscription_type", enum_value("EMAIL")),
                    ])]),
                ),
            ])]),
        )
        .with_attribute("tags", map([("Project", string("carina-registry"))]))
}

async fn winterbaume_provider() -> (AwsccProvider, Arc<CloudControlService>) {
    let cloudcontrol = Arc::new(CloudControlService::new());
    let mock = MockAws::builder()
        .with_service(Arc::clone(&cloudcontrol))
        .build();
    let config = mock.sdk_config(REGION).await;

    (
        AwsccProvider::from_sdk_config(
            carina_provider_awscc::BoundedSdkConfig::for_test(config),
            &AwsccProviderConfig::default(),
        )
        .await,
        cloudcontrol,
    )
}

async fn stored_budget(cloudcontrol: &CloudControlService) -> (String, serde_json::Value) {
    let view = cloudcontrol.snapshot(ACCOUNT_ID, REGION).await;
    let resources = view
        .resources
        .values()
        .filter(|resource| resource.type_name == TYPE_NAME)
        .collect::<Vec<_>>();
    assert_eq!(resources.len(), 1, "expected exactly one stored budget");
    let resource = resources[0];
    (
        resource.identifier.clone(),
        serde_json::from_str(&resource.resource_model).expect("stored budget model should be JSON"),
    )
}

#[test]
fn budget_schema_admits_recursive_expressions_and_float_amounts() {
    let config = budgets_budget_config();

    let budget = config
        .schema
        .as_schema()
        .attributes()
        .get("budget")
        .expect("Budget.budget should exist");
    let RawShape::Struct { fields, .. } = budget.attr_type().raw_shape() else {
        panic!("Budget.budget should be a struct");
    };
    let budget_limit = fields
        .iter()
        .find(|field| field.name() == "budget_limit")
        .expect("Budget.budget_limit should exist");
    let RawShape::Struct { fields, .. } = budget_limit.field_type().raw_shape() else {
        panic!("Budget.budget_limit should be a struct");
    };
    let amount = fields
        .iter()
        .find(|field| field.name() == "amount")
        .expect("Budget.budget_limit.amount should exist");
    assert!(matches!(
        amount.field_type().raw_shape(),
        RawShape::Float { .. }
    ));

    let expression = config
        .schema
        .as_schema()
        .defs()
        .get("Expression")
        .expect("recursive Expression definition should be emitted");
    let RawShape::Struct { fields, .. } = expression.raw_shape() else {
        panic!("Expression should be a struct");
    };
    let and = fields
        .iter()
        .find(|field| field.name() == "and")
        .expect("Expression.and should exist");
    assert!(matches!(
        and.field_type().raw_shape(),
        RawShape::List { element_type, .. }
            if matches!(element_type.raw_shape(), RawShape::Ref(name) if name == "Expression")
    ));
    let not = fields
        .iter()
        .find(|field| field.name() == "not")
        .expect("Expression.not should exist");
    assert!(matches!(
        not.field_type().raw_shape(),
        RawShape::Ref(name) if name == "Expression"
    ));
}

#[tokio::test(start_paused = true)]
async fn budgets_budget_create_then_read_preserves_recursive_expression_and_notifications() {
    let (provider, cloudcontrol) = winterbaume_provider().await;
    let resource = budget_resource();
    let id = resource.id.clone();
    let request = common::create_request(resource).await;

    let created = common::dispatch_create(&provider, &id, request)
        .await
        .expect("budgets.Budget create_resource should succeed");
    let created = match created.into_kind() {
        CreateOutcomeKind::Success { state } | CreateOutcomeKind::PartialSuccess { state, .. } => {
            state
        }
    };

    let (stored_identifier, desired_state) = stored_budget(&cloudcontrol).await;
    assert_eq!(created.identifier().as_str(), stored_identifier);
    assert_eq!(desired_state["Budget"]["BudgetName"], BUDGET_NAME);
    assert_eq!(desired_state["Budget"]["BudgetLimit"]["Amount"], 5.25);
    assert_eq!(
        desired_state["Budget"]["FilterExpression"],
        serde_json::json!({
            "And": [
                {
                    "Dimensions": {
                        "Key": "REGION",
                        "MatchOptions": ["EQUALS"],
                        "Values": ["ap-northeast-1"]
                    }
                },
                {
                    "Not": {
                        "Tags": {
                            "Key": "Environment",
                            "MatchOptions": ["EQUALS"],
                            "Values": ["production"]
                        }
                    }
                }
            ]
        })
    );
    assert_eq!(
        desired_state["NotificationsWithSubscribers"],
        serde_json::json!([{
            "Notification": {
                "ComparisonOperator": "GREATER_THAN",
                "NotificationType": "ACTUAL",
                "Threshold": 80.5,
                "ThresholdType": "PERCENTAGE"
            },
            "Subscribers": [{
                "Address": "budget@example.com",
                "SubscriptionType": "EMAIL"
            }]
        }])
    );
    assert_eq!(
        desired_state["ResourceTags"],
        serde_json::json!([{"Key": "Project", "Value": "carina-registry"}])
    );

    let stored_identifier = common::applied_identifier(stored_identifier);
    let read = Provider::read(&provider, &id, &stored_identifier, ReadRequest)
        .await
        .expect("budgets.Budget read through Provider::read should succeed");
    let read = common::found_state(read);

    let Some(Value::Concrete(ConcreteValue::Map(budget))) = read.attributes().get("budget") else {
        panic!("budget must round-trip as a map");
    };
    let Some(Value::Concrete(ConcreteValue::Map(limit))) = budget.get("budget_limit") else {
        panic!("budget_limit must round-trip as a map");
    };
    carina_core::assert_differ_eq!(limit.get("amount"), Some(&float(5.25).to_snapshot()));
    carina_core::assert_differ_eq!(limit.get("unit"), Some(&string("USD").to_snapshot()));
    carina_core::assert_differ_eq!(
        budget.get("filter_expression"),
        Some(&filter_expression(string).to_snapshot())
    );

    carina_core::assert_differ_eq!(
        read.attributes().get("notifications_with_subscribers"),
        Some(
            &list([map([
                (
                    "notification",
                    map([
                        ("comparison_operator", string("GREATER_THAN")),
                        ("notification_type", string("ACTUAL")),
                        ("threshold", float(80.5)),
                        ("threshold_type", string("PERCENTAGE")),
                    ]),
                ),
                (
                    "subscribers",
                    list([map([
                        ("address", string("budget@example.com")),
                        ("subscription_type", string("EMAIL")),
                    ])]),
                ),
            ])])
            .to_snapshot()
        )
    );
    carina_core::assert_differ_eq!(
        read.attributes().get("tags"),
        Some(&map([("Project", string("carina-registry"))]).to_snapshot())
    );
}

#[tokio::test(start_paused = true)]
async fn issue_521_budget_default_tags_round_trip_without_a_diff() {
    let registry = carina_provider_awscc::schemas::schema_registry();
    let config = ProviderConfig {
        name: "awscc".into(),
        attributes: ConfigurationAttributes::new(),
        default_tags: IndexMap::from([
            (
                "team".to_string(),
                carina_core::resource::PublicValue::admit(string("carina"))
                    .expect("public fixture value"),
            ),
            (
                "env".to_string(),
                carina_core::resource::PublicValue::admit(string("default"))
                    .expect("public fixture value"),
            ),
        ])
        .into(),
        source: None,
        version: None,
        revision: None,
        unresolved_attributes: ConfigurationAttributes::new(),
        binding: None,
    };
    // Exercise both default-only tags and resource-level precedence.
    for explicit in [false, true] {
        let mut resource = budget_resource();
        resource.attributes.shift_remove("tags");
        if explicit {
            resource.set_attr("tags", map([("env", string("probe"))]));
        }
        merge_default_tags(&config, std::slice::from_mut(&mut resource), &registry).unwrap();
        assert_budget_tags_round_trip(resource, if explicit { "probe" } else { "default" }).await;
    }
}

#[tokio::test(start_paused = true)]
async fn issue_521_budget_tag_map_round_trip_without_a_diff() {
    let resource = budget_resource().with_attribute(
        "tags",
        map([("team", string("carina")), ("env", string("probe"))]),
    );
    assert_budget_tags_round_trip(resource, "probe").await;
}

async fn assert_budget_tags_round_trip(resource: Resource, environment: &str) {
    let (provider, cloudcontrol) = winterbaume_provider().await;
    let registry = carina_provider_awscc::schemas::schema_registry();
    let expected = map([("team", string("carina")), ("env", string(environment))]);
    carina_core::assert_differ_eq!(resource.get_attr("tags"), Some(&expected));
    assert!(!resource.attributes.contains_key("resource_tags"));

    let id = resource.id.clone();
    let request = common::create_request(resource.clone()).await;
    common::dispatch_create(&provider, &id, request)
        .await
        .unwrap();
    let (identifier, desired) = stored_budget(&cloudcontrol).await;
    let mut tags = desired["ResourceTags"].as_array().unwrap().clone();
    tags.sort_by(|left, right| left["Key"].as_str().cmp(&right["Key"].as_str()));
    assert_eq!(
        tags,
        serde_json::json!([
            {"Key": "env", "Value": environment},
            {"Key": "team", "Value": "carina"}
        ])
        .as_array()
        .unwrap()
        .clone()
    );

    // Cloud Control returns a Key/Value list, in an arbitrary order.
    // Measured carina-test-008, us-east-1, 2026-11-06: create ResourceTags
    // team=carina/env=probe, then get ResourceTags env=probe/team=carina.
    let mut view = cloudcontrol.snapshot(ACCOUNT_ID, REGION).await;
    for stored in view.resources.values_mut() {
        let mut model: serde_json::Value = serde_json::from_str(&stored.resource_model).unwrap();
        model["ResourceTags"].as_array_mut().unwrap().reverse();
        stored.resource_model = model.to_string();
    }
    cloudcontrol
        .restore(ACCOUNT_ID, REGION, view)
        .await
        .unwrap();
    let read = common::found_state(
        Provider::read(
            &provider,
            &id,
            &common::applied_identifier(identifier),
            ReadRequest,
        )
        .await
        .unwrap(),
    );
    carina_core::assert_differ_eq!(read.attributes().get("tags"), Some(&expected.to_snapshot()));
    assert!(!read.attributes().contains_key("resource_tags"));

    let current = read.into_state_for_writeback();
    let desired = common::normalized_resolved_resource(resource).await;
    let saved = RawSavedAttrs::default().lift(&registry);
    let router = carina_provider_awscc::test_comparison_router();
    let comparison = router.comparison_for(&registry, &desired.id).unwrap();
    let result = comparison
        .context()
        .with_references(
            &carina_core::references::prepare_empty_for_tests(),
            &desired.id,
            |context| diff(&desired, &current, &saved, None, comparison, context),
        )
        .unwrap()
        .unwrap();
    assert!(matches!(result, Diff::NoChange(_)), "{result:?}");
}
