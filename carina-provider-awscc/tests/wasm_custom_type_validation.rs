use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use carina_core::provider::{
    ProviderFactory, collect_schemas, provider_custom_types_from_factories,
};
use carina_core::resource::{ConcreteValue, Value};
use carina_core::schema::{ConfigSecrecy, SchemaKind, SecretRequirement};
use carina_plugin_host::{WasmLoadNoticeSink, WasmProviderFactory};
use carina_plugin_sdk::provider_schema_to_json;
use carina_provider_awscc::AwsccProviderFactory;
use carina_provider_resolver::{ProviderLoadIdentity, VerifiedLoad};

fn release_wasm_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("AWSCC_PROVIDER_WASM") {
        return Some(path.into());
    }
    let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    for name in ["carina-provider-awscc.wasm", "carina_provider_awscc.wasm"] {
        let path = workspace_root
            .join("target/wasm32-wasip2/release")
            .join(name);
        if path.exists() {
            return Some(path);
        }
    }
    None
}

#[tokio::test(flavor = "multi_thread")]
async fn flow_log_integer_validator_dispatches_through_the_wasm_guest() {
    let Some(wasm_path) = release_wasm_path() else {
        let message = "release WASM component not found; build with: \
            cargo build --offline -p carina-provider-awscc --target wasm32-wasip2 --release";
        if std::env::var_os("CI").is_some() {
            panic!("CI requires the guest-bridge validation test: {message}");
        }
        eprintln!("SKIP: {message}");
        return;
    };

    let bytes = std::fs::read(&wasm_path).expect("read AWSCC WASM component");
    let identity = ProviderLoadIdentity::for_test("awscc");
    let load = VerifiedLoad::for_test(&bytes, identity);
    let cache = tempfile::tempdir().expect("create isolated compiled-WASM cache");
    let mut notices = WasmLoadNoticeSink::new(|notice| eprintln!("{notice}"));
    let factory = WasmProviderFactory::from_bytes_with_cache_dir(load, cache.path(), &mut notices)
        .await
        .expect("load AWSCC WASM component through the production host");
    let native = AwsccProviderFactory.schema_witness();
    let wasm = factory.schema_witness();
    assert_eq!(
        native.config().parts().keys().collect::<Vec<_>>(),
        wasm.config().parts().keys().collect::<Vec<_>>()
    );
    for (name, attribute) in wasm.config().parts() {
        assert_eq!(
            attribute.secrecy(),
            match name.as_str() {
                "access_key_id" | "secret_access_key" | "session_token" =>
                    ConfigSecrecy::Secret(SecretRequirement::Optional),
                _ => ConfigSecrecy::Public,
            },
            "unexpected secrecy for AWSCC provider config attribute {name} across WASM"
        );
    }
    assert_eq!(
        factory.credential_defaults(),
        [
            ("access_key_id".into(), vec!["AWS_ACCESS_KEY_ID".into()]),
            (
                "secret_access_key".into(),
                vec!["AWS_SECRET_ACCESS_KEY".into()]
            ),
            ("session_token".into(), vec!["AWS_SESSION_TOKEN".into()]),
        ]
        .into()
    );
    assert!(native.assignability_edges().is_empty());
    assert_eq!(native.assignability_edges(), wasm.assignability_edges());
    let serialized = provider_schema_to_json(&wasm).expect("serialize loaded WASM witness");
    assert!(serialized.contains("\"assignability_edges\":[]"));

    let factories: Arc<Vec<Box<dyn ProviderFactory>>> = Arc::new(vec![Box::new(factory)]);
    let schemas = collect_schemas(&factories);
    let flow_log = schemas
        .get("awscc", "ec2.FlowLog", SchemaKind::Resource)
        .expect("ec2.FlowLog schema must cross the WASM boundary");
    let custom_types = provider_custom_types_from_factories(Arc::clone(&factories));
    let validate = |value: i64| {
        let attributes: HashMap<String, Value> = HashMap::from([
            (
                "max_aggregation_interval".to_string(),
                Value::Concrete(ConcreteValue::Int(value)),
            ),
            (
                "resource_id".to_string(),
                Value::Concrete(ConcreteValue::String("vpc-0123456789abcdef0".into())),
            ),
            (
                "resource_type".to_string(),
                Value::Concrete(ConcreteValue::enum_identifier(
                    "awscc.ec2.FlowLog.ResourceType.vpc",
                )),
            ),
        ]);
        let values = attributes.into_iter().collect();
        carina_core::test_utils::admit_resource_attributes(
            flow_log,
            &values,
            &|_| false,
            &custom_types,
        )
    };

    validate(60).expect("guest bridge must parse and accept integer witness 60");
    let errors = validate(61).expect_err(
        "guest bridge must parse and reject integer witness 61 before any operation call",
    );
    // The host canonicalizes ConcreteValue::Int(61) with i64::to_string. This
    // value-bearing diagnostic is emitted only after the guest parses that text
    // as i64 and invokes the integer callback. The public bridge does not expose
    // the raw WIT string for an independent equality assertion here.
    assert!(
        errors
            .iter()
            .any(|error| error.to_string().contains("Value 61 is not a valid value")),
        "unexpected validation errors: {errors:#?}"
    );
}
