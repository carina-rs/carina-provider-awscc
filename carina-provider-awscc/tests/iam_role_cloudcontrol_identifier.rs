mod common;

use carina_core::provider::{CreateOutcomeKind, Provider, ReadRequest};
use carina_core::resource::{ConcreteValue, Resource, Value};
use carina_provider_awscc::AwsccProvider;
use carina_provider_awscc::provider::AwsccProviderConfig;
use indexmap::IndexMap;
use serde_json::json;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use winterbaume_core::{MockAws, MockRequest, MockResponse, MockService, json_error_response};

const ROLE_NAME: &str = "carina-acc-test-role";
const ROLE_NAME_PREFIX: &str = "carina-acc-test-";
const ROLE_PATH: &str = "/foo/";
const PATH_QUALIFIED_IDENTIFIER: &str = "/foo/carina-acc-test-role";
const REQUEST_TOKEN: &str = "iam-role-create-token";

#[derive(Clone, Default)]
struct IamRoleIdentifierCloudControl {
    get_identifiers: Arc<Mutex<Vec<String>>>,
}

impl IamRoleIdentifierCloudControl {
    fn get_identifiers(&self) -> Vec<String> {
        self.get_identifiers.lock().unwrap().clone()
    }
}

impl MockService for IamRoleIdentifierCloudControl {
    fn service_name(&self) -> &str {
        "cloudcontrolapi"
    }

    fn url_patterns(&self) -> Vec<&str> {
        vec![
            r"https?://cloudcontrolapi\..*\.amazonaws\.com",
            r"https?://cloudcontrolapi\.amazonaws\.com",
        ]
    }

    fn handle(
        &self,
        request: MockRequest,
    ) -> Pin<Box<dyn Future<Output = MockResponse> + Send + '_>> {
        Box::pin(async move {
            let action = request
                .headers
                .get("x-amz-target")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.split('.').next_back())
                .unwrap_or("");
            match action {
                "CreateResource" => create_resource_response(),
                "GetResourceRequestStatus" => create_status_response(),
                "GetResource" => self.get_resource_response(&request.body),
                _ => json_error_response(
                    501,
                    "NotImplementedError",
                    &format!("{action} is not implemented in test mock"),
                ),
            }
        })
    }
}

fn create_resource_response() -> MockResponse {
    MockResponse::json(
        200,
        json!({
            "ProgressEvent": {
                "TypeName": "AWS::IAM::Role",
                "Identifier": PATH_QUALIFIED_IDENTIFIER,
                "RequestToken": REQUEST_TOKEN,
                "Operation": "CREATE",
                "OperationStatus": "IN_PROGRESS"
            }
        })
        .to_string(),
    )
}

fn create_status_response() -> MockResponse {
    MockResponse::json(
        200,
        json!({
            "ProgressEvent": {
                "TypeName": "AWS::IAM::Role",
                "Identifier": PATH_QUALIFIED_IDENTIFIER,
                "RequestToken": REQUEST_TOKEN,
                "Operation": "CREATE",
                "OperationStatus": "SUCCESS"
            }
        })
        .to_string(),
    )
}

impl IamRoleIdentifierCloudControl {
    fn get_resource_response(&self, body: &[u8]) -> MockResponse {
        let input: serde_json::Value = serde_json::from_slice(body).unwrap();
        let identifier = input
            .get("Identifier")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_string();
        self.get_identifiers
            .lock()
            .unwrap()
            .push(identifier.clone());
        if identifier != PATH_QUALIFIED_IDENTIFIER && identifier != ROLE_NAME {
            return json_error_response(
                404,
                "ResourceNotFoundException",
                &format!("AWS::IAM::Role {identifier} not found"),
            );
        }

        let properties = json!({
            "Arn": format!("arn:aws:iam::123456789012:role{ROLE_PATH}{ROLE_NAME}"),
            "AssumeRolePolicyDocument": assume_role_policy_json(),
            "MaxSessionDuration": 3600,
            "Path": ROLE_PATH,
            "RoleId": "AROATESTROLEID",
            "RoleName": ROLE_NAME
        });
        let properties = properties.to_string();
        MockResponse::json(
            200,
            json!({
                "TypeName": "AWS::IAM::Role",
                "Identifier": PATH_QUALIFIED_IDENTIFIER,
                "Properties": properties,
                "ResourceDescription": {
                    "Identifier": PATH_QUALIFIED_IDENTIFIER,
                    "Properties": properties
                }
            })
            .to_string(),
        )
    }
}

fn string(value: &str) -> Value {
    Value::Concrete(ConcreteValue::String(value.to_string().into()))
}

fn enum_identifier(value: &str) -> Value {
    Value::Concrete(ConcreteValue::enum_identifier(value))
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

fn assume_role_policy_json() -> serde_json::Value {
    json!({
        "Version": "2012-10-17",
        "Statement": [{
            "Effect": "Allow",
            "Principal": { "Service": "ec2.amazonaws.com" },
            "Action": "sts:AssumeRole"
        }]
    })
}

fn assume_role_policy_value() -> Value {
    map([
        ("version", enum_identifier("2012_10_17")),
        (
            "statement",
            list([map([
                ("effect", enum_identifier("allow")),
                ("principal", map([("service", string("ec2.amazonaws.com"))])),
                ("action", string("sts:AssumeRole")),
            ])]),
        ),
    ])
}

fn iam_role_resource() -> Resource {
    let resource = Resource::with_provider("awscc", "iam.Role", "role", None)
        .with_attribute("role_name_prefix", string(ROLE_NAME_PREFIX))
        .with_attribute("path", string(ROLE_PATH))
        .with_attribute("assume_role_policy_document", assume_role_policy_value());
    let mut file = carina_core::parser::ExpandedFile::<()>::default();
    file.resources.push(resource);
    carina_core::identifier::resolve_attr_prefixes(
        &mut file,
        &carina_provider_awscc::schemas::schema_registry(),
    )
    .expect("IAM role fixture prefixes must canonicalize before provider preparation");
    file.resources.pop().expect("one IAM role fixture")
}

async fn provider_with_mock(service: IamRoleIdentifierCloudControl) -> AwsccProvider {
    let mock = MockAws::builder().with_service(service).build();
    let config = mock.sdk_config("us-east-1").await;

    AwsccProvider::from_sdk_config(
        carina_provider_awscc::BoundedSdkConfig::for_test(config),
        &AwsccProviderConfig::default(),
    )
    .await
}

#[tokio::test(start_paused = true)]
async fn iam_role_create_with_role_name_prefix_canonicalizes_identifier_from_read_state() {
    let service = IamRoleIdentifierCloudControl::default();
    let provider = provider_with_mock(service.clone()).await;
    let resource = iam_role_resource();
    let id = resource.id.clone();
    let Some(Value::Concrete(ConcreteValue::String(requested_name))) =
        resource.get_attr("role_name")
    else {
        panic!("prefix fixture must resolve RoleName");
    };
    let requested_name = requested_name.expose_plaintext().to_string();
    let request = common::create_request(resource).await;

    let created = common::dispatch_create(&provider, &id, request)
        .await
        .expect("iam.Role create should succeed with canonical RoleName identifier");
    let created = match created.into_kind() {
        CreateOutcomeKind::Success { state } => state,
        CreateOutcomeKind::PartialSuccess { diagnostic, .. } => {
            panic!("iam.Role create should be full success, got partial: {diagnostic:?}")
        }
    };

    assert_eq!(created.identifier().as_str(), ROLE_NAME);
    assert_eq!(
        created.attributes().get("role_name"),
        Some(&string(ROLE_NAME).to_snapshot())
    );
    assert_eq!(
        service.get_identifiers(),
        vec![
            requested_name.clone(),
            PATH_QUALIFIED_IDENTIFIER.to_string()
        ]
    );

    let read = Provider::read(&provider, &id, created.identifier(), ReadRequest)
        .await
        .expect("iam.Role read should use the stored RoleName identifier");
    let read = common::found_state(read);

    assert_eq!(read.identifier().as_str(), ROLE_NAME);
    assert_eq!(
        service.get_identifiers(),
        vec![
            requested_name,
            PATH_QUALIFIED_IDENTIFIER.to_string(),
            ROLE_NAME.to_string()
        ]
    );
}
