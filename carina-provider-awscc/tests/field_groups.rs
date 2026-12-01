#![cfg(not(target_arch = "wasm32"))]

#[path = "support/field_groups.rs"]
mod support;

use carina_core::protocol_convert::{protocol_to_resource_schema, resource_schema_to_protocol};
use carina_core::schema::ValidatedResourceSchema;

fn protocol_round_trip(schema: &ValidatedResourceSchema) -> ValidatedResourceSchema {
    let wire = resource_schema_to_protocol(schema).unwrap();
    let json = serde_json::to_string(&wire).unwrap();
    let decoded = serde_json::from_str(&json).unwrap();
    protocol_to_resource_schema(&decoded).unwrap()
}

#[test]
fn step6_cached_field_groups_validate_natively() {
    for schema in support::cached_schemas() {
        support::assert_cached_group(&schema);
    }
}

#[test]
fn step6_cached_field_groups_survive_protocol_json() {
    for schema in support::cached_schemas() {
        support::assert_cached_group(&protocol_round_trip(&schema));
    }
}

#[test]
fn step6_root_and_nested_groups_validate_natively() {
    for exactly_one in [false, true] {
        support::assert_synthetic_groups(&support::synthetic_schema(exactly_one), exactly_one);
    }
}

#[test]
fn step6_root_and_nested_groups_survive_protocol_json() {
    for exactly_one in [false, true] {
        let schema = protocol_round_trip(&support::synthetic_schema(exactly_one));
        support::assert_synthetic_groups(&schema, exactly_one);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn step6_cached_field_groups_survive_loaded_wasm() {
    use carina_core::provider::ProviderFactory;
    use carina_plugin_host::{WasmLoadNoticeSink, WasmProviderFactory};
    use carina_provider_resolver::{ProviderLoadIdentity, ProviderTrustClass, VerifiedLoad};

    // Cargo layouts vary, so custom artifact paths must be explicit.
    let wasm = std::env::var_os("AWSCC_PROVIDER_WASM")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../target/wasm32-wasip2/release/carina-provider-awscc.wasm")
        });
    let bytes = std::fs::read(&wasm).unwrap_or_else(|err| {
        panic!(
            "failed to read {}: {err}; build the release wasm32-wasip2 provider or set AWSCC_PROVIDER_WASM",
            wasm.display()
        )
    });
    let load = VerifiedLoad::for_test(
        &bytes,
        ProviderLoadIdentity::for_test("awscc", ProviderTrustClass::Untrusted),
    );
    let cache = tempfile::tempdir().unwrap();
    let mut notices = WasmLoadNoticeSink::new(|notice| eprintln!("{notice}"));
    let factory = WasmProviderFactory::from_bytes_with_cache_dir(load, cache.path(), &mut notices)
        .await
        .unwrap();
    let witness = factory.schema_witness();
    for native in support::cached_schemas() {
        let schema = witness
            .resources()
            .iter()
            .find(|schema| schema.parts().resource_type == native.parts().resource_type)
            .unwrap();
        support::assert_cached_group(schema);
    }
}
