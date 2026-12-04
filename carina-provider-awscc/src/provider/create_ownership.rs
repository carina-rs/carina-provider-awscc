//! Evidence required before a failed or outcome-unknown create may enter state.

use carina_aws_types::sdk::cloudcontrol::types::{
    HandlerErrorCode, OperationStatus, ProgressEvent,
};
use carina_core::provider::{AppliedIdentifier, Observation, ProviderError, ReadOutcome};
use carina_core::provider_text::{ProviderText, Retryability};
use carina_core::resource::{AbsoluteBindingAddress, NoPlaceholder, Resource};

use super::AwsccProvider;
use super::cloudcontrol::{
    CcCreateSend, CreateSendEvidence, NotIssuedCreate, PriorSendWitness, TerminallyFailedCreate,
};
use super::error_helpers::{CloudControlOperationFailure, CreateOwnershipConflict};
use super::operations::{
    canonicalize_identifier, cloudcontrol_create_failure, create_max_attempts, create_retry_delay,
    handler_failure_retryable,
};
use super::read_back::{ReadBackCompletion, ReadBackContinuation};
use crate::schemas::config::{AwsccSchemaConfig, IdentifierOrigin};

/// An identifier the provider is allowed to record after a failed create.
/// Constructors require a successful status/read-back or an ownership witness.
/// There is deliberately no conversion from a bare `AppliedIdentifier`.
///
/// ```compile_fail
/// use carina_core::provider::AppliedIdentifier;
/// use carina_provider_awscc::provider::RecordableCreateIdentifier;
/// let raw = AppliedIdentifier::new("echoed-name").unwrap();
/// let owned: RecordableCreateIdentifier = raw.into();
/// ```
#[derive(Debug)]
pub struct RecordableCreateIdentifier(AppliedIdentifier);

impl RecordableCreateIdentifier {
    pub fn into_applied(self) -> AppliedIdentifier {
        self.0
    }

    pub(crate) fn identifier(&self) -> &AppliedIdentifier {
        &self.0
    }

    pub(crate) fn after_success(_: CreateSucceeded, identifier: AppliedIdentifier) -> Self {
        Self(identifier)
    }

    pub(crate) fn after_read_back(continuation: &ReadBackContinuation) -> Self {
        Self(continuation.identifier().clone())
    }

    pub(super) fn after_completion(self, completion: &ReadBackCompletion) -> Self {
        // A complete read may canonicalize the identifier. Preserve the existing
        // recording authority when adopting that read's canonical identifier.
        match completion {
            ReadBackCompletion::Success { identifier, .. } => Self(identifier.clone()),
            ReadBackCompletion::Partial { .. } | ReadBackCompletion::Failed { .. } => self,
        }
    }

    fn witnessed(identifier: AppliedIdentifier, _: OwnershipEvidence) -> Self {
        Self(identifier)
    }
}

/// Capability minted only by an actual SUCCESS progress event.
#[derive(Debug)]
pub(crate) struct CreateSucceeded(());

impl CreateSucceeded {
    pub(crate) fn from_progress(event: &ProgressEvent) -> Option<Self> {
        matches!(event.operation_status(), Some(OperationStatus::Success)).then_some(Self(()))
    }
}

#[derive(Debug)]
enum OwnershipEvidence {
    ServiceIssued,
    ReadAbsent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OwnershipPlan {
    ServiceIssued,
    PreRead,
    None,
}

fn ownership_plan(config: &AwsccSchemaConfig, present: impl Fn(&str) -> bool) -> OwnershipPlan {
    if config
        .primary_identifier
        .iter()
        .any(|attr| match attr.origin {
            IdentifierOrigin::ServiceIssued => true,
            IdentifierOrigin::Request => !present(attr.dsl_name),
            IdentifierOrigin::RequestDerived => false,
        })
    {
        OwnershipPlan::ServiceIssued
    } else if !config.primary_identifier.is_empty()
        && config
            .primary_identifier
            .iter()
            .all(|attr| attr.origin == IdentifierOrigin::Request && present(attr.dsl_name))
    {
        OwnershipPlan::PreRead
    } else {
        OwnershipPlan::None
    }
}

pub(crate) fn has_service_issued_identifier(
    config: &AwsccSchemaConfig,
    resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
) -> bool {
    ownership_plan(config, |name| resource.get_attr(name).is_some()) == OwnershipPlan::ServiceIssued
}

fn evidence_for(
    config: &AwsccSchemaConfig,
    resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
    sent: &CreateSendEvidence,
    identifier: &AppliedIdentifier,
) -> Option<OwnershipEvidence> {
    if has_service_issued_identifier(config, resource) {
        Some(OwnershipEvidence::ServiceIssued)
    } else if sent.matches(identifier) {
        Some(OwnershipEvidence::ReadAbsent)
    } else {
        None
    }
}

#[derive(Debug)]
struct FailureDetails {
    status: OperationStatus,
    code: Option<HandlerErrorCode>,
    message: String,
}

#[derive(Debug)]
enum FailureClass {
    // Keep only the identifier for remediation, never a request token or witness.
    PreExisting {
        identifier: Option<AppliedIdentifier>,
    },
    Other {
        failure: TerminallyFailedCreate,
        policy: FailureReadPolicy,
    },
}

#[derive(Debug)]
pub(crate) struct ClassifiedCreateFailure {
    class: FailureClass,
    details: FailureDetails,
}

impl ClassifiedCreateFailure {
    pub(crate) fn classify(
        failure: TerminallyFailedCreate,
        code: Option<HandlerErrorCode>,
        message: String,
    ) -> Self {
        let details = FailureDetails {
            status: failure.status().clone(),
            code,
            message,
        };
        // Measured with carina 0.15.0 / carina-provider-awscc 0.11.1,
        // ap-northeast-1, 2026-12-03, create -> FAILED and GetResource:
        // IAM Role with an existing RoleName: AlreadyExists, echoed RoleName;
        // S3 Bucket owned by another account: AlreadyExists, echoed BucketName,
        // and GetResource SUCCEEDED returning the other account's bucket.
        // Therefore neither an issued handle nor a read proves ownership.
        // CANCEL_COMPLETE was not measured on AWS; its uncertain classification
        // follows the handler contract. The branches below distinguish the
        // measured codes from the remaining, unmeasured contract decisions.
        let class = if details
            .code
            .as_ref()
            .is_some_and(|code| code.as_str() == "AlreadyExists")
        {
            FailureClass::PreExisting {
                identifier: failure
                    .identifier()
                    .or_else(|| failure.send_evidence().absent_identifier())
                    .and_then(|id| AppliedIdentifier::new(id).ok()),
            }
        } else if matches!(details.status, OperationStatus::CancelComplete) {
            FailureClass::Other {
                failure,
                policy: FailureReadPolicy::Uncertain,
            }
        } else {
            match details.code.as_ref().map(HandlerErrorCode::as_str) {
                // Measured with the same versions, region and date above:
                // IAM Role invalid principal -> InvalidRequest, echoed name,
                // GetResource not found; IAM RolePolicy missing role -> NotFound,
                // policy|role, not found; Route53 HostedZone reserved name ->
                // InvalidRequest without Identifier. Remaining B codes follow
                // the handler contract and were not measured on AWS.
                Some(
                    "InvalidRequest"
                    | "NotFound"
                    | "AccessDenied"
                    | "InvalidCredentials"
                    | "ServiceLimitExceeded"
                    | "ResourceConflict"
                    | "NotUpdatable"
                    | "UnauthorizedTaggingOperation",
                ) => FailureClass::Other {
                    failure,
                    policy: FailureReadPolicy::Refused,
                },
                // Same measurement: EC2 SubnetRouteTableAssociation conflict ->
                // GeneralServiceException without Identifier. The remaining C
                // codes and future/absent codes are contract/policy decisions,
                // not measured on AWS.
                _ => FailureClass::Other {
                    failure,
                    policy: FailureReadPolicy::Uncertain,
                },
            }
        };
        Self { class, details }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum FailureReadPolicy {
    Refused,
    Uncertain,
}

/// Keep SDK failures typed until the ownership verdict is known, so the
/// remediation can wrap the original SDK cause without flattening its text.
pub(crate) struct DeferredCreateError(
    Box<dyn FnOnce(Option<CreateOwnershipConflict>) -> ProviderError + Send + Sync>,
);

impl std::fmt::Debug for DeferredCreateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DeferredCreateError")
    }
}

impl DeferredCreateError {
    pub(crate) fn new(
        build: impl FnOnce(Option<CreateOwnershipConflict>) -> ProviderError + Send + Sync + 'static,
    ) -> Self {
        Self(Box::new(build))
    }

    pub(crate) fn provider(error: ProviderError) -> Self {
        Self::new(move |conflict| match conflict {
            None => error,
            Some(conflict) => {
                let remediation = CloudControlOperationFailure::CreateNotOwned {
                    status_message: "Cloud Control create outcome could not be confirmed".into(),
                    conflict,
                };
                ProviderError::api_error_caused_by(
                    ProviderText::new(remediation.to_string()),
                    error,
                )
                .with_operation("cloudcontrol.CreateResource")
            }
        })
    }

    pub(crate) fn into_error(self) -> ProviderError {
        (self.0)(None)
    }

    pub(crate) fn for_resource(self, id: carina_core::resource::ResourceId) -> Self {
        Self::new(move |conflict| (self.0)(conflict).for_resource(id))
    }

    fn finish(self, recorded: bool, conflict: Option<CreateOwnershipConflict>) -> ProviderError {
        let has_conflict = conflict.is_some();
        let error = (self.0)(conflict);
        if recorded || has_conflict {
            error.with_retryability(Retryability::Unclassified)
        } else {
            error
        }
    }
}

enum FailureError {
    Terminal(FailureDetails),
    Other(DeferredCreateError),
}

impl FailureError {
    fn finish(
        self,
        id: &carina_core::resource::ResourceId,
        recorded: bool,
        conflict: Option<CreateOwnershipConflict>,
    ) -> ProviderError {
        match self {
            Self::Terminal(details) => cloudcontrol_create_failure(
                id,
                &details.status,
                details.code.as_ref(),
                &details.message,
                recorded,
                conflict,
            ),
            Self::Other(error) => error.finish(recorded, conflict).for_resource(id.clone()),
        }
    }
}

struct FailureObservation<'a> {
    identifier: AppliedIdentifier,
    sent: &'a CreateSendEvidence,
    error: FailureError,
}

#[derive(Clone, Copy)]
enum CreateExistence {
    Found,
    NotFound,
    Unknown,
}

impl From<&Observation> for CreateExistence {
    fn from(observation: &Observation) -> Self {
        match observation {
            Observation::Read(ReadOutcome::Found { .. }) => Self::Found,
            Observation::Read(ReadOutcome::NotFound { .. }) => Self::NotFound,
            Observation::ReadFailed(_) => Self::Unknown,
        }
    }
}

pub(crate) enum CreateOwnershipDecision {
    NoResource(ProviderError),
    Record {
        identifier: RecordableCreateIdentifier,
        error: ProviderError,
    },
}

pub(crate) enum FailedCreateDecision {
    NoResource(ProviderError),
    Record {
        identifier: RecordableCreateIdentifier,
        observation: Observation,
        error: ProviderError,
    },
    Retry {
        token: NotIssuedCreate,
        poll_after_secs: u32,
    },
}

pub(crate) enum UnknownCreateDecision {
    NoResource(ProviderError),
    Record {
        identifier: RecordableCreateIdentifier,
        read: ReadOutcome,
    },
    Pending,
}

pub(super) enum CreatePreRead {
    Absent(AppliedIdentifier),
    Found {
        identifier: AppliedIdentifier,
        read: ReadOutcome,
    },
    Unavailable,
}

pub(super) fn record_prior_send_found(
    resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
    prior: &PriorSendWitness,
    identifier: AppliedIdentifier,
    read: ReadOutcome,
) -> Option<CcCreateSend> {
    (prior.matches(&identifier) && matches!(read, ReadOutcome::Found { .. })).then(|| CcCreateSend::Record {
        identifier: RecordableCreateIdentifier::witnessed(identifier, OwnershipEvidence::ReadAbsent),
        observation: Observation::Read(read),
        error: ProviderError::api_error(format!(
            "An earlier attempt of this create failed, but the resource now exists and was absent before that attempt. Earlier failure: {}",
            prior.status_message()
        ))
        .with_operation("cloudcontrol.CreateResource")
        .for_resource(resource.id.clone()),
    })
}

impl AwsccProvider {
    pub(super) async fn pre_read_create(
        &self,
        config: &AwsccSchemaConfig,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
    ) -> CreatePreRead {
        if ownership_plan(config, |name| resource.get_attr(name).is_some())
            != OwnershipPlan::PreRead
        {
            return CreatePreRead::Unavailable;
        }
        let attributes = resource
            .attributes
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let Some(identifier) = canonicalize_identifier(config, &resource.id, &attributes)
            .ok()
            .flatten()
        else {
            return CreatePreRead::Unavailable;
        };
        self.read_create_identifier_once(resource, config, identifier)
            .await
    }

    async fn read_create_identifier_once(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        identifier: AppliedIdentifier,
    ) -> CreatePreRead {
        // Ownership policy: one best-effort send, and only an explicit resource
        // absence can mint W2. A malformed success or a missing handler does not
        // prove that the identifier was absent. This is not an AWS measurement.
        let client = self.cloudcontrol_client.inner();
        let config_override = client
            .config()
            .to_builder()
            .retry_config(aws_smithy_types::retry::RetryConfig::standard().with_max_attempts(1));
        let result = client
            .get_resource()
            .type_name(config.aws_type_name)
            .identifier(identifier.as_str())
            .customize()
            .config_override(config_override)
            .send()
            .await;
        match result {
            Err(error)
                if error
                    .as_service_error()
                    .is_some_and(|error| error.is_resource_not_found_exception()) =>
            {
                CreatePreRead::Absent(identifier)
            }
            Ok(response) => {
                let props = response
                    .resource_description()
                    .and_then(|description| description.properties())
                    .and_then(|properties| {
                        serde_json::from_str::<serde_json::Value>(properties).ok()
                    })
                    .filter(serde_json::Value::is_object);
                let Some(props) = props else {
                    return CreatePreRead::Unavailable;
                };
                match self
                    .read_resource_properties(&resource.id, &identifier, config, &props)
                    .await
                {
                    Ok(read @ ReadOutcome::Found { .. }) => {
                        CreatePreRead::Found { identifier, read }
                    }
                    Ok(_) | Err(_) => CreatePreRead::Unavailable,
                }
            }
            Err(_) => CreatePreRead::Unavailable,
        }
    }

    pub(crate) async fn decide_failed_create(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        classified: ClassifiedCreateFailure,
        fallback: Option<AppliedIdentifier>,
    ) -> FailedCreateDecision {
        let ClassifiedCreateFailure { class, details } = classified;
        let (failure, policy) =
            match class {
                FailureClass::PreExisting { identifier } => {
                    let conflict = identifier.or(fallback).map(|identifier| {
                        CreateOwnershipConflict::AlreadyExists {
                            identifier: identifier.as_str().to_string(),
                        }
                    });
                    return FailedCreateDecision::NoResource(
                        FailureError::Terminal(details).finish(&resource.id, false, conflict),
                    );
                }
                FailureClass::Other { failure, policy } => (failure, policy),
            };
        let identifier = failure
            .identifier()
            .and_then(|id| AppliedIdentifier::new(id).ok())
            .or(fallback);
        if let Some(identifier) = identifier {
            let observation = self.observe_create_resource(resource, &identifier).await;
            let absent = matches!(observation, Observation::Read(ReadOutcome::NotFound { .. }));
            let record = match policy {
                FailureReadPolicy::Refused => !absent,
                FailureReadPolicy::Uncertain => true,
            };
            return match self.decide_create_ownership(
                resource,
                config,
                FailureObservation {
                    identifier,
                    sent: failure.send_evidence(),
                    error: FailureError::Terminal(details),
                },
                CreateExistence::from(&observation),
                record,
            ) {
                CreateOwnershipDecision::NoResource(error) => {
                    FailedCreateDecision::NoResource(error)
                }
                CreateOwnershipDecision::Record { identifier, error } => {
                    FailedCreateDecision::Record {
                        identifier,
                        observation,
                        error,
                    }
                }
            };
        }
        if matches!(details.status, OperationStatus::Failed)
            && handler_failure_retryable(&details.message)
            && failure.attempt() < create_max_attempts(config)
        {
            let delay = create_retry_delay(failure.attempt());
            FailedCreateDecision::Retry {
                token: failure.retry_after_terminal_failure(details.code.as_ref(), details.message),
                poll_after_secs: delay,
            }
        } else {
            // A terminal event can omit its identifier even after creating the
            // resource. Only this failed token's W2 may supply the missing ID,
            // and only a found read authorizes recording on this path.
            if let Some(identifier) = failure
                .send_evidence()
                .absent_identifier()
                .and_then(|id| AppliedIdentifier::new(id).ok())
                && let CreatePreRead::Found { identifier, read } = self
                    .read_create_identifier_once(resource, config, identifier)
                    .await
            {
                return FailedCreateDecision::Record {
                    identifier: RecordableCreateIdentifier::witnessed(
                        identifier,
                        OwnershipEvidence::ReadAbsent,
                    ),
                    observation: Observation::Read(read),
                    error: FailureError::Terminal(details).finish(&resource.id, true, None),
                };
            }
            FailedCreateDecision::NoResource(FailureError::Terminal(details).finish(
                &resource.id,
                false,
                None,
            ))
        }
    }

    pub(crate) async fn decide_unknown_create(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        identifier: AppliedIdentifier,
        sent: &CreateSendEvidence,
        error: DeferredCreateError,
    ) -> UnknownCreateDecision {
        let read = match self.read_resource(&resource.id, &identifier).await {
            Ok(read) => read,
            Err(_) => return UnknownCreateDecision::Pending,
        };
        let found = matches!(read, ReadOutcome::Found { .. });
        match self.decide_create_ownership(
            resource,
            config,
            FailureObservation {
                identifier,
                sent,
                error: FailureError::Other(error),
            },
            if found {
                CreateExistence::Found
            } else {
                CreateExistence::NotFound
            },
            found,
        ) {
            CreateOwnershipDecision::NoResource(error) => UnknownCreateDecision::NoResource(error),
            CreateOwnershipDecision::Record { identifier, .. } => {
                UnknownCreateDecision::Record { identifier, read }
            }
        }
    }

    pub(crate) async fn decide_issued_send_failure(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        identifier: AppliedIdentifier,
        sent: &CreateSendEvidence,
        error: DeferredCreateError,
    ) -> (CreateOwnershipDecision, Observation) {
        let observation = self.observe_create_resource(resource, &identifier).await;
        let decision = self.decide_create_ownership(
            resource,
            config,
            FailureObservation {
                identifier,
                sent,
                error: FailureError::Other(error),
            },
            CreateExistence::from(&observation),
            true,
        );
        (decision, observation)
    }

    async fn observe_create_resource(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        identifier: &AppliedIdentifier,
    ) -> Observation {
        match self.read_resource(&resource.id, identifier).await {
            Ok(read) => Observation::Read(read),
            Err(read_error) => Observation::ReadFailed(read_error.into_error()),
        }
    }

    /// The single ownership decision used by terminal failures, expired
    /// tokens and issued send failures, for both poll and resume adapters.
    fn decide_create_ownership(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        failure: FailureObservation<'_>,
        existence: CreateExistence,
        record: bool,
    ) -> CreateOwnershipDecision {
        let FailureObservation {
            identifier,
            sent,
            error,
        } = failure;
        let evidence = evidence_for(config, resource, sent, &identifier);
        let unowned = evidence.is_none();
        match evidence {
            Some(evidence) if record => CreateOwnershipDecision::Record {
                error: error.finish(&resource.id, true, None),
                identifier: RecordableCreateIdentifier::witnessed(identifier, evidence),
            },
            _ => {
                let conflict = if unowned {
                    match existence {
                        CreateExistence::Found => {
                            Some(CreateOwnershipConflict::new(identifier.as_str()))
                        }
                        CreateExistence::Unknown => {
                            Some(CreateOwnershipConflict::ExistenceUnknown {
                                identifier: identifier.as_str().to_string(),
                            })
                        }
                        CreateExistence::NotFound => None,
                    }
                } else {
                    None
                };
                let error = error.finish(&resource.id, false, conflict);
                // Do not let an automatic retry hide a known, unowned identifier.
                let error = if unowned {
                    error.with_retryability(Retryability::Unclassified)
                } else {
                    error
                };
                CreateOwnershipDecision::NoResource(error)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deferred_ownership_conflict_is_never_retryable() {
        use carina_core::test_utils::provider_text::BindProviderText as _;
        for recorded in [false, true] {
            for conflict in [
                None,
                Some(CreateOwnershipConflict::new("existing-role")),
                Some(CreateOwnershipConflict::ExistenceUnknown {
                    identifier: "existing-role".into(),
                }),
                Some(CreateOwnershipConflict::AlreadyExists {
                    identifier: "existing-role".into(),
                }),
            ] {
                let has_conflict = conflict.is_some();
                let error = DeferredCreateError::new(|conflict| {
                    ProviderError::api_error(format!("deferred conflict: {conflict:?}"))
                        .with_retryability(Retryability::Transient)
                })
                .finish(recorded, conflict)
                .into_host_for_test();
                assert_eq!(error.is_transient(), !recorded && !has_conflict);
                assert_eq!(
                    error.retryability(),
                    if recorded || has_conflict {
                        Retryability::Unclassified
                    } else {
                        Retryability::Transient
                    }
                );
                if has_conflict {
                    assert!(error.to_string().contains("existing-role"));
                }
            }
        }
    }

    #[test]
    fn named_type_ownership_plans_follow_identifier_origins_and_desired_attributes() {
        for (name, present, expected) in [
            ("ec2.Vpc", vec![], OwnershipPlan::ServiceIssued),
            (
                "ec2.SubnetRouteTableAssociation",
                vec!["route_table_id", "subnet_id"],
                OwnershipPlan::None,
            ),
            (
                "ec2.VpcPeeringConnection",
                vec!["vpc_id", "peer_vpc_id"],
                OwnershipPlan::None,
            ),
            (
                "elasticloadbalancingv2.LoadBalancer",
                vec!["name"],
                OwnershipPlan::None,
            ),
            (
                "elasticloadbalancingv2.LoadBalancer",
                vec![],
                OwnershipPlan::None,
            ),
            (
                "elasticloadbalancingv2.TargetGroup",
                vec!["name"],
                OwnershipPlan::None,
            ),
            (
                "elasticloadbalancingv2.TargetGroup",
                vec![],
                OwnershipPlan::None,
            ),
            (
                "elasticloadbalancingv2.Listener",
                vec!["load_balancer_arn", "port", "protocol"],
                OwnershipPlan::None,
            ),
            (
                "sns.Subscription",
                vec!["topic_arn", "protocol", "endpoint"],
                OwnershipPlan::None,
            ),
            (
                "cloudfront.OriginAccessControl",
                vec!["origin_access_control_config"],
                OwnershipPlan::None,
            ),
            (
                "cloudfront.ResponseHeadersPolicy",
                vec!["response_headers_policy_config"],
                OwnershipPlan::None,
            ),
            ("iam.Role", vec!["role_name"], OwnershipPlan::PreRead),
            ("iam.Role", vec![], OwnershipPlan::ServiceIssued),
            (
                "iam.RolePolicy",
                vec!["policy_name", "role_name"],
                OwnershipPlan::PreRead,
            ),
            ("sns.Topic", vec!["topic_name"], OwnershipPlan::None),
            ("sns.Topic", vec![], OwnershipPlan::None),
            (
                "ec2.Route",
                vec!["route_table_id", "destination_cidr_block"],
                OwnershipPlan::None,
            ),
            (
                "ec2.VpcGatewayAttachment",
                vec!["vpc_id", "internet_gateway_id"],
                OwnershipPlan::None,
            ),
            (
                "sso.PermissionSet",
                vec!["instance_arn", "name"],
                OwnershipPlan::None,
            ),
            ("budgets.Budget", vec![], OwnershipPlan::None),
            ("ec2.SecurityGroup", vec!["group_name"], OwnershipPlan::None),
            (
                "ec2.SecurityGroupIngress",
                vec!["group_id", "ip_protocol", "cidr_ip"],
                OwnershipPlan::None,
            ),
            (
                "ec2.SecurityGroupEgress",
                vec!["group_id", "ip_protocol", "cidr_ip"],
                OwnershipPlan::None,
            ),
        ] {
            let config = crate::schemas::generated::get_config_by_type(name).unwrap();
            assert_eq!(
                ownership_plan(config, |attr| present.contains(&attr)),
                expected,
                "{name}"
            );
        }
    }
}
