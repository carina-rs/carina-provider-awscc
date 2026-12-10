//! Integration coverage for the awscc provider's real Provider-trait apply path
//! against an in-process winterbaume CloudControl mock.
//!
//! winterbaume-cloudcontrol 1.0.1 fixes moriyoshi/winterbaume issue #11: the
//! mock now reproduces CloudFormation-schema shaping for
//! AWS::ElasticLoadBalancingV2::Listener, including write-only stripping,
//! read-only synthesis (for example `ListenerArn`), schema-default fill-in, and
//! enriched sub-structures. This test sends one create request and asserts the
//! full CFN-schema-shaped read state round-trips through the awscc provider's
//! serialization and conversion.

mod common;

use carina_core::provider::{CreateOutcomeKind, Provider, ReadRequest};
use carina_core::resource::{ConcreteValue, Resource, Value};
use carina_provider_awscc::AwsccProvider;
use carina_provider_awscc::provider::AwsccProviderConfig;
use indexmap::IndexMap;
use std::collections::BTreeMap;
use winterbaume_cloudcontrol::CloudControlService;
use winterbaume_core::MockAws;

fn string(value: &str) -> Value {
    Value::Concrete(ConcreteValue::String(value.to_string().into()))
}

fn enum_identifier(value: &str) -> Value {
    Value::Concrete(ConcreteValue::enum_identifier(value))
}

fn int(value: i64) -> Value {
    Value::Concrete(ConcreteValue::Int(value))
}

fn bool_(value: bool) -> Value {
    Value::Concrete(ConcreteValue::Bool(value))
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

fn key_value(key: &'static str, value: &'static str) -> Value {
    map([("key", string(key)), ("value", string(value))])
}

fn listener_resource() -> Resource {
    Resource::with_provider(
        "awscc",
        "elasticloadbalancingv2.Listener",
        "registry_listener",
        None,
    )
    .with_attribute(
        "load_balancer_arn",
        string(
            "arn:aws:elasticloadbalancing:ap-northeast-1:123456789012:loadbalancer/app/registry-alb/abc123",
        ),
    )
    .with_attribute("port", int(443))
    .with_attribute("protocol", enum_identifier("https"))
    .with_attribute(
        "certificates",
        list([map([(
            "certificate_arn",
            string("arn:aws:acm:ap-northeast-1:123456789012:certificate/aaaa-bbbb"),
        )])]),
    )
    .with_attribute(
        "default_actions",
        list([map([
            ("type", enum_identifier("forward")),
            (
                "target_group_arn",
                string(
                    "arn:aws:elasticloadbalancing:ap-northeast-1:123456789012:targetgroup/registry-tg/def456",
                ),
            ),
        ])]),
    )
}

async fn winterbaume_provider() -> AwsccProvider {
    let mock = MockAws::builder()
        .with_service(CloudControlService::new())
        .build();
    let config = mock.sdk_config("us-east-1").await;

    AwsccProvider::from_sdk_config(
        carina_provider_awscc::BoundedSdkConfig::for_test(config),
        &AwsccProviderConfig::default(),
    )
    .await
}

fn attributes(
    entries: impl IntoIterator<Item = (&'static str, Value)>,
) -> BTreeMap<String, carina_core::resource::SnapshotValue> {
    entries
        .into_iter()
        .map(|(key, value)| (key.to_string(), value.to_snapshot()))
        .collect()
}

fn concrete_string_attribute<'a>(
    attributes: &'a BTreeMap<String, carina_core::resource::SnapshotValue>,
    attribute_name: &str,
) -> &'a str {
    match attributes.get(attribute_name) {
        Some(Value::Concrete(ConcreteValue::String(value))) => value.expose_plaintext(),
        other => panic!("{attribute_name} must be a String, got {other:?}"),
    }
}

fn is_lower_hex16(value: &str) -> bool {
    value.len() == 16 && value.chars().all(|ch| ch.is_ascii_hexdigit())
}

fn listener_attributes() -> Value {
    list([
        key_value("routing.http.response.server.enabled", "true"),
        key_value(
            "routing.http.response.access_control_allow_headers.header_value",
            "",
        ),
        key_value("routing.http.response.x_frame_options.header_value", ""),
        key_value(
            "routing.http.response.access_control_allow_methods.header_value",
            "",
        ),
        key_value(
            "routing.http.response.access_control_allow_origin.header_value",
            "",
        ),
        key_value(
            "routing.http.response.access_control_allow_credentials.header_value",
            "",
        ),
        key_value(
            "routing.http.response.x_content_type_options.header_value",
            "",
        ),
        key_value(
            "routing.http.response.content_security_policy.header_value",
            "",
        ),
        key_value(
            "routing.http.response.access_control_expose_headers.header_value",
            "",
        ),
        key_value(
            "routing.http.response.strict_transport_security.header_value",
            "",
        ),
        key_value(
            "routing.http.response.access_control_max_age.header_value",
            "",
        ),
    ])
}

#[tokio::test(start_paused = true)]
async fn listener_create_then_read_round_trips_full_shaped_state() {
    let provider = winterbaume_provider().await;
    let resource = listener_resource();
    let id = resource.id.clone();
    let request = common::create_request(resource).await;

    let created = common::dispatch_create(&provider, &id, request)
        .await
        .expect("elasticloadbalancingv2.Listener create_resource should succeed");
    let created = match created.into_kind() {
        CreateOutcomeKind::Success { state } => state,
        CreateOutcomeKind::PartialSuccess { diagnostic, .. } => {
            panic!(
                "roundtrip create should be full success, got partial: {:?}",
                diagnostic
            )
        }
    };
    let identifier = created.identifier();

    let read = Provider::read(&provider, &id, identifier, ReadRequest)
        .await
        .expect("elasticloadbalancingv2.Listener read through Provider::read should succeed");
    let read = common::found_state(read);

    assert_eq!(read.identifier(), identifier);

    let listener_arn = concrete_string_attribute(read.attributes(), "listener_arn");
    let suffix = listener_arn
        .strip_prefix(
            "arn:aws:elasticloadbalancing:ap-northeast-1:123456789012:listener/app/registry-alb/abc123/",
        )
        .expect("listener_arn must derive from load_balancer_arn and append a listener suffix");
    assert!(
        is_lower_hex16(suffix),
        "listener_arn suffix must be 16 hex characters: {suffix}"
    );

    let target_group_arn =
        "arn:aws:elasticloadbalancing:ap-northeast-1:123456789012:targetgroup/registry-tg/def456";
    let expected = attributes([
        (
            "load_balancer_arn",
            string(
                "arn:aws:elasticloadbalancing:ap-northeast-1:123456789012:loadbalancer/app/registry-alb/abc123",
            ),
        ),
        ("port", int(443)),
        ("protocol", string("HTTPS")),
        (
            "certificates",
            list([map([(
                "certificate_arn",
                string("arn:aws:acm:ap-northeast-1:123456789012:certificate/aaaa-bbbb"),
            )])]),
        ),
        ("alpn_policy", list([])),
        (
            "default_actions",
            list([map([
                ("type", string("forward")),
                ("target_group_arn", string(target_group_arn)),
                (
                    "forward_config",
                    map([
                        (
                            "target_group_stickiness_config",
                            map([("enabled", bool_(false))]),
                        ),
                        (
                            "target_groups",
                            list([map([
                                ("target_group_arn", string(target_group_arn)),
                                ("weight", int(1)),
                            ])]),
                        ),
                    ]),
                ),
            ])]),
        ),
        ("listener_arn", string(listener_arn)),
        ("listener_attributes", listener_attributes()),
    ]);
    assert_eq!(
        read.attributes(),
        &expected,
        "read-back attributes must exactly match the full shaped ELBv2 listener state"
    );
}

#[tokio::test(start_paused = true)]
async fn oidc_two_action_listener_read_shape() {
    use std::collections::BTreeSet;

    let provider = winterbaume_provider().await;
    let target_group_arn =
        "arn:aws:elasticloadbalancing:ap-northeast-1:123456789012:targetgroup/registry-tg/def456";
    // Match acceptance-tests/elasticloadbalancingv2_listener_oidc/step1.crn:
    // the base resource already supplies HTTPS, port 443, and a certificate.
    let resource = listener_resource()
        .with_attribute("ssl_policy", string("ELBSecurityPolicy-TLS13-1-2-2021-06"))
        .with_attribute(
            "default_actions",
            list([
                map([
                    ("order", int(1)),
                    ("type", enum_identifier("authenticate_oidc")),
                    (
                        "authenticate_oidc_config",
                        map([
                            ("issuer", string("https://issuer.example.com")),
                            (
                                "authorization_endpoint",
                                string("https://issuer.example.com/authorize"),
                            ),
                            ("token_endpoint", string("https://issuer.example.com/token")),
                            (
                                "user_info_endpoint",
                                string("https://issuer.example.com/userinfo"),
                            ),
                            ("client_id", string("carina-acc-oidc")),
                            ("client_secret", string("acc-secret-v1")),
                        ]),
                    ),
                ]),
                map([
                    ("order", int(2)),
                    ("type", enum_identifier("forward")),
                    ("target_group_arn", string(target_group_arn)),
                ]),
            ]),
        );
    let id = resource.id.clone();
    let request = common::create_request(resource).await;
    let created = common::dispatch_create(&provider, &id, request)
        .await
        .expect("OIDC listener create through Provider::create should succeed");
    let created = match created.into_kind() {
        CreateOutcomeKind::Success { state } => state,
        CreateOutcomeKind::PartialSuccess { diagnostic, .. } => {
            panic!("OIDC listener create should be full success, got partial: {diagnostic:?}")
        }
    };
    let read = Provider::read(&provider, &id, created.identifier(), ReadRequest)
        .await
        .expect("OIDC listener read through Provider::read should succeed");
    let read = common::found_state(read);
    let default_actions = read
        .attributes()
        .get("default_actions")
        .expect("read must contain default_actions");
    let default_actions =
        carina_core::value::PersistedValue::encode_provider_value(default_actions, None)
            .expect("read default_actions must encode as JSON")
            .decoded_json();
    println!(
        "READ_DEFAULT_ACTIONS:\n{}",
        serde_json::to_string_pretty(&default_actions)
            .expect("read default_actions must format as pretty JSON")
    );

    let actions = default_actions
        .as_array()
        .expect("read default_actions must be a list");
    assert_eq!(actions.len(), 2, "read must retain exactly two actions");
    assert_eq!(actions[0]["order"], 1, "authored order 1 must remain first");
    assert_eq!(
        actions[1]["order"], 2,
        "authored order 2 must remain second"
    );
    let oidc_action = actions[0].as_object().expect("OIDC action must be a map");
    let forward_action = actions[1]
        .as_object()
        .expect("forward action must be a map");
    let oidc_config = oidc_action["authenticate_oidc_config"]
        .as_object()
        .expect("authenticate_oidc_config must be a map");
    assert!(
        !oidc_config.contains_key("client_secret"),
        "write-only client_secret must be absent from the read"
    );

    let added_keys = |object: &serde_json::Map<String, serde_json::Value>, authored: &[&str]| {
        object
            .keys()
            .filter(|key| !authored.contains(&key.as_str()))
            .cloned()
            .collect::<BTreeSet<_>>()
    };
    // winterbaume 1.0.1 adds no OIDC configuration or action keys. The
    // forward action gains only forward_config, whose full shape is below.
    assert_eq!(
        added_keys(oidc_action, &["order", "type", "authenticate_oidc_config"]),
        BTreeSet::new(),
        "OIDC action must have exactly no server-filled keys"
    );
    assert_eq!(
        added_keys(
            oidc_config,
            &[
                "issuer",
                "authorization_endpoint",
                "token_endpoint",
                "user_info_endpoint",
                "client_id",
                "client_secret",
            ],
        ),
        BTreeSet::new(),
        "authenticate_oidc_config must have exactly no server-filled keys"
    );
    assert_eq!(
        added_keys(forward_action, &["order", "type", "target_group_arn"]),
        BTreeSet::from(["forward_config".to_string()]),
        "forward action must gain exactly forward_config"
    );
    assert_eq!(
        default_actions,
        serde_json::json!([
            {
                "order": 1,
                "type": "authenticate-oidc",
                "authenticate_oidc_config": {
                    "issuer": "https://issuer.example.com",
                    "authorization_endpoint": "https://issuer.example.com/authorize",
                    "token_endpoint": "https://issuer.example.com/token",
                    "user_info_endpoint": "https://issuer.example.com/userinfo",
                    "client_id": "carina-acc-oidc"
                }
            },
            {
                "order": 2,
                "type": "forward",
                "target_group_arn": target_group_arn,
                "forward_config": {
                    "target_group_stickiness_config": { "enabled": false },
                    "target_groups": [{ "target_group_arn": target_group_arn, "weight": 1 }]
                }
            }
        ]),
        "read default_actions must exactly match the mock's shaped state"
    );
}
