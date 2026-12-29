//! Evidence required before a failed or outcome-unknown create may enter state.

use carina_aws_types::sdk::cloudcontrol::types::{
    HandlerErrorCode, OperationStatus, ProgressEvent,
};
use carina_core::provider::{AppliedIdentifier, Observation, ProviderError, ReadOutcome};
use carina_core::provider_text::{ProviderText, Retryability};
use carina_core::resource::{AbsoluteBindingAddress, NoPlaceholder, Resource};

use super::AwsccProvider;
use super::cloudcontrol::{NotAppliedCreate, NotIssuedCreate, TerminallyFailedCreate};
use super::error_helpers::{CloudControlOperationFailure, CreateOwnershipConflict};
use super::operations::{
    CcPollAttempt, cloudcontrol_create_failure, create_max_attempts, create_retry_delay,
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
}

fn evidence_for(config: &AwsccSchemaConfig) -> Option<OwnershipEvidence> {
    config
        .primary_identifier
        .iter()
        .any(|attr| attr.origin == IdentifierOrigin::ServiceIssued)
        .then_some(OwnershipEvidence::ServiceIssued)
}

#[derive(Debug)]
struct FailureDetails {
    status: OperationStatus,
    code: Option<HandlerErrorCode>,
    message: String,
}

#[derive(Debug)]
enum FailureClass {
    PreExisting {
        failure: TerminallyFailedCreate,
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
    #[expect(
        clippy::result_large_err,
        reason = "Return the terminal proof intact for the ownership decision."
    )]
    pub(crate) fn retry_without_identifier(
        self,
        config: &AwsccSchemaConfig,
        attempt: &impl CcPollAttempt,
    ) -> Result<(NotIssuedCreate, u32), Self> {
        let Self { class, details } = self;
        match class {
            FailureClass::Other { failure, policy }
                if matches!(failure.status(), OperationStatus::Failed)
                    && failure
                        .identifier()
                        .is_none_or(|id| AppliedIdentifier::new(id).is_err())
                    && handler_failure_retryable(&details.message) =>
            {
                match failure.retry_after_terminal_failure(create_max_attempts(config), attempt) {
                    Ok((create, failed_attempt)) => {
                        Ok((create, create_retry_delay(failed_attempt)))
                    }
                    Err(failure) => Err(Self {
                        class: FailureClass::Other { failure, policy },
                        details,
                    }),
                }
            }
            class => Err(Self { class, details }),
        }
    }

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
            FailureClass::PreExisting { failure }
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

struct FailureObservation {
    identifier: AppliedIdentifier,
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
    NoResource(NotAppliedCreate),
    Record {
        identifier: RecordableCreateIdentifier,
        observation: Observation,
        error: ProviderError,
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

impl AwsccProvider {
    pub(crate) async fn decide_failed_create(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        classified: ClassifiedCreateFailure,
        fallback: Option<AppliedIdentifier>,
    ) -> FailedCreateDecision {
        let ClassifiedCreateFailure { class, details } = classified;
        let (failure, policy) = match class {
            FailureClass::PreExisting { failure } => {
                // AWS::EC2::Subnet create, measured with carina 0.15.0 / awscc
                // 0.11.1 in ap-northeast-1, 2026-12-03: FAILED/AlreadyExists,
                // no Identifier, "The CIDR '10.0.1.0/25' conflicts with another
                // subnet". No resource matched the request's identity, so
                // removal/import advice requires an event or issued identifier.
                let conflict = failure
                    .identifier()
                    .and_then(|id| AppliedIdentifier::new(id).ok())
                    .or(fallback)
                    .map(|identifier| CreateOwnershipConflict::AlreadyExists {
                        identifier: identifier.as_str().to_string(),
                    });
                let error = FailureError::Terminal(details).finish(&resource.id, false, conflict);
                return FailedCreateDecision::NoResource(failure.into_not_applied(error));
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
                    error: FailureError::Terminal(details),
                },
                CreateExistence::from(&observation),
                record,
            ) {
                CreateOwnershipDecision::NoResource(error) => {
                    FailedCreateDecision::NoResource(failure.into_not_applied(error))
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
        let error = FailureError::Terminal(details).finish(&resource.id, false, None);
        FailedCreateDecision::NoResource(failure.into_not_applied(error))
    }

    pub(crate) async fn decide_unknown_create(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        identifier: AppliedIdentifier,
        error: DeferredCreateError,
    ) -> UnknownCreateDecision {
        let read = match self.read_resource(&resource.id, &identifier).await {
            Ok(ReadOutcome::NotFound { .. }) => {
                return UnknownCreateDecision::NoResource(error.into_error());
            }
            Ok(read) => read,
            Err(_) => return UnknownCreateDecision::Pending,
        };
        match self.decide_create_ownership(
            resource,
            config,
            FailureObservation {
                identifier,
                error: FailureError::Other(error),
            },
            CreateExistence::Found,
            true,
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
        error: DeferredCreateError,
    ) -> (CreateOwnershipDecision, Observation) {
        let observation = self.observe_create_resource(resource, &identifier).await;
        let decision = self.decide_create_ownership(
            resource,
            config,
            FailureObservation {
                identifier,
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

    /// Shared ownership decision for terminal failures, expired tokens whose read
    /// finds a resource, and issued send failures during polling.
    fn decide_create_ownership(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        failure: FailureObservation,
        existence: CreateExistence,
        record: bool,
    ) -> CreateOwnershipDecision {
        let FailureObservation { identifier, error } = failure;
        let evidence = evidence_for(config);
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
                CreateOwnershipDecision::NoResource(error.finish(&resource.id, false, conflict))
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
    fn only_allow_listed_types_supply_ownership_evidence() {
        let expected = std::collections::BTreeSet::from([
            ("AWS::EC2::VPC", "VpcId"),
            ("AWS::EC2::InternetGateway", "InternetGatewayId"),
            ("AWS::EC2::RouteTable", "RouteTableId"),
            ("AWS::EC2::TransitGateway", "Id"),
            ("AWS::EC2::IPAM", "IpamId"),
            ("AWS::EC2::IPAMPool", "IpamPoolId"),
            ("AWS::KMS::Key", "KeyId"),
        ]);
        let mut actual = std::collections::BTreeSet::new();
        for config in crate::schemas::generated::configs() {
            assert_eq!(
                evidence_for(config).is_some(),
                expected
                    .iter()
                    .any(|(name, _)| *name == config.aws_type_name),
                "{}",
                config.aws_type_name,
            );
            for attr in config.primary_identifier {
                let component = (config.aws_type_name, attr.provider_name);
                let origin = if expected.contains(&component) {
                    IdentifierOrigin::ServiceIssued
                } else {
                    IdentifierOrigin::CallerDetermined
                };
                assert_eq!(attr.origin, origin, "{component:?}");
                if attr.origin == IdentifierOrigin::ServiceIssued {
                    actual.insert(component);
                }
            }
        }
        assert_eq!(actual, expected);
    }
}
