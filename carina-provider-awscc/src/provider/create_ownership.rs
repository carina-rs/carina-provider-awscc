//! Evidence required before a failed or outcome-unknown create may enter state.

use carina_aws_types::sdk::cloudcontrol::types::{
    HandlerErrorCode, OperationStatus, ProgressEvent,
};
use carina_core::provider::{AppliedIdentifier, Observation, ProviderError, ReadOutcome};
use carina_core::provider_text::{ProviderText, Retryability};
use carina_core::resource::{AbsoluteBindingAddress, NoPlaceholder, Resource};
use serde::{Deserialize, Serialize};

use super::AwsccProvider;
use super::cloudcontrol::{NotIssuedCreate, TerminallyFailedCreate};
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

/// W2 is minted only by a successful not-found pre-read (or token deserialization).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ReadAbsentWitness(String);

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
    witness: Option<&ReadAbsentWitness>,
    identifier: &AppliedIdentifier,
) -> Option<OwnershipEvidence> {
    if has_service_issued_identifier(config, resource) {
        Some(OwnershipEvidence::ServiceIssued)
    } else if witness.is_some_and(|witness| witness.0 == identifier.as_str()) {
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
    // No identifier, request token or witness survives classification as A.
    PreExisting,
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
        let class = if matches!(details.status, OperationStatus::CancelComplete) {
            FailureClass::Other {
                failure,
                policy: FailureReadPolicy::Uncertain,
            }
        } else {
            match details.code.as_ref().map(HandlerErrorCode::as_str) {
                // A pre-read before the first send cannot identify who created
                // the resource between sends, even when its W2 witness matches.
                Some("AlreadyExists") => FailureClass::PreExisting,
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
    Box<dyn FnOnce(Option<String>) -> ProviderError + Send + Sync>,
);

impl std::fmt::Debug for DeferredCreateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DeferredCreateError")
    }
}

impl DeferredCreateError {
    pub(crate) fn new(
        build: impl FnOnce(Option<String>) -> ProviderError + Send + Sync + 'static,
    ) -> Self {
        Self(Box::new(build))
    }

    pub(crate) fn provider(error: ProviderError) -> Self {
        Self::new(move |conflict| match conflict {
            None => error,
            Some(identifier) => {
                let remediation = CloudControlOperationFailure::CreateNotOwned {
                    status_message: "Cloud Control create outcome could not be confirmed".into(),
                    conflict: CreateOwnershipConflict::new(identifier),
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

    fn finish(self, recorded: bool, conflict: Option<&AppliedIdentifier>) -> ProviderError {
        let error = (self.0)(conflict.map(|id| id.as_str().to_string()));
        if recorded {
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
        conflict: Option<&AppliedIdentifier>,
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
    witness: Option<&'a ReadAbsentWitness>,
    error: FailureError,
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

impl AwsccProvider {
    pub(crate) async fn witness_before_create(
        &self,
        config: &AwsccSchemaConfig,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
    ) -> Option<ReadAbsentWitness> {
        if ownership_plan(config, |name| resource.get_attr(name).is_some())
            != OwnershipPlan::PreRead
        {
            return None;
        }
        let attributes = resource
            .attributes
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let identifier = canonicalize_identifier(config, &resource.id, &attributes)
            .ok()
            .flatten()?;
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
                Some(ReadAbsentWitness(identifier.as_str().to_string()))
            }
            Ok(_) | Err(_) => None,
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
        let FailureClass::Other { failure, policy } = class else {
            return FailedCreateDecision::NoResource(FailureError::Terminal(details).finish(
                &resource.id,
                false,
                None,
            ));
        };
        let identifier = failure
            .identifier()
            .and_then(|id| AppliedIdentifier::new(id).ok())
            .or(fallback);
        if let Some(identifier) = identifier {
            let observation = self.observe_create_resource(resource, &identifier).await;
            let found = matches!(observation, Observation::Read(ReadOutcome::Found { .. }));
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
                    witness: failure.read_absent(),
                    error: FailureError::Terminal(details),
                },
                found,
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
                token: failure.retry_after_terminal_failure(),
                poll_after_secs: delay,
            }
        } else {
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
        witness: Option<&ReadAbsentWitness>,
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
                witness,
                error: FailureError::Other(error),
            },
            found,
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
        witness: Option<&ReadAbsentWitness>,
        error: DeferredCreateError,
    ) -> (CreateOwnershipDecision, Observation) {
        let observation = self.observe_create_resource(resource, &identifier).await;
        let found = matches!(observation, Observation::Read(ReadOutcome::Found { .. }));
        let decision = self.decide_create_ownership(
            resource,
            config,
            FailureObservation {
                identifier,
                witness,
                error: FailureError::Other(error),
            },
            found,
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
        found: bool,
        record: bool,
    ) -> CreateOwnershipDecision {
        let FailureObservation {
            identifier,
            witness,
            error,
        } = failure;
        let evidence = evidence_for(config, resource, witness, &identifier);
        let unowned = evidence.is_none();
        match evidence {
            Some(evidence) if record => CreateOwnershipDecision::Record {
                error: error.finish(&resource.id, true, None),
                identifier: RecordableCreateIdentifier::witnessed(identifier, evidence),
            },
            _ => CreateOwnershipDecision::NoResource(error.finish(
                &resource.id,
                false,
                (found && unowned).then_some(&identifier),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
                OwnershipPlan::ServiceIssued,
            ),
            (
                "sns.Subscription",
                vec!["topic_arn", "protocol", "endpoint"],
                OwnershipPlan::None,
            ),
            (
                "cloudfront.OriginAccessControl",
                vec!["origin_access_control_config"],
                OwnershipPlan::ServiceIssued,
            ),
            (
                "cloudfront.ResponseHeadersPolicy",
                vec!["response_headers_policy_config"],
                OwnershipPlan::ServiceIssued,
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
                OwnershipPlan::ServiceIssued,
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
