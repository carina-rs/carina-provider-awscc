//! Carina AWS Cloud Control Provider
//!
//! AWS Cloud Control API Provider implementation.
//!
//! Credentials and diagnostics are session-bound through
//! `carina_aws_types::AwsSdkConfig`. Credential sources, including assumed roles,
//! are registered before signing in WASM. Emit typed diagnostics through the
//! session's `ProviderDiagnostics`; guest stdout/stderr are discarded.
//!
//! ## Module Structure
//!
//! - `resources` - Schema configuration tests
//! - `provider` - AwsccProvider implementation
//! - `schemas` - Auto-generated resource schemas

mod kms_reference;
mod partition;
pub mod provider;
mod references;
mod resend_safety;
pub mod resources;
pub mod schemas;
mod sdk_config;

#[cfg(any(test, feature = "test-utils"))]
#[doc(hidden)]
pub mod identity_inventory;

#[cfg(test)]
mod test_support;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod resend_guard;

// Re-export main types
pub use provider::{
    AwsccProvider, CcCreateOperation, CcCreateToken, CcDeleteToken, CcRequestPhase, CcUpdateToken,
    ClientToken, InFlightCreate, RequestToken,
};
pub use sdk_config::BoundedSdkConfig;

#[cfg(test)]
use indexmap::IndexMap;

use carina_core::parser::ConfigurationAttributes;

use carina_core::effect::PlanOp;
use carina_core::provider::{
    AppliedIdentifier, BoxFuture, CanonicalProviderConfigAttributes, CreateAttempt, CreateFailure,
    CreateOutcome, CreateRequest, DeleteAttempt, InitializeOutcome, InitializeOutcomeMint,
    Provider, ProviderError, ProviderFactory, ProviderInitialization, ProviderNormalizer,
    ProviderReadyDataSource, ProviderResult, ProviderSession, ProviderValidationInputs,
    ReadOutcome, ReadRequest, ResumeCreateRequest, ResumeFailure, ResumeOutcome, SavedAttrs,
    StateTransformMap, UpdateAttempt, UpdateOutcome, UpdateRequest, ready_noop,
};
use carina_core::resource::{ConcreteValue, ProviderResource, ResourceId, State, Value};
use carina_core::schema::{
    ValidatedConfigSchema, ValidatedProviderSchemaWitness, ValidatedResourceSchema,
};

use crate::provider::AwsccProviderConfig;

#[cfg(all(not(target_arch = "wasm32"), any(test, feature = "test-utils")))]
struct ComparisonOnlyProvider;

#[cfg(all(not(target_arch = "wasm32"), any(test, feature = "test-utils")))]
impl Provider for ComparisonOnlyProvider {
    fn name(&self) -> &str {
        "awscc-comparison-only"
    }

    fn read(
        &self,
        _id: &ResourceId,
        _identifier: &AppliedIdentifier,
        _request: ReadRequest,
    ) -> BoxFuture<'_, ProviderResult<ReadOutcome>> {
        panic!("comparison-only provider must not dispatch read")
    }

    fn read_data_source(
        &self,
        _resource: &ProviderReadyDataSource,
    ) -> BoxFuture<'_, ProviderResult<State>> {
        panic!("comparison-only provider must not dispatch data-source read")
    }

    fn create(
        &self,
        _id: &ResourceId,
        _request: CreateRequest,
        _attempt: CreateAttempt,
    ) -> BoxFuture<'_, Result<CreateOutcome, CreateFailure>> {
        panic!("comparison-only provider must not dispatch create")
    }

    fn resume_create(
        &self,
        _request: ResumeCreateRequest,
    ) -> BoxFuture<'_, Result<ResumeOutcome, ResumeFailure>> {
        panic!("comparison-only provider must not dispatch resume-create")
    }

    fn update(
        &self,
        _id: &ResourceId,
        _identifier: &AppliedIdentifier,
        _request: UpdateRequest,
        _attempt: UpdateAttempt,
    ) -> BoxFuture<'_, ProviderResult<UpdateOutcome>> {
        panic!("comparison-only provider must not dispatch update")
    }

    fn delete(&self, _attempt: DeleteAttempt) -> BoxFuture<'_, ProviderResult<()>> {
        panic!("comparison-only provider must not dispatch delete")
    }

    fn required_permissions(&self, _id: &ResourceId, _op: PlanOp) -> ProviderResult<Vec<String>> {
        panic!("comparison-only provider must not dispatch permission lookup")
    }
}

/// Build the comparison router used by tests. AWSCC declares no reference
/// forms and initialization reports scope unavailable,
/// so tests resolve the same pair through core's initialized-provider route.
#[doc(hidden)]
#[cfg(all(not(target_arch = "wasm32"), any(test, feature = "test-utils")))]
pub fn test_comparison_router() -> carina_core::provider::ProviderRouter {
    let mut router = carina_core::provider::ProviderRouter::new();
    router.add_provider(
        "awscc".to_string(),
        carina_core::test_utils::provider_text::initialized(Box::new(ComparisonOnlyProvider)),
    );
    router
}

/// Schema extension for the AWSCC provider.
///
/// Handles provider-local state normalization.
pub struct AwsccNormalizer;

impl ProviderNormalizer for AwsccNormalizer {
    // Desired-side enum canonicalization is owned by the host. Keeping
    // provider-side enum re-derivation here can re-namespace host-canonical
    // open-enum API values and leak DSL strings to AWS.
    fn normalize_desired<'a>(
        &'a self,
        _resources: &'a mut [ProviderResource],
    ) -> BoxFuture<'a, ProviderResult<()>> {
        Box::pin(async { Ok(()) })
    }

    fn normalize_state<'a>(
        &'a self,
        current_states: &'a mut StateTransformMap,
    ) -> BoxFuture<'a, ProviderResult<()>> {
        Box::pin(async move {
            crate::provider::normalize_state_string_dsl_transforms_impl(&mut *current_states);
            // Canonicalize `Union[String, list(String)]` typed values
            // (IAM-style `string_or_list_of_strings`) so AWS's silent
            // scalar normalization no longer leaks past the provider
            // boundary. See carina-rs/carina#2481, sub-issue 5.
            crate::provider::canonicalize_string_or_list_states_impl(&mut *current_states);
            Ok(())
        })
    }

    fn hydrate_read_state<'a>(
        &'a self,
        _current_states: &'a mut StateTransformMap,
        _saved_attrs: &'a SavedAttrs,
    ) -> BoxFuture<'a, ProviderResult<()>> {
        ready_noop()
    }
}

/// Factory for creating and configuring the AWSCC Provider
pub struct AwsccProviderFactory;

impl ProviderFactory for AwsccProviderFactory {
    fn name(&self) -> &str {
        "awscc"
    }

    fn display_name(&self) -> &str {
        "AWS Cloud Control provider"
    }

    fn validate_config(
        &self,
        attributes: &CanonicalProviderConfigAttributes,
        _inputs: &ProviderValidationInputs,
    ) -> ProviderResult<()> {
        // Cross-account guardrail: when `assume_role.role_arn` parses to
        // an account id that is not in `allowed_account_ids` (when that
        // list is configured), refuse the configuration. Avoids the
        // foot-gun of an assume-role silently landing in the wrong AWS
        // account (awscc#260).
        use crate::provider::assume_role::{check_cross_account, extract_assume_role};
        let assume_role = extract_assume_role(attributes.get("assume_role"))
            .map_err(ProviderError::invalid_input)?;
        if let Some(ar) = &assume_role {
            let allowed = extract_string_list_attr(attributes, "allowed_account_ids");
            check_cross_account(&ar.role_arn, &allowed).map_err(ProviderError::invalid_input)?;
        }
        Ok(())
    }

    fn create_provider(
        &self,
        session: &ProviderSession,
        _initialize_outcome: InitializeOutcomeMint,
    ) -> BoxFuture<'_, ProviderResult<ProviderInitialization>> {
        // `_binding` is intentionally unused: the AWS Cloud Control
        // factory does not cache instances, so each call already
        // produces an independent `AwsccProvider`. The host uses the
        // binding name as a cache key in `WasmProviderFactory`; for
        // in-process factories the constructed-fresh shape is enough.
        let config = session.configuration();
        let region =
            carina_core::utils::extract_region_from_attrs(config.attributes(), "ap-northeast-1");
        let cfg = extract_provider_config(config.attributes());
        #[cfg(not(target_arch = "wasm32"))]
        let diagnostics = carina_plugin_sdk::ProviderDiagnostics::from_session(session);
        #[cfg(target_arch = "wasm32")]
        let diagnostics = carina_plugin_sdk::ProviderDiagnostics::guest();
        Box::pin(async move {
            let provider = AwsccProvider::new_with_config(&region, &cfg, diagnostics).await;
            Ok(InitializeOutcome::unavailable().with_provider(Box::new(provider)))
        })
    }

    fn create_normalizer(
        &self,
        _session: &ProviderSession,
        _initialize_outcome: InitializeOutcomeMint,
    ) -> BoxFuture<'_, ProviderResult<Box<dyn ProviderNormalizer>>> {
        Box::pin(async { Ok(Box::new(AwsccNormalizer) as Box<dyn ProviderNormalizer>) })
    }

    fn schemas(&self) -> Vec<ValidatedResourceSchema> {
        schemas::all_schemas()
    }

    fn schema_witness(&self) -> ValidatedProviderSchemaWitness {
        schemas::provider_schema_witness()
    }

    fn identity_attributes(&self) -> Vec<&str> {
        vec!["region"]
    }

    fn config_completions(
        &self,
    ) -> std::collections::HashMap<String, Vec<carina_core::schema::CompletionValue>> {
        std::collections::HashMap::from([(
            "region".to_string(),
            crate::schemas::type_helpers::region_completions(),
        )])
    }

    // Enum aliases remain schema metadata consumed by the host. Protocol v6
    // gives the provider API spellings, so no provider-local reverse lookup
    // or string-keyed dispatch is needed.
}

/// Configuration declaration owned by the aggregate provider schema witness.
pub(crate) fn provider_config_schema() -> ValidatedConfigSchema {
    use carina_core::schema::AttributeType;

    // Configuration is public; WASM credentials use the typed AWS host import.
    ValidatedConfigSchema::builder()
        .attribute("region", crate::schemas::catalog::aws_region())
        .attribute(
            "allowed_account_ids",
            AttributeType::unordered_list(AttributeType::string()),
        )
        .attribute(
            "forbidden_account_ids",
            AttributeType::unordered_list(AttributeType::string()),
        )
        .attribute("assume_role", assume_role_attribute_type())
        .build()
        .expect("AWSCC provider config schema must pass admission")
}

// =============================================================================
// Provider Trait Implementation
// =============================================================================

/// Extract the account-guard policy from a provider's configuration
/// attributes. Treats unset / non-list / non-string-element values as
/// "absent", consistent with the schema declared in
/// `provider_config_schema` — the host enforces the declared
/// types before reaching the provider, so this is a defensive parse.
pub(crate) fn extract_provider_config(
    attributes: &ConfigurationAttributes<Value>,
) -> AwsccProviderConfig {
    // `assume_role` is parsed here without surfacing parse errors —
    // `validate_config` runs first on the host side and would have
    // rejected a malformed block before reaching this code path. Fall
    // back to `None` defensively if it somehow slips through.
    let assume_role =
        crate::provider::assume_role::extract_assume_role(attributes.get("assume_role"))
            .ok()
            .flatten();
    AwsccProviderConfig {
        allowed_account_ids: extract_string_list_attr(attributes, "allowed_account_ids"),
        forbidden_account_ids: extract_string_list_attr(attributes, "forbidden_account_ids"),
        assume_role,
    }
}

/// Schema for the provider-level `assume_role` block. Mirrors the
/// Terraform AWS provider's `assume_role` (MVP field set: `role_arn`,
/// `session_name`, `external_id`, `duration`). When present, the
/// provider chains an `sts:AssumeRole` call on top of base credentials
/// (host-supplied on wasm32, the default chain natively) (awscc#260).
fn assume_role_attribute_type() -> carina_core::schema::AttributeType {
    use carina_core::schema::{AttributeType, StructField};
    AttributeType::struct_(
        "AssumeRole".to_string(),
        vec![
            StructField::required("role_arn", AttributeType::string())
                .with_description("IAM role ARN to assume.")
                .build(),
            StructField::optional("session_name", AttributeType::string())
                .with_description("STS session name to associate with the assumed-role session.")
                .build(),
            StructField::optional("external_id", AttributeType::string())
                .with_description("External ID required by the trust policy of the assumed role.")
                .build(),
            StructField::optional("duration", AttributeType::duration())
                .with_description("Assumed-role session duration (e.g., 30min, 1h, 15s).")
                .build(),
        ],
    )
}

/// Extract a `list(string)` provider config attribute. Non-string
/// elements are dropped silently — the host enforces type before we
/// see the value here. Used by both `extract_provider_config` and the
/// cross-account guardrail in `validate_config`.
fn extract_string_list_attr(attributes: &ConfigurationAttributes<Value>, key: &str) -> Vec<String> {
    match attributes.get(key) {
        Some(Value::Concrete(ConcreteValue::List(items))) => items
            .iter()
            .filter_map(|v| match v {
                Value::Concrete(ConcreteValue::String(s)) => Some(s.expose_plaintext().to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

impl Provider for AwsccProvider {
    fn resolve_references<'a>(
        &'a self,
        requests: &'a [carina_core::references::ReferenceRequest],
    ) -> BoxFuture<
        'a,
        ProviderResult<
            Vec<
                Result<
                    carina_core::references::ReferenceOutcome,
                    carina_core::references::ReferenceError,
                >,
            >,
        >,
    > {
        Box::pin(async move {
            let scope = self
                .kms_client()
                .and_then(|client| client.instance_region().map(|region| (client, region)));
            Ok(match scope {
                Ok((client, region)) => {
                    crate::kms_reference::resolve_core_reference_batch(client, region, requests)
                        .await
                }
                Err(reason) => requests
                    .iter()
                    .map(|_| {
                        Err(carina_core::references::ReferenceError::InvalidReference(
                            reason.clone().for_provider("awscc").into(),
                        ))
                    })
                    .collect(),
            })
        })
    }

    fn name(&self) -> &str {
        "awscc"
    }

    fn required_permissions(&self, id: &ResourceId, op: PlanOp) -> ProviderResult<Vec<String>> {
        Ok(
            schemas::generated::required_permissions(&id.resource_type, op)
                .iter()
                .map(|permission| (*permission).to_string())
                .collect(),
        )
    }

    fn read(
        &self,
        id: &ResourceId,
        identifier: &AppliedIdentifier,
        _request: ReadRequest,
    ) -> BoxFuture<'_, ProviderResult<ReadOutcome>> {
        let id = id.clone();
        let identifier = identifier.clone();
        Box::pin(async move {
            self.read_resource(&id, &identifier)
                .await
                .map_err(Into::into)
        })
    }

    fn read_data_source(
        &self,
        resource: &ProviderReadyDataSource,
    ) -> BoxFuture<'_, ProviderResult<State>> {
        let id = resource.as_data_source().id.clone();
        Box::pin(async move { self.read_data_source_resource(&id).await })
    }

    fn create(
        &self,
        _id: &ResourceId,
        request: CreateRequest,
        attempt: CreateAttempt,
    ) -> BoxFuture<'_, Result<CreateOutcome, CreateFailure>> {
        Box::pin(async move {
            self.drive_native_create(request.resource().as_resource(), attempt)
                .await
        })
    }

    fn resume_create(
        &self,
        request: ResumeCreateRequest,
    ) -> BoxFuture<'_, Result<ResumeOutcome, ResumeFailure>> {
        Box::pin(async move { self.drive_native_resume(request).await })
    }

    fn update(
        &self,
        id: &ResourceId,
        identifier: &AppliedIdentifier,
        request: UpdateRequest,
        _attempt: UpdateAttempt,
    ) -> BoxFuture<'_, ProviderResult<UpdateOutcome>> {
        let id = id.clone();
        let identifier = identifier.clone();
        Box::pin(async move {
            self.update_resource(id, &identifier, request.from(), request.patch())
                .await
        })
    }

    fn delete(&self, attempt: DeleteAttempt) -> BoxFuture<'_, ProviderResult<()>> {
        Box::pin(async move {
            self.delete_resource(
                attempt.id(),
                attempt.identifier(),
                attempt.request().clone(),
            )
            .await
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use carina_core::parser::ProviderConfigValue;

    #[test]
    fn extract_provider_config_reads_both_lists() {
        let mut attrs: ConfigurationAttributes<Value> = ConfigurationAttributes::new();
        attrs.insert(
            "allowed_account_ids".to_string(),
            Value::Concrete(ConcreteValue::List(vec![
                Value::Concrete(ConcreteValue::String("111111111111".to_string().into())),
                Value::Concrete(ConcreteValue::String("222222222222".to_string().into())),
            ])),
        );
        attrs.insert(
            "forbidden_account_ids".to_string(),
            Value::Concrete(ConcreteValue::List(vec![Value::Concrete(
                ConcreteValue::String("999999999999".to_string().into()),
            )])),
        );

        let cfg = extract_provider_config(&attrs);
        assert_eq!(
            cfg.allowed_account_ids,
            vec!["111111111111".to_string(), "222222222222".to_string()]
        );
        assert_eq!(cfg.forbidden_account_ids, vec!["999999999999".to_string()]);
    }

    #[test]
    fn extract_provider_config_defaults_to_empty_when_unset() {
        let attrs: ConfigurationAttributes<Value> = ConfigurationAttributes::new();
        let cfg = extract_provider_config(&attrs);
        assert!(cfg.allowed_account_ids.is_empty());
        assert!(cfg.forbidden_account_ids.is_empty());
    }

    #[test]
    fn provider_config_schema_declares_account_id_lists() {
        let factory = AwsccProviderFactory;
        let witness = factory.schema_witness();
        let types = witness.config();
        assert!(matches!(
            types.parts().get("allowed_account_ids").map(|t| t
                .shape_ref_free()
                .expect("provider config types are Ref-free")),
            Some(carina_core::schema::Shape::List { .. })
        ));
        assert!(matches!(
            types.parts().get("forbidden_account_ids").map(|t| t
                .shape_ref_free()
                .expect("provider config types are Ref-free")),
            Some(carina_core::schema::Shape::List { .. })
        ));
    }

    #[test]
    fn provider_config_attributes_are_public() {
        let factory = AwsccProviderFactory;
        let witness = factory.schema_witness();
        let attributes = witness.config().parts();
        assert_eq!(
            attributes.keys().map(String::as_str).collect::<Vec<_>>(),
            [
                "allowed_account_ids",
                "assume_role",
                "forbidden_account_ids",
                "region"
            ]
        );
        for (name, attribute) in attributes {
            assert_eq!(
                attribute.secrecy(),
                carina_core::schema::ConfigSecrecy::Public,
                "AWSCC provider config attribute {name} must remain public"
            );
        }
        assert!(
            factory.credential_defaults().is_empty(),
            "AWSCC credentials must continue to use the typed AWS host import"
        );
    }

    #[test]
    fn provider_config_schema_declares_assume_role_struct() {
        // The host validates the assume_role block's shape against this
        // Struct declaration before calling `initialize`. If the
        // declaration disappears or its required field changes, the
        // host stops surfacing schema-level errors for malformed
        // assume_role blocks — this test prevents that regression
        // (awscc#260).
        let factory = AwsccProviderFactory;
        let witness = factory.schema_witness();
        let types = witness.config();
        let ty = types
            .parts()
            .get("assume_role")
            .expect("assume_role must be declared as a provider config attribute");
        match ty
            .shape_ref_free()
            .expect("provider config types are Ref-free")
        {
            carina_core::schema::Shape::Struct { name } => {
                assert_eq!(name, "AssumeRole");
                let fields = ty
                    .struct_fields_ref_free_with_budget(
                        &mut carina_core::schema::ShapeWalkBudget::new(16),
                    )
                    .expect("provider config types are Ref-free")
                    .expect("assume_role should expose struct fields");
                let role_arn = fields
                    .iter()
                    .find(|f| f.name() == "role_arn")
                    .expect("assume_role.role_arn must be declared");
                assert!(
                    role_arn.parts().declared_input_mode.is_required(),
                    "role_arn must be required"
                );
                for opt in ["session_name", "external_id", "duration"] {
                    let f = fields
                        .iter()
                        .find(|f| f.name() == opt)
                        .unwrap_or_else(|| panic!("assume_role.{opt} must be declared"));
                    assert!(
                        !f.parts().declared_input_mode.is_required(),
                        "assume_role.{opt} must be optional"
                    );
                }
            }
            other => panic!("assume_role must be a Struct, was {other:?}"),
        }
    }

    #[test]
    fn extract_region_reads_provider_ready_canonical_enum() {
        let factory = AwsccProviderFactory;
        let witness = factory.schema_witness();
        let config = witness.config();
        let region_type = config
            .rootless_type("region")
            .expect("region provider config type");
        let region = region_type
            .canonicalize_state(Value::Concrete(ConcreteValue::String("us-west-2".into())))
            .into_present()
            .expect("region enum fixture must remain present");
        assert!(matches!(
            &region,
            Value::Concrete(ConcreteValue::CanonicalEnum(value))
                if value.api_value() == "us-west-2"
        ));
        let attributes = IndexMap::from([("region".to_string(), region)]).into();

        assert_eq!(
            carina_core::utils::extract_region_from_attrs(&attributes, "ap-northeast-1"),
            "us-west-2"
        );
    }

    #[test]
    fn extract_region_keeps_string_literal() {
        let attributes = IndexMap::from([(
            "region".to_string(),
            Value::Concrete(ConcreteValue::String("awscc.Region.us_west_2".into())),
        )])
        .into();

        assert_eq!(
            carina_core::utils::extract_region_from_attrs(&attributes, "ap-northeast-1"),
            "awscc.Region.us_west_2"
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn provider_for_required_permissions_tests() -> AwsccProvider {
        use winterbaume_cloudcontrol::CloudControlService;
        use winterbaume_core::MockAws;

        let mock = MockAws::builder()
            .with_service(CloudControlService::new())
            .build();
        let config = mock.sdk_config("us-east-1").await;

        AwsccProvider::from_sdk_config(
            BoundedSdkConfig::for_test(config),
            &AwsccProviderConfig::default(),
        )
        .await
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn required_permissions_returns_cfn_handler_actions_for_known_resource() {
        let provider = provider_for_required_permissions_tests().await;
        let id = ResourceId::with_provider_identity(
            "awscc",
            "elasticloadbalancingv2.LoadBalancer",
            "test",
            None,
        );

        let permissions = Provider::required_permissions(&provider, &id, PlanOp::Create)
            .expect("permission lookup should succeed");

        assert!(!permissions.is_empty());
        assert!(
            permissions
                .iter()
                .any(|p| p == "elasticloadbalancing:CreateLoadBalancer"),
            "expected LoadBalancer create permissions to include \
             elasticloadbalancing:CreateLoadBalancer, got {permissions:?}"
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn required_permissions_returns_empty_vec_for_unknown_resource() {
        let provider = provider_for_required_permissions_tests().await;
        let id = ResourceId::with_provider_identity("awscc", "example.Unknown", "test", None);

        let permissions = Provider::required_permissions(&provider, &id, PlanOp::Create)
            .expect("permission lookup should succeed");

        assert!(permissions.is_empty());
    }

    fn list_of(items: &[&str]) -> Value {
        Value::Concrete(ConcreteValue::List(
            items
                .iter()
                .map(|s| Value::Concrete(ConcreteValue::String((*s).to_string().into())))
                .collect(),
        ))
    }

    fn map_of(items: &[(&str, Value)]) -> Value {
        let mut m = IndexMap::new();
        for (k, v) in items {
            m.insert((*k).to_string(), v.clone());
        }
        Value::Concrete(ConcreteValue::Map(m))
    }

    #[test]
    fn validate_config_accepts_assume_role_in_allowed_account() {
        let factory = AwsccProviderFactory;
        let mut attrs: ConfigurationAttributes<ProviderConfigValue> =
            ConfigurationAttributes::new();
        attrs.insert(
            "allowed_account_ids".to_string(),
            ProviderConfigValue::public(
                carina_core::resource::PublicValue::admit(list_of(&["412038850359"]))
                    .expect("public fixture value"),
            ),
        );
        attrs.insert(
            "assume_role".to_string(),
            ProviderConfigValue::public(
                carina_core::resource::PublicValue::admit(map_of(&[(
                    "role_arn",
                    Value::Concrete(ConcreteValue::String(
                        "arn:aws:iam::412038850359:role/delegation"
                            .to_string()
                            .into(),
                    )),
                )]))
                .expect("public fixture value"),
            ),
        );
        carina_core::executor::provider_ready::validate_and_canonicalize_provider_config(
            &factory,
            factory.name(),
            &attrs,
        )
        .expect("matching allowed_account_ids must validate");
    }

    #[test]
    fn validate_config_rejects_assume_role_outside_allowed_account() {
        let factory = AwsccProviderFactory;
        let mut attrs: ConfigurationAttributes<ProviderConfigValue> =
            ConfigurationAttributes::new();
        attrs.insert(
            "allowed_account_ids".to_string(),
            ProviderConfigValue::public(
                carina_core::resource::PublicValue::admit(list_of(&["111111111111"]))
                    .expect("public fixture value"),
            ),
        );
        attrs.insert(
            "assume_role".to_string(),
            ProviderConfigValue::public(
                carina_core::resource::PublicValue::admit(map_of(&[(
                    "role_arn",
                    Value::Concrete(ConcreteValue::String(
                        "arn:aws:iam::412038850359:role/delegation"
                            .to_string()
                            .into(),
                    )),
                )]))
                .expect("public fixture value"),
            ),
        );
        let err = carina_core::executor::provider_ready::validate_and_canonicalize_provider_config(
            &factory,
            factory.name(),
            &attrs,
        )
        .expect_err("cross-account role outside allowed_account_ids must fail")
        .to_string();
        assert!(err.contains("412038850359"), "must name target: {err}");
        assert!(err.contains("111111111111"), "must name allow list: {err}");
    }

    #[test]
    fn validate_config_no_assume_role_is_noop() {
        let factory = AwsccProviderFactory;
        let mut attrs: ConfigurationAttributes<ProviderConfigValue> =
            ConfigurationAttributes::new();
        attrs.insert(
            "allowed_account_ids".to_string(),
            ProviderConfigValue::public(
                carina_core::resource::PublicValue::admit(list_of(&["412038850359"]))
                    .expect("public fixture value"),
            ),
        );
        carina_core::executor::provider_ready::validate_and_canonicalize_provider_config(
            &factory,
            factory.name(),
            &attrs,
        )
        .expect("validate_config without assume_role must be a no-op");
    }

    #[test]
    fn extract_provider_config_reads_assume_role() {
        let mut attrs: ConfigurationAttributes<Value> = ConfigurationAttributes::new();
        attrs.insert(
            "assume_role".to_string(),
            map_of(&[
                (
                    "role_arn",
                    Value::Concrete(ConcreteValue::String(
                        "arn:aws:iam::412038850359:role/delegation"
                            .to_string()
                            .into(),
                    )),
                ),
                (
                    "session_name",
                    Value::Concrete(ConcreteValue::String("carina".to_string().into())),
                ),
                (
                    "duration",
                    Value::Concrete(ConcreteValue::Duration(std::time::Duration::from_secs(
                        1800,
                    ))),
                ),
            ]),
        );
        let cfg = extract_provider_config(&attrs);
        let ar = cfg.assume_role.expect("assume_role must be parsed");
        assert_eq!(ar.role_arn, "arn:aws:iam::412038850359:role/delegation");
        assert_eq!(ar.session_name.as_deref(), Some("carina"));
        assert_eq!(ar.duration, Some(std::time::Duration::from_secs(1800)));
    }

    /// carina#3093 acceptance: the *generated* CloudFront Distribution
    /// schema must type every `allowed_methods` / `cached_methods`
    /// (nested under `distribution_config.{default_cache_behavior,
    /// cache_behaviors[]}`) as an **unordered** list. With
    /// `ordered: false`, carina-core's `type_aware_equal` compares
    /// these as multisets, so a provider-read order differing from the
    /// DSL-authored order is no longer a never-converging phantom diff.
    /// Walking the real schema (not just asserting the override kind)
    /// is the apply-path-faithful check — it proves the override
    /// actually reached the emitted `AttributeType`.
    #[test]
    fn cloudfront_distribution_methods_are_unordered_lists() {
        use carina_core::schema::{CompiledAttributeType, RawShape};

        let factory = AwsccProviderFactory;
        let schema = factory
            .schemas()
            .into_iter()
            .find(|schema| schema.parts().resource_type == "cloudfront.Distribution")
            .expect("cloudfront.Distribution schema must be present");

        // Recursively collect the `ordered` flag of every List whose
        // owning struct field is named allowed_methods/cached_methods.
        // carina#3340: this walker resolves `AttributeType::Ref` against
        // `schema.defs` so cycle-broken / shared struct subtrees stay
        // reachable. carina#3349 + #3352: use `raw_shape()` (the
        // Ref-preserving projection) so we can short-circuit on the
        // second visit; `shape(defs)` would auto-resolve and infinite-loop
        // on a self-referential `Ref("X") -> Struct { ..Ref("X").. }`.
        fn collect(
            at: &CompiledAttributeType,
            field: Option<&str>,
            defs: &std::collections::BTreeMap<String, CompiledAttributeType>,
            seen: &mut std::collections::HashSet<String>,
            out: &mut Vec<(String, bool)>,
        ) {
            match at.raw_shape() {
                RawShape::Ref(name) => {
                    if seen.insert(name.to_string())
                        && let Some(target) = defs.get(name)
                    {
                        collect(target, field, defs, seen, out);
                    }
                }
                RawShape::List {
                    element_type: inner,
                    ordered,
                    ..
                } => {
                    if matches!(field, Some("allowed_methods" | "cached_methods")) {
                        out.push((field.unwrap().to_string(), ordered));
                    }
                    collect(inner, None, defs, seen, out);
                }
                RawShape::Struct { fields, .. } => {
                    for f in fields {
                        collect(f.field_type(), Some(f.name()), defs, seen, out);
                    }
                }
                RawShape::Map { value, .. } => collect(value, None, defs, seen, out),
                _ => {}
            }
        }

        let mut found = Vec::new();
        for attr in schema.parts().attributes.values() {
            let mut seen = std::collections::HashSet::new();
            collect(
                attr.attr_type(),
                None,
                schema.parts().defs,
                &mut seen,
                &mut found,
            );
        }

        assert!(
            !found.is_empty(),
            "expected to find allowed_methods/cached_methods list fields in the schema"
        );
        for (name, ordered) in &found {
            assert!(
                !ordered,
                "carina#3093: `{name}` must be an unordered_list \
                 (ordered=false); got ordered={ordered}"
            );
        }
        // Sanity: both field names are actually present (default +
        // per-behavior cache configs each carry both).
        assert!(found.iter().any(|(n, _)| n == "allowed_methods"));
        assert!(found.iter().any(|(n, _)| n == "cached_methods"));
    }
}
