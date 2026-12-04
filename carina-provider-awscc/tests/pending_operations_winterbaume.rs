//! Host-driven CloudControl step coverage against winterbaume.

#![cfg(not(target_arch = "wasm32"))]

use carina_core::test_utils::provider_text::BindProviderText as _;
mod common;

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use carina_core::provider::{CreateOutcomeKind, DeleteRequest, ProviderDirectiveSchema};
use carina_core::resource::{ConcreteValue, Directives, Resource, Value};
use carina_provider_awscc::provider::AwsccProviderConfig;
use carina_provider_awscc::{
    AwsccProvider, CcCreateToken, CcDeleteToken, CcUpdateToken, ClientToken,
};
use carina_provider_protocol::OperationStep;
use serde::{Serialize, de::DeserializeOwned};
use winterbaume_cloudcontrol::CloudControlService;
use winterbaume_core::{MockAws, MockRequest, MockResponse, MockService, StatefulService};

const ACCOUNT_ID: &str = "123456789012";
const REGION: &str = "us-east-1";
const TYPE_NAME: &str = "AWS::ECR::Repository";
const REPOSITORY_NAME: &str = "pending-operation-test";
const TEST_CLIENT_TOKEN: &str = "00000000-0000-4000-8000-000000000001";

fn delete_request() -> DeleteRequest {
    DeleteRequest::resolve(&Directives::default(), ProviderDirectiveSchema::Unavailable)
}

struct CountingCloudControl {
    inner: CloudControlService,
    calls: Mutex<HashMap<String, usize>>,
}

impl CountingCloudControl {
    fn new() -> Self {
        Self {
            inner: CloudControlService::new(),
            calls: Mutex::new(HashMap::new()),
        }
    }

    fn calls(&self, action: &str) -> usize {
        self.calls
            .lock()
            .expect("CloudControl call-count lock")
            .get(action)
            .copied()
            .unwrap_or(0)
    }

    async fn stored_identifier(&self) -> String {
        let view = self.inner.snapshot(ACCOUNT_ID, REGION).await;
        let resources = view
            .resources
            .values()
            .filter(|resource| resource.type_name == TYPE_NAME)
            .collect::<Vec<_>>();
        assert_eq!(resources.len(), 1);
        resources[0].identifier.clone()
    }
}

impl MockService for CountingCloudControl {
    fn service_name(&self) -> &str {
        self.inner.service_name()
    }

    fn url_patterns(&self) -> Vec<&str> {
        self.inner.url_patterns()
    }

    fn handle(
        &self,
        request: MockRequest,
    ) -> Pin<Box<dyn Future<Output = MockResponse> + Send + '_>> {
        let action = request
            .headers
            .get("x-amz-target")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split('.').next_back())
            .expect("CloudControl request should carry x-amz-target")
            .to_string();
        *self
            .calls
            .lock()
            .expect("CloudControl call-count lock")
            .entry(action)
            .or_default() += 1;
        self.inner.handle(request)
    }
}

fn string(value: &str) -> Value {
    Value::Concrete(ConcreteValue::String(value.to_string().into()))
}

fn repository_resource() -> Resource {
    Resource::with_provider("awscc", "ecr.Repository", "pending", None)
        .with_attribute("repository_name", string(REPOSITORY_NAME))
}

async fn provider() -> (AwsccProvider, Arc<CountingCloudControl>) {
    let cloudcontrol = Arc::new(CountingCloudControl::new());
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

fn assert_token_round_trip<T>(token: T)
where
    T: Serialize + DeserializeOwned + std::fmt::Debug + PartialEq,
{
    let json = serde_json::to_string(&token).expect("serialize pending token");
    assert_eq!(
        serde_json::from_str::<T>(&json).expect("deserialize pending token"),
        token
    );
}

fn assert_token_json_round_trip<T>(expected_json: &str)
where
    T: Serialize + DeserializeOwned + std::fmt::Debug + PartialEq,
{
    let token = serde_json::from_str::<T>(expected_json).expect("deserialize pending token");
    assert_eq!(
        serde_json::to_string(&token).expect("serialize pending token"),
        expected_json
    );
    assert_token_round_trip(token);
}

fn client_token(value: &str) -> ClientToken {
    serde_json::from_value(serde_json::json!(value)).expect("deserialize test client token")
}

fn assert_create_token_round_trip(expected_json: &str) {
    let token = serde_json::from_str::<CcCreateToken>(expected_json)
        .expect("deserialize create pending token");
    let json = serde_json::to_string(&token).expect("serialize create pending token");
    assert_eq!(json, expected_json);
    assert_eq!(
        serde_json::from_str::<CcCreateToken>(&json).expect("round-trip create pending token"),
        token
    );
}

#[test]
fn continuation_tokens_round_trip() {
    assert_create_token_round_trip(&format!(
        r#"{{"phase":"not_issued","attempt":1,"client_token":"{TEST_CLIENT_TOKEN}","poll_after_secs":5}}"#
    ));
    assert_create_token_round_trip(
        r#"{"phase":"unconfirmed","attempt":2,"resends":3,"client_token":"00000000-0000-4000-8000-000000000001","poll_after_secs":5}"#,
    );
    assert_create_token_round_trip(&format!(
        r#"{{"phase":"in_flight","request":"create-request","attempt":3,"identifier":"{REPOSITORY_NAME}","poll_after_secs":5}}"#
    ));
    assert_token_json_round_trip::<CcUpdateToken>(
        r#"{"phase":"not_issued","attempt":4,"client_token":"00000000-0000-4000-8000-000000000003"}"#,
    );
    assert_token_json_round_trip::<CcUpdateToken>(
        r#"{"phase":"unconfirmed","attempt":5,"resends":6,"client_token":"00000000-0000-4000-8000-000000000004"}"#,
    );
    assert_token_json_round_trip::<CcUpdateToken>(
        r#"{"phase":"in_flight","request":"update-request","attempt":6}"#,
    );
    assert_token_json_round_trip::<CcDeleteToken>(
        r#"{"phase":"detach_igw","request":{"phase":"unconfirmed","attempt":7,"resends":8,"client_token":"00000000-0000-4000-8000-000000000006"}}"#,
    );
    assert_token_json_round_trip::<CcDeleteToken>(
        r#"{"phase":"detach_igw","request":{"phase":"in_flight","request":"detach-request","attempt":8}}"#,
    );
    assert_token_json_round_trip::<CcDeleteToken>(
        r#"{"phase":"delete","request":{"phase":"not_issued","attempt":9,"client_token":"00000000-0000-4000-8000-000000000008"}}"#,
    );
    assert_token_json_round_trip::<CcDeleteToken>(
        r#"{"phase":"delete","request":{"phase":"in_flight","request":"delete-request","attempt":10}}"#,
    );
}

#[test]
fn additional_continuation_variants_round_trip() {
    assert_create_token_round_trip(
        r#"{"phase":"in_flight","request":"create-request","attempt":3,"poll_after_secs":5}"#,
    );
    assert_create_token_round_trip(
        r#"{"phase":"read_back","identifier":"repository","resource_type":"ecr.Repository"}"#,
    );
    assert_token_json_round_trip::<CcUpdateToken>(
        r#"{"phase":"read_back","continuation":{"identifier":"repository","resource_type":"ecr.Repository"}}"#,
    );
    assert_token_json_round_trip::<CcUpdateToken>(
        r#"{"phase":"read_back","continuation":{"identifier":"repository","resource_type":"ecr.Repository","handler_failure":"handler failed"}}"#,
    );
    assert_token_json_round_trip::<CcDeleteToken>(
        r#"{"phase":"detach_igw","request":{"phase":"not_issued","attempt":7,"client_token":"00000000-0000-4000-8000-000000000006"}}"#,
    );
    assert_token_json_round_trip::<CcDeleteToken>(
        r#"{"phase":"delete","request":{"phase":"unconfirmed","attempt":9,"resends":8,"client_token":"00000000-0000-4000-8000-000000000008"}}"#,
    );
}

#[test]
fn create_continuation_debug_omits_client_token() {
    let token = serde_json::from_value::<CcCreateToken>(serde_json::json!({
        "phase": "not_issued",
        "attempt": 1,
        "client_token": TEST_CLIENT_TOKEN,
    }))
    .expect("deserialize create continuation");
    let debug = format!("{token:?}");

    assert_eq!(debug, "NotIssued { attempt: 1, poll_after_secs: 5 }");
    assert!(!debug.contains(TEST_CLIENT_TOKEN));
}

#[test]
fn client_token_debug_redacts_value() {
    let debug = format!("{:?}", client_token(TEST_CLIENT_TOKEN));

    assert_eq!(debug, "ClientToken(<redacted>)");
    assert!(!debug.contains(TEST_CLIENT_TOKEN));
}

#[test]
fn invalid_client_tokens_fail_at_deserialization() {
    for value in ["".to_string(), "a".repeat(129)] {
        let error = serde_json::from_value::<ClientToken>(serde_json::json!(value))
            .expect_err("an invalid ClientToken length must be rejected");
        assert_eq!(
            error.to_string(),
            "CloudControl ClientToken length must be between 1 and 128"
        );
    }

    let error = serde_json::from_value::<ClientToken>(serde_json::json!("not valid"))
        .expect_err("invalid ClientToken characters must be rejected");
    assert_eq!(
        error.to_string(),
        "CloudControl ClientToken must match the pattern [-A-Za-z0-9+/=]+"
    );
}

#[test]
fn old_create_continuation_without_client_token_mints_one() {
    let token: CcCreateToken = serde_json::from_value(serde_json::json!({
        "phase": "not_issued",
        "attempt": 3,
    }))
    .expect("old create continuation should deserialize");
    let encoded = serde_json::to_value(token).expect("serialize upgraded create continuation");
    let client_token = encoded["client_token"]
        .as_str()
        .expect("upgraded create continuation should contain a client token");

    assert!(common::is_uuidish(client_token));
}

#[tokio::test(start_paused = true)]
async fn create_dispatch_and_delete_steps_make_one_issue_and_one_status_call_each() {
    let (provider, cloudcontrol) = provider().await;
    let resource = repository_resource();
    let id = resource.id.clone();
    let request = common::create_request(resource).await;

    let created = match common::dispatch_create(&provider, &id, request)
        .await
        .expect("dispatch create")
        .into_kind()
    {
        CreateOutcomeKind::Success { state } => state,
        other => panic!("create poll must settle, got {other:?}"),
    };
    assert_eq!(cloudcontrol.calls("CreateResource"), 1);
    assert_eq!(cloudcontrol.calls("GetResourceRequestStatus"), 1);
    assert_eq!(cloudcontrol.calls("GetResource"), 1);

    let stored_identifier = common::applied_identifier(cloudcontrol.stored_identifier().await);
    let delete_token = match provider
        .delete_step(&id, &stored_identifier, &delete_request())
        .await
        .expect("issue delete")
    {
        OperationStep::Pending {
            pending,
            poll_after_secs,
            phase,
        } => {
            assert_eq!(phase, carina_provider_protocol::PendingPhase::Operation);
            assert_eq!(poll_after_secs, 1);
            pending
        }
        OperationStep::Done(()) => panic!("delete must defer"),
        OperationStep::Verdict(error) => panic!("delete failed: {}", error.into_host_for_test()),
    };
    assert_eq!(created.identifier().as_str(), REPOSITORY_NAME);
    assert_eq!(cloudcontrol.calls("DeleteResource"), 1);

    assert!(matches!(
        provider
            .poll_delete_step(&id, &stored_identifier, &delete_request(), delete_token,)
            .await
            .expect("poll delete"),
        OperationStep::Done(())
    ));
    assert_eq!(cloudcontrol.calls("DeleteResource"), 1);
    assert_eq!(cloudcontrol.calls("GetResourceRequestStatus"), 2);
}

#[tokio::test]
async fn native_provider_drives_create_and_delete_to_completion() {
    // Exercise production sleeps with a stateful mock. A missing read response
    // must fail this whole test before the default 120-second read-back budget.
    tokio::time::timeout(Duration::from_secs(10), async {
        let (provider, cloudcontrol) = provider().await;
        let resource = repository_resource();
        let id = resource.id.clone();
        let request = common::create_request(resource).await;
        let schemas = carina_provider_awscc::schemas::schema_registry();
        let boundary = carina_core::test_utils::provider_text::boundary_with_components(
            Box::new(provider),
            Box::new(carina_provider_awscc::AwsccNormalizer),
            &schemas,
        );
        let (create, _cancellation) = carina_core::executor::dispatch_create_for_writeback(
            &boundary,
            carina_core::replacement::create_permit_for_test(request),
        );
        let created = create
            .await
            .expect("native create should drive pending steps")
            .state;
        assert_eq!(created.identifier.as_deref(), Some(REPOSITORY_NAME));
        assert_eq!(cloudcontrol.calls("CreateResource"), 1);
        assert_eq!(cloudcontrol.calls("GetResourceRequestStatus"), 1);
        assert_eq!(cloudcontrol.calls("GetResource"), 1);

        let stored_identifier = common::applied_identifier(cloudcontrol.stored_identifier().await);
        let permit = carina_core::executor::delete_permit_for_test(
            id,
            stored_identifier,
            Default::default(),
        );
        carina_core::executor::dispatch_delete(&boundary, permit, &schemas)
            .await
            .expect("native delete should drive pending steps");
        assert_eq!(cloudcontrol.calls("DeleteResource"), 1);
        assert_eq!(cloudcontrol.calls("GetResourceRequestStatus"), 2);
    })
    .await
    .expect("native lifecycle must finish without exhausting the read-back budget");
}
