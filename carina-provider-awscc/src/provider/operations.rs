//! High-level resource operations (read, create, update, delete).
//!
//! This module implements the main resource lifecycle operations that bridge
//! between DSL resources and the Cloud Control API. It handles attribute mapping,
//! tags, special cases, and default values.

use std::collections::BTreeMap;

#[cfg(test)]
use std::collections::HashMap;
use std::future::Future;
use std::time::Duration;

use carina_aws_types::sdk::cloudcontrol::types::{HandlerErrorCode, OperationStatus};
use carina_core::provider::{
    AppliedIdentifier, AppliedState, CreateAttempt, CreateFailure, CreateOutcome, DeleteRequest,
    IssuedCreate, Observation, PartialReadDiagnostic, PendingCreate, PendingToken, Poll,
    PollAttempt, ProviderError, ProviderResult, ReadOutcome, ResentCreateAttempt,
    ResentIssuedCreate, ResentPendingCreate, ResentPoll, ResentPollAttempt, Resume, ResumeAttempt,
    ResumeCreateRequest, ResumeFailure, ResumeOutcome, ResumedCreate, Sent, UpdateOutcome,
    UpdatePatch,
};
use carina_core::provider_text::Retryability;
use carina_core::resource::{
    AbsoluteBindingAddress, ConcreteValue, NoPlaceholder, Resource, ResourceId, SnapshotValue,
    State, StateValueLeaf, Value,
};
use carina_core::schema::{
    CompiledAttributeSchema, CompiledAttributeType, CompiledResourceSchema, Shape,
};
use carina_plugin_sdk::PhasedToken;
use carina_provider_protocol::{
    CompletedOperation, DEFAULT_OPERATION_BUDGET, DEFAULT_READ_BACK_BUDGET, DriveError,
    DriveOutcome, OperationKind, OperationStep, PendingPhase, PollFinality, PollRequest,
    drive_pending, drive_pending_infallible,
};
use indexmap::IndexMap;

use super::conversion::{aws_value_to_dsl_with_defs, dsl_value_to_aws_with_defs};
use super::create_ownership::{
    ClassifiedCreateFailure, CreateOwnershipDecision, CreateSucceeded, DeferredCreateError,
    FailureReadPolicy, RecordableCreateIdentifier,
};
use super::error_helpers::{
    CloudControlOperationFailure, CreateOwnershipConflict, cloudcontrol_failure_retryability,
};
use super::read_back::{
    NonEmptyAttributeNames, ReadBackCompletion, ReadBackContinuation, ReadBackRequirements,
    ReadFailure, failed_read, finish_final_read_back, validate_declarations,
};
use super::tags::wire_tags_are_empty;
use super::update::{UpdatePatchPlan, build_update_patches};
use super::{
    AwsccProvider, CcCreateOperation, CcCreateToken, CcDeleteToken, CcRequestPhase, CcUpdateToken,
    InFlightCreateRequest, NotIssuedCreate, NotIssuedRequest, UnconfirmedCreate, get_schema_config,
};
use crate::provider::cloudcontrol::{
    CcCreatePending, CcCreateSend, CcCreateStatus, InFlightCreate, NotAppliedCreate, WaitOutcome,
};
use crate::provider::special_cases::internet_gateway_detach_patch;
use crate::schemas::config::AwsccSchemaConfig;
use carina_aws_types::Transience;

pub type CcUpdateStep = OperationStep<UpdateOutcome, ProviderError, CcUpdateToken>;
pub type CcDeleteStep = OperationStep<(), ProviderError, CcDeleteToken>;

const POLL_AFTER_SECS: u32 = 5;

async fn drive_operation<T, Token, Initial, Poll, PollFuture, Sleep, SleepFuture>(
    id: &ResourceId,
    kind: OperationKind,
    budget: Duration,
    read_back_budget: Duration,
    initial: Initial,
    mut poll: Poll,
    sleep: Sleep,
) -> ProviderResult<CompletedOperation<T>>
where
    Token: Clone,
    Initial: Future<Output = ProviderResult<OperationStep<T, ProviderError, Token>>>,
    Poll: FnMut(Token, PollRequest) -> PollFuture,
    PollFuture: Future<Output = ProviderResult<OperationStep<T, ProviderError, Token>>>,
    Sleep: FnMut(Duration) -> SleepFuture,
    SleepFuture: Future<Output = ()>,
{
    match drive_pending(
        budget,
        read_back_budget,
        initial,
        |token, finality| poll(token, PollRequest { finality }),
        sleep,
    )
    .await
    {
        Ok(DriveOutcome::Done(value)) => Ok(value),
        Ok(DriveOutcome::Verdict(error)) => Err(error),
        Ok(DriveOutcome::OverBudget {
            last_pending: _last_pending,
        }) => {
            let operation = match kind {
                OperationKind::Create => "create",
                OperationKind::Update => "update",
                OperationKind::Delete => "delete",
            };
            Err(ProviderError::timeout(format!(
                "{operation} of {} did not finish within {budget:?}",
                id.resource_type
            ))
            .for_resource(id.clone()))
        }
        Ok(DriveOutcome::ProtocolViolation { .. }) => Err(ProviderError::internal(
            "Cloud Control operation returned an invalid pending phase",
        )
        .for_resource(id.clone())),
        Err(DriveError::Initial(error)) | Err(DriveError::Poll { error, .. }) => Err(error),
    }
}

/// Create typestate adapter shared by the native provider and WASM guest.
#[doc(hidden)]
pub trait CcIssuedCreate {
    type Step;
    type Verdict;

    fn identifier(&self) -> &AppliedIdentifier;
    fn succeeded(
        self,
        identifier: AppliedIdentifier,
        attributes: BTreeMap<String, Value>,
    ) -> Result<Self::Step, Self::Verdict>;
    fn partial(
        self,
        identifier: AppliedIdentifier,
        attributes: BTreeMap<String, Value>,
        reason: ProviderError,
        missing_attributes: NonEmptyAttributeNames,
    ) -> Result<Self::Step, Self::Verdict>;
    fn identifier_reported(
        self,
        identifier: RecordableCreateIdentifier,
        observation: Observation,
        error: ProviderError,
    ) -> Self::Verdict;
    fn no_resource(self, error: ProviderError) -> Self::Verdict;
    fn preserve(self, token: CcCreateToken, error: ProviderError) -> Self::Verdict;
    fn pending(
        self,
        token: CcCreateToken,
        poll_after_secs: u32,
    ) -> Result<Self::Step, Self::Verdict>;
}

#[doc(hidden)]
pub trait CcCreateAttempt {
    type Step;
    type Verdict;
    type Issued: CcIssuedCreate<Step = Self::Step, Verdict = Self::Verdict>;

    fn not_created(self, failure: NotAppliedCreate) -> Self::Verdict;
    fn preserve(self, token: CcCreateOperation, error: ProviderError) -> Self::Verdict;
    fn issued(self, identifier: AppliedIdentifier, sent: Sent) -> Self::Issued;
    fn pending(
        self,
        token: CcCreateOperation,
        sent: Sent,
        poll_after_secs: u32,
    ) -> Result<Self::Step, Self::Verdict>;
}

#[doc(hidden)]
pub trait CcPollAttempt {
    type Step;
    type Verdict;
    type Issued: CcIssuedCreate<Step = Self::Step, Verdict = Self::Verdict>;

    fn not_created(self, failure: NotAppliedCreate) -> Self::Verdict;
    fn preserve(self, token: CcCreateOperation, failure: InFlightCreate) -> Self::Verdict;
    fn issued(self, identifier: AppliedIdentifier) -> Self::Issued;
    fn pending(
        self,
        token: CcCreateOperation,
        poll_after_secs: u32,
    ) -> Result<Self::Step, Self::Verdict>;
}

/// A decoded create poll. Only an identifier-bearing handle can carry read-back.
#[doc(hidden)]
pub enum CcCreatePoll<U, I> {
    Unissued(U, CcCreateOperation),
    Issued(I, CcCreateToken),
}

impl<U: CcPollAttempt> CcCreatePoll<U, U::Issued> {
    fn preserve(self, error: ProviderError) -> U::Verdict {
        match self {
            Self::Unissued(attempt, operation) => {
                attempt.preserve(operation, InFlightCreate::new(error))
            }
            Self::Issued(issued, token) => issued.preserve(token, error),
        }
    }
}

#[doc(hidden)]
enum CcOperationPoll<U, I> {
    Unissued(U),
    Issued(I),
}

#[doc(hidden)]
pub trait CcResumedCreate {
    type Step;
    type Verdict;

    fn identifier(&self) -> &AppliedIdentifier;
    fn completed(
        self,
        identifier: AppliedIdentifier,
        state: AppliedState,
    ) -> Result<Self::Step, Self::Verdict>;
    fn partial(
        self,
        identifier: AppliedIdentifier,
        attributes: BTreeMap<String, Value>,
        reason: ProviderError,
        missing_attributes: NonEmptyAttributeNames,
    ) -> Result<Self::Step, Self::Verdict>;
    fn identifier_reported(
        self,
        identifier: RecordableCreateIdentifier,
        observation: Observation,
        error: ProviderError,
    ) -> Self::Verdict;
    fn no_resource(self, error: ProviderError) -> Self::Verdict;
    fn preserve(self, token: CcCreateToken, error: ProviderError) -> Self::Verdict;
    fn pending(
        self,
        token: CcCreateToken,
        poll_after_secs: u32,
    ) -> Result<Self::Step, Self::Verdict>;
}

#[doc(hidden)]
pub trait CcResumeAttempt {
    type Step;
    type Verdict;
    type Resumed: CcResumedCreate<Step = Self::Step, Verdict = Self::Verdict>;
    type Resent: CcCreateAttempt<Step = Self::Step, Verdict = Self::Verdict>;

    fn not_created(self, failure: NotAppliedCreate) -> Self::Verdict;
    fn preserve(self, token: CcCreateOperation, error: ProviderError) -> Self::Verdict;
    fn issued(self, identifier: AppliedIdentifier) -> Self::Resumed;
    fn pending(
        self,
        token: CcCreateOperation,
        poll_after_secs: u32,
    ) -> Result<Self::Step, Self::Verdict>;
    fn resend(self) -> Self::Resent;
}

/// A decoded saved create. Read-back always retains its issued identifier.
#[doc(hidden)]
pub enum CcCreateResume<U, I> {
    Unissued(U, CcCreateOperation),
    Issued(I, CcCreateToken),
}

impl<U: CcResumeAttempt> CcCreateResume<U, U::Resumed> {
    fn preserve(self, error: ProviderError) -> U::Verdict {
        match self {
            Self::Unissued(attempt, operation) => attempt.preserve(operation, error),
            Self::Issued(resumed, token) => resumed.preserve(token, error),
        }
    }
}

#[doc(hidden)]
enum CcOperationResume<U, I> {
    Unissued(U),
    Issued(I),
}

#[derive(Debug)]
#[doc(hidden)]
pub enum CoreCreateStep {
    Done(CreateOutcome),
    Pending(PendingCreate),
}

#[derive(Debug)]
#[doc(hidden)]
pub enum CoreResumeStep {
    Done(ResumeOutcome),
    Pending(Box<Resume>),
    ResentPending(ResentPendingCreate),
}

impl CcCreateToken {
    fn into_pending_token(self) -> PendingToken {
        // Every field in this closed continuation type is a string, integer, or
        // option thereof. Serde's JSON serializer therefore has no fallible data
        // path; keep the assertion at the single encoding boundary.
        PendingToken::new(carina_plugin_sdk::expect_diagnostic(
            serde_json::to_string(&self)
                .map_err(carina_core::provider_text::ProviderDiagnostic::new),
        ))
    }

    fn into_pending_token_with_cadence(self, poll_after_secs: u32) -> PendingToken {
        self.with_poll_after_secs(poll_after_secs)
            .into_pending_token()
    }
}

impl CcCreateOperation {
    fn into_pending_token(self) -> PendingToken {
        CcCreateToken::from(self).into_pending_token()
    }

    fn into_pending_token_with_cadence(self, poll_after_secs: u32) -> PendingToken {
        self.with_poll_after_secs(poll_after_secs)
            .into_pending_token()
    }
}

fn decode_create_token(token: &PendingToken) -> ProviderResult<CcCreateToken> {
    serde_json::from_str(token.expose_for_provider_call()).map_err(|error| {
        ProviderError::internal_caused_by(
            "failed to decode Cloud Control create continuation",
            error,
        )
    })
}

fn partial_read_diagnostic(
    reason: ProviderError,
    missing_attributes: NonEmptyAttributeNames,
) -> PartialReadDiagnostic {
    PartialReadDiagnostic::new(
        carina_core::provider_text::ProviderDiagnostic::new(reason),
        missing_attributes.into(),
    )
}

impl CcCreateAttempt for CreateAttempt {
    type Step = CoreCreateStep;
    type Verdict = CreateFailure;
    type Issued = IssuedCreate;

    fn not_created(self, failure: NotAppliedCreate) -> Self::Verdict {
        self.not_created(failure.into_error())
    }

    fn preserve(self, token: CcCreateOperation, error: ProviderError) -> Self::Verdict {
        let poll_after_secs = token.poll_after_secs();
        self.pending(
            token.into_pending_token(),
            Sent::AllRequestAttributes,
            poll_after_secs,
        )
        .preserve(error)
    }

    fn issued(self, identifier: AppliedIdentifier, sent: Sent) -> Self::Issued {
        self.issued(identifier, sent)
    }

    fn pending(
        self,
        token: CcCreateOperation,
        sent: Sent,
        poll_after_secs: u32,
    ) -> Result<Self::Step, Self::Verdict> {
        Ok(CoreCreateStep::Pending(self.pending(
            token.into_pending_token_with_cadence(poll_after_secs),
            sent,
            poll_after_secs,
        )))
    }
}

impl CcPollAttempt for PollAttempt {
    type Step = CoreCreateStep;
    type Verdict = CreateFailure;
    type Issued = IssuedCreate;

    fn not_created(self, failure: NotAppliedCreate) -> Self::Verdict {
        self.not_created(failure.into_error())
    }

    fn preserve(self, token: CcCreateOperation, failure: InFlightCreate) -> Self::Verdict {
        let error = failure.into_error();
        let poll_after_secs = token.poll_after_secs();
        self.pending(token.into_pending_token(), poll_after_secs)
            .preserve(error)
    }

    fn issued(self, identifier: AppliedIdentifier) -> Self::Issued {
        self.issued(identifier)
    }

    fn pending(
        self,
        token: CcCreateOperation,
        poll_after_secs: u32,
    ) -> Result<Self::Step, Self::Verdict> {
        Ok(CoreCreateStep::Pending(self.pending(
            token.into_pending_token_with_cadence(poll_after_secs),
            poll_after_secs,
        )))
    }
}

// Core live create handles still require HashMap and immediately store these
// values in AppliedState's ordered attributes. Keep the conversion at that API.
impl CcIssuedCreate for IssuedCreate {
    type Step = CoreCreateStep;
    type Verdict = CreateFailure;

    fn identifier(&self) -> &AppliedIdentifier {
        self.identifier()
    }

    fn succeeded(
        self,
        identifier: AppliedIdentifier,
        attributes: BTreeMap<String, Value>,
    ) -> Result<Self::Step, Self::Verdict> {
        Ok(CoreCreateStep::Done(
            self.canonicalize(identifier)
                .succeeded(attributes.into_iter().collect()),
        ))
    }

    fn partial(
        self,
        identifier: AppliedIdentifier,
        attributes: BTreeMap<String, Value>,
        reason: ProviderError,
        missing_attributes: NonEmptyAttributeNames,
    ) -> Result<Self::Step, Self::Verdict> {
        let finishing = self.canonicalize(identifier);
        Ok(CoreCreateStep::Done(finishing.partial(
            attributes.into_iter().collect(),
            partial_read_diagnostic(reason, missing_attributes),
        )))
    }

    fn identifier_reported(
        self,
        identifier: RecordableCreateIdentifier,
        observation: Observation,
        error: ProviderError,
    ) -> Self::Verdict {
        self.canonicalize(identifier.into_applied())
            .identifier_reported(observation, error)
    }

    fn no_resource(self, error: ProviderError) -> Self::Verdict {
        self.no_resource(error)
    }

    fn preserve(self, token: CcCreateToken, error: ProviderError) -> Self::Verdict {
        let poll_after_secs = token.poll_after_secs();
        if token.phase() == PendingPhase::ReadBack {
            self.pending_read_back(token.into_pending_token(), poll_after_secs)
                .preserve(error)
        } else {
            self.pending(token.into_pending_token(), poll_after_secs)
                .preserve(error)
        }
    }

    fn pending(
        self,
        token: CcCreateToken,
        poll_after_secs: u32,
    ) -> Result<Self::Step, Self::Verdict> {
        let phase = token.phase();
        let token = token.into_pending_token_with_cadence(poll_after_secs);
        let pending = match phase {
            PendingPhase::Operation => self.pending(token, poll_after_secs),
            PendingPhase::ReadBack => self.pending_read_back(token, poll_after_secs),
        };
        Ok(CoreCreateStep::Pending(pending))
    }
}

impl CcResumeAttempt for ResumeAttempt {
    type Step = CoreResumeStep;
    type Verdict = ResumeFailure;
    type Resumed = ResumedCreate;
    type Resent = ResentCreateAttempt;

    fn not_created(self, failure: NotAppliedCreate) -> Self::Verdict {
        self.not_created(failure.into_error())
    }

    fn preserve(self, token: CcCreateOperation, error: ProviderError) -> Self::Verdict {
        self.repend(token.into_pending_token()).preserve(error)
    }

    fn issued(self, identifier: AppliedIdentifier) -> Self::Resumed {
        self.issued(identifier)
    }

    fn pending(
        self,
        token: CcCreateOperation,
        poll_after_secs: u32,
    ) -> Result<Self::Step, Self::Verdict> {
        Ok(CoreResumeStep::Pending(Box::new(self.repend(
            token.into_pending_token_with_cadence(poll_after_secs),
        ))))
    }

    fn resend(self) -> Self::Resent {
        self.resend()
    }
}

impl CcResumedCreate for ResumedCreate {
    type Step = CoreResumeStep;
    type Verdict = ResumeFailure;

    fn identifier(&self) -> &AppliedIdentifier {
        self.identifier()
    }

    fn completed(
        self,
        identifier: AppliedIdentifier,
        state: AppliedState,
    ) -> Result<Self::Step, Self::Verdict> {
        Ok(CoreResumeStep::Done(
            self.canonicalize(identifier).completed(state),
        ))
    }

    fn partial(
        self,
        identifier: AppliedIdentifier,
        attributes: BTreeMap<String, Value>,
        reason: ProviderError,
        missing_attributes: NonEmptyAttributeNames,
    ) -> Result<Self::Step, Self::Verdict> {
        let diagnostic = partial_read_diagnostic(reason, missing_attributes);
        Ok(CoreResumeStep::Done(
            self.canonicalize(identifier)
                .partial(attributes.into_iter().collect(), diagnostic),
        ))
    }

    fn identifier_reported(
        self,
        identifier: RecordableCreateIdentifier,
        observation: Observation,
        error: ProviderError,
    ) -> Self::Verdict {
        self.canonicalize(identifier.into_applied())
            .identifier_reported(observation, error)
    }

    fn no_resource(self, error: ProviderError) -> Self::Verdict {
        self.no_resource(error)
    }

    fn preserve(self, token: CcCreateToken, error: ProviderError) -> Self::Verdict {
        self.repend(token.into_pending_token()).preserve(error)
    }

    fn pending(
        self,
        token: CcCreateToken,
        poll_after_secs: u32,
    ) -> Result<Self::Step, Self::Verdict> {
        Ok(CoreResumeStep::Pending(Box::new(self.repend(
            token.into_pending_token_with_cadence(poll_after_secs),
        ))))
    }
}

impl CcCreateAttempt for ResentCreateAttempt {
    type Step = CoreResumeStep;
    type Verdict = ResumeFailure;
    type Issued = ResentIssuedCreate;

    fn not_created(self, failure: NotAppliedCreate) -> Self::Verdict {
        self.not_created(failure.into_error())
    }

    fn preserve(self, token: CcCreateOperation, error: ProviderError) -> Self::Verdict {
        let poll_after_secs = token.poll_after_secs();
        self.pending(
            token.into_pending_token(),
            Sent::AllRequestAttributes,
            poll_after_secs,
        )
        .preserve(error)
    }

    fn issued(self, identifier: AppliedIdentifier, sent: Sent) -> Self::Issued {
        self.issued(identifier, sent)
    }

    fn pending(
        self,
        token: CcCreateOperation,
        sent: Sent,
        poll_after_secs: u32,
    ) -> Result<Self::Step, Self::Verdict> {
        Ok(CoreResumeStep::ResentPending(self.pending(
            token.into_pending_token_with_cadence(poll_after_secs),
            sent,
            poll_after_secs,
        )))
    }
}

impl CcPollAttempt for ResentPollAttempt {
    type Step = CoreResumeStep;
    type Verdict = ResumeFailure;
    type Issued = ResentIssuedCreate;

    fn not_created(self, failure: NotAppliedCreate) -> Self::Verdict {
        self.not_created(failure.into_error())
    }

    fn preserve(self, token: CcCreateOperation, failure: InFlightCreate) -> Self::Verdict {
        let error = failure.into_error();
        let poll_after_secs = token.poll_after_secs();
        self.pending(token.into_pending_token(), poll_after_secs)
            .preserve(error)
    }

    fn issued(self, identifier: AppliedIdentifier) -> Self::Issued {
        self.issued(identifier)
    }

    fn pending(
        self,
        token: CcCreateOperation,
        poll_after_secs: u32,
    ) -> Result<Self::Step, Self::Verdict> {
        Ok(CoreResumeStep::ResentPending(self.pending(
            token.into_pending_token_with_cadence(poll_after_secs),
            poll_after_secs,
        )))
    }
}

impl CcIssuedCreate for ResentIssuedCreate {
    type Step = CoreResumeStep;
    type Verdict = ResumeFailure;

    fn identifier(&self) -> &AppliedIdentifier {
        self.identifier()
    }

    fn succeeded(
        self,
        identifier: AppliedIdentifier,
        attributes: BTreeMap<String, Value>,
    ) -> Result<Self::Step, Self::Verdict> {
        Ok(CoreResumeStep::Done(
            self.canonicalize(identifier)
                .succeeded(attributes.into_iter().collect()),
        ))
    }

    fn partial(
        self,
        identifier: AppliedIdentifier,
        attributes: BTreeMap<String, Value>,
        reason: ProviderError,
        missing_attributes: NonEmptyAttributeNames,
    ) -> Result<Self::Step, Self::Verdict> {
        let finishing = self.canonicalize(identifier);
        Ok(CoreResumeStep::Done(finishing.partial(
            attributes.into_iter().collect(),
            partial_read_diagnostic(reason, missing_attributes),
        )))
    }

    fn identifier_reported(
        self,
        identifier: RecordableCreateIdentifier,
        observation: Observation,
        error: ProviderError,
    ) -> Self::Verdict {
        self.canonicalize(identifier.into_applied())
            .identifier_reported(observation, error)
    }

    fn no_resource(self, error: ProviderError) -> Self::Verdict {
        self.no_resource(error)
    }

    fn preserve(self, token: CcCreateToken, error: ProviderError) -> Self::Verdict {
        let poll_after_secs = token.poll_after_secs();
        if token.phase() == PendingPhase::ReadBack {
            self.pending_read_back(token.into_pending_token(), poll_after_secs)
                .preserve(error)
        } else {
            self.pending(token.into_pending_token(), poll_after_secs)
                .preserve(error)
        }
    }

    fn pending(
        self,
        token: CcCreateToken,
        poll_after_secs: u32,
    ) -> Result<Self::Step, Self::Verdict> {
        let phase = token.phase();
        let token = token.into_pending_token_with_cadence(poll_after_secs);
        let pending = match phase {
            PendingPhase::Operation => self.pending(token, poll_after_secs),
            PendingPhase::ReadBack => self.pending_read_back(token, poll_after_secs),
        };
        Ok(CoreResumeStep::ResentPending(pending))
    }
}

#[derive(Debug)]
pub(super) enum CreateCompletion<A = Value> {
    Success {
        identifier: AppliedIdentifier,
        attributes: BTreeMap<String, A>,
    },
    Partial {
        identifier: AppliedIdentifier,
        attributes: BTreeMap<String, A>,
        reason: ProviderError,
        missing_attributes: NonEmptyAttributeNames,
    },
    ReadBackPending {
        continuation: ReadBackContinuation,
        attributes: BTreeMap<String, A>,
        reason: ProviderError,
        missing_attributes: NonEmptyAttributeNames,
    },
    Failed {
        identifier: AppliedIdentifier,
        error: ProviderError,
    },
}

fn native_create_step(
    step: Result<CoreCreateStep, CreateFailure>,
) -> OperationStep<CreateOutcome, CreateFailure, PendingCreate> {
    match step {
        Ok(CoreCreateStep::Done(done)) => OperationStep::Done(done),
        Ok(CoreCreateStep::Pending(pending)) => OperationStep::Pending {
            poll_after_secs: pending.poll_after_secs(),
            phase: pending.phase(),
            pending,
        },
        Err(error) => OperationStep::Verdict(error),
    }
}

#[derive(Debug)]
enum NativeResumePending {
    Resume {
        resume: Box<Resume>,
        token: CcCreateToken,
    },
    Resent {
        pending: Box<ResentPendingCreate>,
        token: CcCreateToken,
    },
}

impl NativeResumePending {
    fn preserve(self, error: ProviderError) -> ResumeFailure {
        match self {
            Self::Resume { resume, .. } => resume.preserve(error),
            Self::Resent { pending, .. } => pending.preserve(error),
        }
    }
}

fn native_resume_step(
    step: Result<CoreResumeStep, ResumeFailure>,
) -> OperationStep<ResumeOutcome, ResumeFailure, NativeResumePending> {
    let pending = match step {
        Ok(CoreResumeStep::Done(done)) => return OperationStep::Done(done),
        Err(error) => return OperationStep::Verdict(error),
        Ok(CoreResumeStep::Pending(resume)) => match decode_create_token(resume.token()) {
            Ok(token) => NativeResumePending::Resume { resume, token },
            Err(error) => return OperationStep::Verdict(resume.preserve(error)),
        },
        Ok(CoreResumeStep::ResentPending(pending)) => match decode_create_token(pending.token()) {
            Ok(token) => NativeResumePending::Resent {
                pending: Box::new(pending),
                token,
            },
            Err(error) => return OperationStep::Verdict(pending.preserve(error)),
        },
    };
    let token = match &pending {
        NativeResumePending::Resume { token, .. } | NativeResumePending::Resent { token, .. } => {
            token
        }
    };
    OperationStep::Pending {
        poll_after_secs: token.poll_after_secs(),
        phase: token.phase(),
        pending,
    }
}

impl AwsccProvider {
    fn ensure_initialized(&self, id: &ResourceId) -> ProviderResult<()> {
        if let Some(err) = self.init_error() {
            return Err(err.clone().for_provider("awscc").for_resource(id.clone()));
        }
        Ok(())
    }

    /// Read a resource using its configuration
    pub async fn read_resource(
        &self,
        id: &ResourceId,
        identifier: &AppliedIdentifier,
    ) -> Result<ReadOutcome, ReadFailure> {
        self.ensure_initialized(id)?;

        let config = get_schema_config(&id.resource_type).ok_or_else(|| {
            ProviderError::internal(format!("Unknown resource type: {}", id.resource_type))
                .for_resource(id.clone())
        })?;

        let props = match self
            .cc_get_resource(config.aws_type_name, identifier.as_str())
            .await?
        {
            Some(props) => props,
            None => return Ok(ReadOutcome::not_found(id.clone())),
        };

        let mut attributes = map_aws_props_to_attributes(
            &self.diagnostics,
            &props,
            config.schema.as_schema().attributes(),
            &id.resource_type,
            config.schema.as_schema().defs(),
        );

        // Match the #2544 optional-collection canonicalization contract: absent or
        // empty tags read as `tags = {}` so state never oscillates between absent
        // and an explicitly empty map. The schema declaration is authoritative here:
        // Tag metadata carries both the provider property name and its wire shape.
        if let Some(tags) = config.tags.as_ref() {
            let tags_map = tags.decode_wire_tags(props.get(tags.provider_name));
            attributes.insert(
                "tags".to_string(),
                Value::Concrete(ConcreteValue::Map(tags_map)),
            );
        }

        // Handle special cases
        self.read_special_attributes(&id.resource_type, &props, &mut attributes);

        // Synthesize attributes the Cloud Control read does not return
        // (e.g. cloudfront.Distribution.arn). Reads STS once, then caches.
        if let Err(error) = self
            .synthesize_read_attributes(&id.resource_type, &mut attributes)
            .await
        {
            return Err(error.with_attributes(attributes));
        }

        Ok(ReadOutcome::found(AppliedState::from_identifier(
            id.clone(),
            identifier.clone(),
            attributes,
        )))
    }

    pub async fn read_data_source_resource(&self, id: &ResourceId) -> ProviderResult<State> {
        Err(ProviderError::invalid_input(format!(
            "awscc does not provide data sources; requested type {}",
            id.resource_type
        ))
        .for_provider("awscc")
        .for_resource(id.clone()))
    }

    fn operation_budget(&self, resource_type: &str, kind: OperationKind) -> Duration {
        self.operation_config(resource_type)
            .map_or(DEFAULT_OPERATION_BUDGET, |config| config.budget(kind))
    }

    fn operation_config(
        &self,
        resource_type: &str,
    ) -> Option<&carina_core::schema::OperationConfig> {
        #[cfg(any(test, feature = "test-utils"))]
        if let Some(config) = self.operation_config_overrides.get(resource_type) {
            return Some(config);
        }
        get_schema_config(resource_type)
            .and_then(|config| config.schema.as_schema().operation_config())
    }

    fn create_desired_state(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
    ) -> ProviderResult<serde_json::Value> {
        let mut desired_state = serde_json::Map::new();
        for (dsl_name, attr_schema) in config.schema.as_schema().attributes() {
            if dsl_name == "tags" {
                continue;
            }
            if let Some(aws_name) = attr_schema.provider_name()
                && let Some(value) = resource.get_attr(dsl_name.as_str())
            {
                let aws_value = dsl_value_to_aws_with_defs(
                    &self.diagnostics,
                    value,
                    attr_schema.attr_type(),
                    &resource.id.resource_type,
                    dsl_name,
                    config.schema.as_schema().defs(),
                );
                if let Some(v) = aws_value {
                    desired_state.insert(aws_name.to_string(), v);
                }
            }
        }
        self.create_special_attributes(resource, &mut desired_state);
        if let Some(tags_property) = config.tags.as_ref()
            && let Some(value) = resource.get_attr("tags")
        {
            let tags = tags_property.encode_dsl_tags(value).ok_or_else(|| {
                ProviderError::invalid_input(format!(
                    "failed to encode `tags` attribute for resource {}: expected a map with string values",
                    resource.id.resource_type
                ))
                .for_provider("awscc")
                .for_resource(resource.id.clone())
            })?;
            if !wire_tags_are_empty(&tags) {
                desired_state.insert(tags_property.provider_name.to_string(), tags);
            }
        }
        self.set_default_values(&resource.id.resource_type, &mut desired_state);
        Ok(serde_json::Value::Object(desired_state))
    }

    fn read_back_budget(&self, resource_type: &str) -> Duration {
        self.operation_config(resource_type)
            .map_or(DEFAULT_READ_BACK_BUDGET, |config| config.read_back_budget())
    }

    /// Perform the initial, non-blocking CloudControl create step.
    pub async fn create_step<A: CcCreateAttempt>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        attempt: A,
    ) -> Result<A::Step, A::Verdict> {
        let token = NotIssuedCreate::start();
        if let Err(error) = self.ensure_initialized(&resource.id) {
            return Err(attempt.not_created(token.into_not_applied(error)));
        }
        let Some(config) = get_schema_config(&resource.id.resource_type) else {
            return Err(attempt.not_created(
                token.into_not_applied(
                    ProviderError::internal(format!(
                        "Unknown resource type: {}",
                        resource.id.resource_type
                    ))
                    .for_resource(resource.id.clone()),
                ),
            ));
        };
        let desired_state = match self.create_desired_state(resource, config) {
            Ok(desired_state) => desired_state,
            Err(error) => return Err(attempt.not_created(token.into_not_applied(error))),
        };
        let token = token.with_read_absent(self.witness_before_create(config, resource).await);
        let pending = match self
            .send_not_issued_create(
                config.aws_type_name,
                desired_state,
                config.schema.as_schema().operation_config(),
                token,
            )
            .await
        {
            Ok(CcCreateSend::Pending(pending)) => pending,
            Ok(CcCreateSend::Preserve { token, error }) => {
                return Err(attempt.preserve(
                    token.into(),
                    error.into_error().for_resource(resource.id.clone()),
                ));
            }
            Err(failure) => {
                return Err(attempt.not_created(failure.for_resource(resource.id.clone())));
            }
        };
        self.finish_initial_pending(&resource.id, attempt, pending)
    }

    fn finish_initial_pending<A: CcCreateAttempt>(
        &self,
        id: &ResourceId,
        attempt: A,
        pending: CcCreatePending,
    ) -> Result<A::Step, A::Verdict> {
        let identifier = pending
            .token
            .identifier()
            .map(ToString::to_string)
            .and_then(|identifier| applied_identifier(id, "create", identifier).ok());
        match identifier {
            Some(identifier) => attempt
                .issued(identifier, Sent::AllRequestAttributes)
                .pending(pending.token.into(), pending.poll_after_secs),
            None => attempt.pending(
                pending.token,
                Sent::AllRequestAttributes,
                pending.poll_after_secs,
            ),
        }
    }

    async fn resend_not_issued_create_step<U: CcResumeAttempt>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        token: NotIssuedCreate,
        attempt: U,
    ) -> Result<U::Step, U::Verdict> {
        let desired_state = match self.create_desired_state(resource, config) {
            Ok(desired_state) => desired_state,
            Err(error) => return Err(attempt.not_created(token.into_not_applied(error))),
        };
        let pending = match self
            .send_not_issued_create(
                config.aws_type_name,
                desired_state,
                config.schema.as_schema().operation_config(),
                token,
            )
            .await
        {
            Ok(CcCreateSend::Pending(pending)) => pending,
            Ok(CcCreateSend::Preserve { token, error }) => {
                return Err(attempt.preserve(
                    token.into(),
                    error.into_error().for_resource(resource.id.clone()),
                ));
            }
            Err(failure) => {
                return Err(attempt.not_created(failure.for_resource(resource.id.clone())));
            }
        };
        self.finish_initial_pending(&resource.id, attempt.resend(), pending)
    }

    async fn resend_unconfirmed_create_step<U: CcResumeAttempt>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        token: UnconfirmedCreate,
        attempt: U,
    ) -> Result<U::Step, U::Verdict> {
        let pending = match self.create_desired_state(resource, config) {
            Ok(desired_state) => {
                self.send_unconfirmed_create(
                    config.aws_type_name,
                    desired_state,
                    config.schema.as_schema().operation_config(),
                    &token,
                )
                .await
            }
            Err(error) => Err(InFlightCreate::new(error)),
        };
        let pending = match pending {
            Ok(pending) => pending,
            Err(failure) => {
                return Err(attempt.preserve(
                    token.into(),
                    failure.into_error().for_resource(resource.id.clone()),
                ));
            }
        };
        self.finish_initial_pending(&resource.id, attempt.resend(), pending)
    }

    /// Perform one CloudControl status or re-issue step for create.
    pub async fn poll_create_step<U: CcPollAttempt>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        poll: CcCreatePoll<U, U::Issued>,
        poll_request: PollRequest,
    ) -> Result<U::Step, U::Verdict> {
        if let Err(error) = self.ensure_initialized(&resource.id) {
            return Err(poll.preserve(error));
        }
        let Some(config) = get_schema_config(&resource.id.resource_type) else {
            let error = ProviderError::internal(format!(
                "Unknown resource type: {}",
                resource.id.resource_type
            ))
            .for_resource(resource.id.clone());
            return Err(poll.preserve(error));
        };

        let (token, poll) = match poll {
            CcCreatePoll::Issued(issued, CcCreateToken::ReadBack(continuation)) => {
                if let Err(error) = continuation.validate(&resource.id, issued.identifier()) {
                    return Err(issued.preserve(CcCreateToken::ReadBack(continuation), error));
                }
                let identifier = RecordableCreateIdentifier::after_read_back(&continuation);
                let read_back = self
                    .read_resource(&resource.id, identifier.identifier())
                    .await;
                return self
                    .finish_create_success(
                        resource,
                        config,
                        issued,
                        identifier,
                        read_back,
                        poll_request,
                    )
                    .await;
            }
            CcCreatePoll::Unissued(attempt, operation) => {
                (operation, CcOperationPoll::Unissued(attempt))
            }
            CcCreatePoll::Issued(issued, CcCreateToken::Operation(operation)) => {
                (operation, CcOperationPoll::Issued(issued))
            }
        };
        match token {
            CcCreateOperation::NotIssued(token) => {
                let desired_state = match self.create_desired_state(resource, config) {
                    Ok(desired_state) => desired_state,
                    Err(error) => {
                        return self
                            .finish_polled_not_applied(
                                resource,
                                config,
                                poll,
                                token.into_not_applied(error.for_resource(resource.id.clone())),
                            )
                            .await;
                    }
                };
                let pending = match self
                    .send_not_issued_create(
                        config.aws_type_name,
                        desired_state,
                        config.schema.as_schema().operation_config(),
                        token,
                    )
                    .await
                {
                    Ok(CcCreateSend::Pending(pending)) => pending,
                    Ok(CcCreateSend::Preserve { token, error }) => {
                        return Err(Self::preserve_polled(
                            poll,
                            token.into(),
                            error.into_error().for_resource(resource.id.clone()),
                        ));
                    }
                    Err(failure) => {
                        return self
                            .finish_polled_not_applied(
                                resource,
                                config,
                                poll,
                                failure.for_resource(resource.id.clone()),
                            )
                            .await;
                    }
                };
                self.continue_polled_pending(&resource.id, poll, pending)
            }
            CcCreateOperation::Unconfirmed(token) => {
                let pending = match self.create_desired_state(resource, config) {
                    Ok(desired_state) => {
                        self.send_unconfirmed_create(
                            config.aws_type_name,
                            desired_state,
                            config.schema.as_schema().operation_config(),
                            &token,
                        )
                        .await
                    }
                    Err(error) => Err(InFlightCreate::new(error)),
                };
                let pending = match pending {
                    Ok(pending) => pending,
                    Err(failure) => {
                        let failure =
                            failure.map_error(|error| error.for_resource(resource.id.clone()));
                        return match poll {
                            CcOperationPoll::Unissued(attempt) => {
                                Err(attempt.preserve(token.into(), failure))
                            }
                            CcOperationPoll::Issued(issued) => {
                                Err(issued.preserve(token.into(), failure.into_error()))
                            }
                        };
                    }
                };
                self.continue_polled_pending(&resource.id, poll, pending)
            }
            CcCreateOperation::InFlight(token) => {
                let status = self.cc_create_request_status(token).await;
                self.finish_polled_status(resource, config, poll, status, poll_request)
                    .await
            }
        }
    }

    async fn finish_polled_not_applied<U: CcPollAttempt>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        poll: CcOperationPoll<U, U::Issued>,
        failure: NotAppliedCreate,
    ) -> Result<U::Step, U::Verdict> {
        match poll {
            CcOperationPoll::Unissued(attempt) => Err(attempt.not_created(failure)),
            CcOperationPoll::Issued(issued) => {
                let identifier = issued.identifier().clone();
                let (error, witness) = failure.into_parts();
                match self
                    .decide_unknown_create(
                        resource,
                        config,
                        identifier,
                        witness.as_ref(),
                        FailureReadPolicy::Uncertain,
                        error,
                    )
                    .await
                {
                    CreateOwnershipDecision::NoResource(error) => Err(issued.no_resource(error)),
                    CreateOwnershipDecision::Record {
                        identifier,
                        observation,
                        error,
                    } => Err(issued.identifier_reported(identifier, observation, error)),
                    CreateOwnershipDecision::Pending | CreateOwnershipDecision::Retry { .. } => {
                        unreachable!("issued send failure is terminal")
                    }
                }
            }
        }
    }

    fn preserve_polled<U: CcPollAttempt>(
        poll: CcOperationPoll<U, U::Issued>,
        token: CcCreateOperation,
        error: ProviderError,
    ) -> U::Verdict {
        match poll {
            CcOperationPoll::Unissued(attempt) => {
                attempt.preserve(token, InFlightCreate::new(error))
            }
            CcOperationPoll::Issued(issued) => issued.preserve(token.into(), error),
        }
    }

    fn continue_polled_pending<U: CcPollAttempt>(
        &self,
        id: &ResourceId,
        poll: CcOperationPoll<U, U::Issued>,
        pending: CcCreatePending,
    ) -> Result<U::Step, U::Verdict> {
        match poll {
            CcOperationPoll::Unissued(attempt) => {
                let identifier = pending
                    .token
                    .identifier()
                    .map(ToString::to_string)
                    .and_then(|identifier| applied_identifier(id, "create", identifier).ok());
                match identifier {
                    Some(identifier) => attempt
                        .issued(identifier)
                        .pending(pending.token.into(), pending.poll_after_secs),
                    None => attempt.pending(pending.token, pending.poll_after_secs),
                }
            }
            CcOperationPoll::Issued(issued) => {
                let identifier = issued.identifier().as_str().to_string();
                issued.pending(
                    pending.token.with_identifier(Some(identifier)).into(),
                    pending.poll_after_secs,
                )
            }
        }
    }

    async fn finish_polled_status<U: CcPollAttempt>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        poll: CcOperationPoll<U, U::Issued>,
        status: CcCreateStatus,
        poll_request: PollRequest,
    ) -> Result<U::Step, U::Verdict> {
        match status {
            CcCreateStatus::Pending {
                token,
                poll_after_secs,
            } => self.continue_polled_pending(
                &resource.id,
                poll,
                CcCreatePending {
                    token: token.into(),
                    poll_after_secs,
                },
            ),
            CcCreateStatus::StatusError {
                token,
                error,
                poll_after_secs,
            } => {
                let token = CcCreateOperation::from(token).with_poll_after_secs(poll_after_secs);
                Err(match poll {
                    CcOperationPoll::Unissued(attempt) => {
                        attempt.preserve(token, InFlightCreate::new(error))
                    }
                    CcOperationPoll::Issued(issued) => issued.preserve(token.into(), error),
                })
            }
            CcCreateStatus::RequestTokenNotFound { token, error } => {
                self.recover_expired_poll(resource, config, poll, token, error, poll_request)
                    .await
            }
            CcCreateStatus::Success { token, success } => {
                self.complete_polled_success(resource, config, poll, token, success, poll_request)
                    .await
            }
            CcCreateStatus::Failed(failure) => {
                self.finish_polled_failure(resource, config, poll, failure)
                    .await
            }
        }
    }

    async fn recover_expired_poll<U: CcPollAttempt>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        poll: CcOperationPoll<U, U::Issued>,
        token: InFlightCreateRequest,
        token_error: DeferredCreateError,
        poll_request: PollRequest,
    ) -> Result<U::Step, U::Verdict> {
        let issued = match poll {
            CcOperationPoll::Issued(issued) => issued,
            CcOperationPoll::Unissued(attempt) => {
                let Some(identifier) = token.identifier().and_then(|identifier| {
                    applied_identifier(&resource.id, "create", identifier.to_string()).ok()
                }) else {
                    return attempt.pending(token.into(), POLL_AFTER_SECS);
                };
                attempt.issued(identifier)
            }
        };
        let identifier = issued.identifier().clone();
        match self
            .decide_unknown_create(
                resource,
                config,
                identifier,
                token.read_absent(),
                FailureReadPolicy::Expired,
                token_error,
            )
            .await
        {
            CreateOwnershipDecision::Record {
                identifier,
                observation: Observation::Read(found),
                ..
            } => {
                self.finish_create_success(
                    resource,
                    config,
                    issued,
                    identifier,
                    Ok(found),
                    poll_request,
                )
                .await
            }
            CreateOwnershipDecision::NoResource(error) => Err(issued.no_resource(error)),
            CreateOwnershipDecision::Pending => issued.pending(token.into(), POLL_AFTER_SECS),
            CreateOwnershipDecision::Record { .. } | CreateOwnershipDecision::Retry { .. } => {
                unreachable!("expired-token recovery records only a found resource")
            }
        }
    }

    async fn complete_polled_success<U: CcPollAttempt>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        poll: CcOperationPoll<U, U::Issued>,
        token: InFlightCreateRequest,
        success: CreateSucceeded,
        poll_request: PollRequest,
    ) -> Result<U::Step, U::Verdict> {
        let status_identifier = token.identifier().and_then(|identifier| {
            applied_identifier(&resource.id, "create", identifier.to_string()).ok()
        });
        let (issued, read_identifier) = match poll {
            CcOperationPoll::Unissued(attempt) => {
                let Some(identifier) = status_identifier.or_else(|| {
                    token.identifier().and_then(|identifier| {
                        applied_identifier(&resource.id, "create", identifier.to_string()).ok()
                    })
                }) else {
                    let error = ProviderError::api_error(
                        "Cloud Control reported create success without an identifier",
                    )
                    .for_resource(resource.id.clone());
                    return Err(attempt.preserve(token.into(), InFlightCreate::new(error)));
                };
                (attempt.issued(identifier.clone()), identifier)
            }
            CcOperationPoll::Issued(issued) => {
                let identifier = status_identifier.unwrap_or_else(|| issued.identifier().clone());
                (issued, identifier)
            }
        };
        let read_back = self.read_resource(&resource.id, &read_identifier).await;
        self.finish_create_success(
            resource,
            config,
            issued,
            RecordableCreateIdentifier::after_success(success, read_identifier),
            read_back,
            poll_request,
        )
        .await
    }

    async fn finish_polled_failure<U: CcPollAttempt>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        poll: CcOperationPoll<U, U::Issued>,
        failure: ClassifiedCreateFailure,
    ) -> Result<U::Step, U::Verdict> {
        let fallback = match &poll {
            CcOperationPoll::Unissued(_) => None,
            CcOperationPoll::Issued(issued) => Some(issued.identifier().clone()),
        };
        match self
            .decide_failed_create(resource, config, failure, fallback)
            .await
        {
            CreateOwnershipDecision::NoResource(error) => Err(match poll {
                CcOperationPoll::Unissued(attempt) => {
                    attempt.not_created(NotAppliedCreate::terminal(error))
                }
                CcOperationPoll::Issued(issued) => issued.no_resource(error),
            }),
            CreateOwnershipDecision::Record {
                identifier,
                observation,
                error,
            } => {
                let issued = match poll {
                    CcOperationPoll::Unissued(attempt) => {
                        attempt.issued(identifier.identifier().clone())
                    }
                    CcOperationPoll::Issued(issued) => issued,
                };
                Err(issued.identifier_reported(identifier, observation, error))
            }
            CreateOwnershipDecision::Retry {
                token,
                poll_after_secs,
            } => match poll {
                CcOperationPoll::Unissued(attempt) => {
                    attempt.pending(token.into(), poll_after_secs)
                }
                CcOperationPoll::Issued(issued) => issued.pending(token.into(), poll_after_secs),
            },
            CreateOwnershipDecision::Pending => {
                unreachable!("a terminal failure never stays in flight")
            }
        }
    }

    async fn finish_create_success<I: CcIssuedCreate>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        issued: I,
        wait_identifier: RecordableCreateIdentifier,
        read_back: Result<ReadOutcome, ReadFailure>,
        poll_request: PollRequest,
    ) -> Result<I::Step, I::Verdict> {
        let completion = self
            .create_completion_from_read(
                resource,
                config,
                wait_identifier.identifier().clone(),
                read_back,
            )
            .await;
        self.finish_issued_completion(issued, completion, wait_identifier, poll_request)
    }

    fn finish_issued_completion<I: CcIssuedCreate>(
        &self,
        issued: I,
        completion: CreateCompletion,
        proof: RecordableCreateIdentifier,
        poll_request: PollRequest,
    ) -> Result<I::Step, I::Verdict> {
        match poll_request.finality {
            PollFinality::FinalAttempt => {
                self.finish_issued_terminal(issued, finish_final_read_back(completion), proof)
            }
            PollFinality::Continue => match completion {
                CreateCompletion::ReadBackPending { continuation, .. } => {
                    issued.pending(CcCreateToken::ReadBack(continuation), POLL_AFTER_SECS)
                }
                terminal @ (CreateCompletion::Success { .. }
                | CreateCompletion::Partial { .. }
                | CreateCompletion::Failed { .. }) => {
                    self.finish_issued_terminal(issued, finish_final_read_back(terminal), proof)
                }
            },
        }
    }

    fn finish_issued_terminal<I: CcIssuedCreate>(
        &self,
        issued: I,
        completion: ReadBackCompletion,
        proof: RecordableCreateIdentifier,
    ) -> Result<I::Step, I::Verdict> {
        match completion {
            ReadBackCompletion::Success {
                identifier,
                attributes,
            } => issued.succeeded(identifier, attributes),
            ReadBackCompletion::Partial {
                identifier,
                attributes,
                reason,
                missing_attributes,
            } => issued.partial(identifier, attributes, reason, missing_attributes),
            ReadBackCompletion::Failed { identifier, error } => {
                debug_assert_eq!(proof.identifier(), &identifier);
                let (observation, error) = failed_read(error);
                Err(issued.identifier_reported(proof, observation, error))
            }
        }
    }

    async fn create_completion_from_read(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        wait_identifier: AppliedIdentifier,
        read_back: Result<ReadOutcome, ReadFailure>,
    ) -> CreateCompletion {
        let attributes = match classify_read_back(
            &resource.id,
            config,
            wait_identifier.clone(),
            resource
                .attributes
                .iter()
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
            read_back,
            ReadBackKind::Create,
            |attributes| create_read_back_values(&resource.id, attributes),
        ) {
            ReadBackObservation::Found(attributes) => attributes,
            ReadBackObservation::Incomplete(completion) => return completion,
        };
        match canonicalize_identifier(config, &resource.id, &attributes) {
            Ok(Some(identifier)) => CreateCompletion::Success {
                identifier,
                attributes,
            },
            Ok(None) => {
                let missing = missing_primary_identifier_attributes(config, &attributes);
                let reason = ProviderError::api_error(format!(
                    "read-back missing primaryIdentifier attributes: {}",
                    missing.join(", ")
                ));
                incomplete_read_back(
                    &resource.id,
                    wait_identifier,
                    attributes,
                    reason,
                    missing,
                    Transience::Permanent,
                )
            }
            Err(error) => {
                let missing = missing_schema_attributes(config, &attributes);
                incomplete_read_back(
                    &resource.id,
                    wait_identifier,
                    attributes,
                    ProviderError::api_error_caused_by(
                        "failed to canonicalize read-back identifier",
                        error,
                    ),
                    missing,
                    Transience::Permanent,
                )
            }
        }
    }

    pub(crate) async fn drive_native_create(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        attempt: CreateAttempt,
    ) -> Result<CreateOutcome, CreateFailure> {
        self.drive_native_create_with_budgets(
            resource,
            attempt,
            self.operation_budget(resource.id.resource_type.as_str(), OperationKind::Create),
            self.read_back_budget(resource.id.resource_type.as_str()),
            tokio::time::sleep,
        )
        .await
    }

    #[cfg(any(test, feature = "test-utils"))]
    #[doc(hidden)]
    pub async fn create_with_poll_sleep_for_test<Sleep, SleepFuture>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        attempt: CreateAttempt,
        sleep: Sleep,
    ) -> Result<CreateOutcome, CreateFailure>
    where
        Sleep: FnMut(Duration) -> SleepFuture,
        SleepFuture: Future<Output = ()>,
    {
        self.drive_native_create_with_budgets(
            resource,
            attempt,
            self.operation_budget(resource.id.resource_type.as_str(), OperationKind::Create),
            self.read_back_budget(resource.id.resource_type.as_str()),
            sleep,
        )
        .await
    }

    async fn drive_native_create_with_budgets<Sleep, SleepFuture>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        attempt: CreateAttempt,
        budget: Duration,
        read_back_budget: Duration,
        sleep: Sleep,
    ) -> Result<CreateOutcome, CreateFailure>
    where
        Sleep: FnMut(Duration) -> SleepFuture,
        SleepFuture: Future<Output = ()>,
    {
        let outcome = drive_pending_infallible(
            budget,
            read_back_budget,
            async { native_create_step(Box::pin(self.create_step(resource, attempt)).await) },
            |pending: PendingCreate, finality| async move {
                let token = match decode_create_token(pending.token()) {
                    Ok(token) => token,
                    Err(error) => return OperationStep::Verdict(pending.preserve(error)),
                };
                let poll = match pending.into_poll() {
                    Poll::Unissued(attempt) => match token.into_operation() {
                        Ok(operation) => CcCreatePoll::Unissued(attempt, operation),
                        Err(_) => {
                            return OperationStep::Verdict(
                                attempt.not_created(
                                    ProviderError::invalid_input(
                                        "read-back requires an issued identifier",
                                    )
                                    .for_resource(resource.id.clone()),
                                ),
                            );
                        }
                    },
                    Poll::Issued(issued) => CcCreatePoll::Issued(issued, token),
                };
                native_create_step(
                    Box::pin(self.poll_create_step(resource, poll, PollRequest { finality })).await,
                )
            },
            sleep,
        )
        .await;
        match outcome {
            DriveOutcome::Done(done) => Ok(CreateOutcome::from_host_completion(done)),
            DriveOutcome::Verdict(error) => Err(error),
            DriveOutcome::OverBudget { last_pending } => Err(last_pending.preserve(
                ProviderError::timeout(format!(
                    "create of {} did not finish within {budget:?}",
                    resource.id.resource_type
                ))
                .for_resource(resource.id.clone()),
            )),
            DriveOutcome::ProtocolViolation { last_pending } => Err(last_pending.preserve(
                ProviderError::internal("Cloud Control create returned an invalid pending phase")
                    .for_resource(resource.id.clone()),
            )),
        }
    }

    /// Continue one create step loaded from persisted state.
    pub async fn resume_create_step<U: CcResumeAttempt>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        resume: CcCreateResume<U, U::Resumed>,
        poll_request: PollRequest,
    ) -> Result<U::Step, U::Verdict> {
        if let Err(error) = self.ensure_initialized(&resource.id) {
            return Err(resume.preserve(error));
        }
        let Some(config) = get_schema_config(&resource.id.resource_type) else {
            let error = ProviderError::internal(format!(
                "Unknown resource type: {}",
                resource.id.resource_type
            ))
            .for_resource(resource.id.clone());
            return Err(resume.preserve(error));
        };

        let (token, resume) = match resume {
            CcCreateResume::Issued(resumed, CcCreateToken::ReadBack(continuation)) => {
                if let Err(error) = continuation.validate(&resource.id, resumed.identifier()) {
                    return Err(resumed.preserve(CcCreateToken::ReadBack(continuation), error));
                }
                let identifier = RecordableCreateIdentifier::after_read_back(&continuation);
                let read_back = self
                    .read_resource(&resource.id, identifier.identifier())
                    .await;
                return self
                    .finish_resumed_read(
                        resource,
                        config,
                        resumed,
                        identifier,
                        read_back,
                        poll_request,
                    )
                    .await;
            }
            CcCreateResume::Unissued(attempt, operation) => {
                (operation, CcOperationResume::Unissued(attempt))
            }
            CcCreateResume::Issued(resumed, CcCreateToken::Operation(operation)) => {
                (operation, CcOperationResume::Issued(resumed))
            }
        };
        match token {
            CcCreateOperation::NotIssued(token) => match resume {
                CcOperationResume::Unissued(attempt) => {
                    self.resend_not_issued_create_step(resource, config, token, attempt)
                        .await
                }
                CcOperationResume::Issued(resumed) => {
                    let token = CcCreateToken::from(token);
                    let poll_after_secs = token.poll_after_secs();
                    resumed.pending(token, poll_after_secs)
                }
            },
            CcCreateOperation::Unconfirmed(token) => match resume {
                CcOperationResume::Unissued(attempt) => {
                    self.resend_unconfirmed_create_step(resource, config, token, attempt)
                        .await
                }
                CcOperationResume::Issued(resumed) => {
                    let token = CcCreateToken::from(token);
                    let poll_after_secs = token.poll_after_secs();
                    resumed.pending(token, poll_after_secs)
                }
            },
            CcCreateOperation::InFlight(token) => {
                // The persisted identifier does not prove completion. Always
                // ask CloudControl about its accepted request before any read.
                let status = self.cc_create_request_status(token).await;
                self.finish_resumed_status(resource, config, resume, status, poll_request)
                    .await
            }
        }
    }

    fn preserve_resume<U: CcResumeAttempt>(
        resume: CcOperationResume<U, U::Resumed>,
        token: CcCreateOperation,
        error: ProviderError,
    ) -> U::Verdict {
        match resume {
            CcOperationResume::Unissued(attempt) => attempt.preserve(token, error),
            CcOperationResume::Issued(resumed) => resumed.preserve(token.into(), error),
        }
    }

    fn continue_resumed_pending<U: CcResumeAttempt>(
        &self,
        id: &ResourceId,
        resume: CcOperationResume<U, U::Resumed>,
        pending: CcCreatePending,
    ) -> Result<U::Step, U::Verdict> {
        match resume {
            CcOperationResume::Unissued(attempt) => {
                let identifier = token_identifier(id, &pending.token);
                match identifier {
                    Some(identifier) => attempt
                        .issued(identifier)
                        .pending(pending.token.into(), pending.poll_after_secs),
                    None => attempt.pending(pending.token, pending.poll_after_secs),
                }
            }
            CcOperationResume::Issued(resumed) => {
                let identifier = resumed.identifier().as_str().to_string();
                resumed.pending(
                    pending.token.with_identifier(Some(identifier)).into(),
                    pending.poll_after_secs,
                )
            }
        }
    }

    async fn finish_resumed_status<U: CcResumeAttempt>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        resume: CcOperationResume<U, U::Resumed>,
        status: CcCreateStatus,
        poll_request: PollRequest,
    ) -> Result<U::Step, U::Verdict> {
        match status {
            CcCreateStatus::Pending {
                token,
                poll_after_secs,
            } => self.continue_resumed_pending(
                &resource.id,
                resume,
                CcCreatePending {
                    token: token.into(),
                    poll_after_secs,
                },
            ),
            CcCreateStatus::StatusError {
                token,
                error,
                poll_after_secs,
            } => {
                let token = CcCreateOperation::from(token).with_poll_after_secs(poll_after_secs);
                Err(Self::preserve_resume(resume, token, error))
            }
            CcCreateStatus::RequestTokenNotFound { token, error } => {
                self.recover_expired_resume(resource, config, resume, token, error, poll_request)
                    .await
            }
            CcCreateStatus::Success { token, success } => {
                self.complete_resumed_success(
                    resource,
                    config,
                    resume,
                    token,
                    success,
                    poll_request,
                )
                .await
            }
            CcCreateStatus::Failed(failure) => {
                self.finish_resumed_failure(resource, config, resume, failure)
                    .await
            }
        }
    }

    async fn recover_expired_resume<U: CcResumeAttempt>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        resume: CcOperationResume<U, U::Resumed>,
        token: InFlightCreateRequest,
        token_error: DeferredCreateError,
        poll_request: PollRequest,
    ) -> Result<U::Step, U::Verdict> {
        let resumed = match resume {
            CcOperationResume::Issued(resumed) => resumed,
            CcOperationResume::Unissued(attempt) => {
                let Some(identifier) = token.identifier().and_then(|identifier| {
                    applied_identifier(&resource.id, "create", identifier.to_string()).ok()
                }) else {
                    return Err(attempt.preserve(token.into(), token_error.into_error()));
                };
                attempt.issued(identifier)
            }
        };
        let identifier = resumed.identifier().clone();
        match self
            .decide_unknown_create(
                resource,
                config,
                identifier,
                token.read_absent(),
                FailureReadPolicy::Expired,
                token_error,
            )
            .await
        {
            CreateOwnershipDecision::Record {
                identifier,
                observation: Observation::Read(found),
                ..
            } => {
                self.finish_resumed_read(
                    resource,
                    config,
                    resumed,
                    identifier,
                    Ok(found),
                    poll_request,
                )
                .await
            }
            CreateOwnershipDecision::NoResource(error) => Err(resumed.no_resource(error)),
            CreateOwnershipDecision::Pending => resumed.pending(token.into(), POLL_AFTER_SECS),
            CreateOwnershipDecision::Record { .. } | CreateOwnershipDecision::Retry { .. } => {
                unreachable!("expired-token recovery records only a found resource")
            }
        }
    }

    async fn complete_resumed_success<U: CcResumeAttempt>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        resume: CcOperationResume<U, U::Resumed>,
        token: InFlightCreateRequest,
        success: CreateSucceeded,
        poll_request: PollRequest,
    ) -> Result<U::Step, U::Verdict> {
        let status_identifier = token.identifier().and_then(|identifier| {
            applied_identifier(&resource.id, "create", identifier.to_string()).ok()
        });
        let (resumed, read_identifier) = match resume {
            CcOperationResume::Unissued(attempt) => {
                let Some(identifier) = status_identifier.or_else(|| {
                    token.identifier().and_then(|identifier| {
                        applied_identifier(&resource.id, "create", identifier.to_string()).ok()
                    })
                }) else {
                    let error = ProviderError::api_error(
                        "Cloud Control reported create success without an identifier",
                    )
                    .for_resource(resource.id.clone());
                    return Err(attempt.preserve(token.into(), error));
                };
                (attempt.issued(identifier.clone()), identifier)
            }
            CcOperationResume::Issued(resumed) => {
                let identifier = status_identifier.unwrap_or_else(|| resumed.identifier().clone());
                (resumed, identifier)
            }
        };
        let read_back = self.read_resource(&resource.id, &read_identifier).await;
        self.finish_resumed_read(
            resource,
            config,
            resumed,
            RecordableCreateIdentifier::after_success(success, read_identifier),
            read_back,
            poll_request,
        )
        .await
    }

    async fn finish_resumed_failure<U: CcResumeAttempt>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        resume: CcOperationResume<U, U::Resumed>,
        failure: ClassifiedCreateFailure,
    ) -> Result<U::Step, U::Verdict> {
        let fallback = match &resume {
            CcOperationResume::Unissued(_) => None,
            CcOperationResume::Issued(resumed) => Some(resumed.identifier().clone()),
        };
        match self
            .decide_failed_create(resource, config, failure, fallback)
            .await
        {
            CreateOwnershipDecision::NoResource(error) => Err(match resume {
                CcOperationResume::Unissued(attempt) => {
                    attempt.not_created(NotAppliedCreate::terminal(error))
                }
                CcOperationResume::Issued(resumed) => resumed.no_resource(error),
            }),
            CreateOwnershipDecision::Record {
                identifier,
                observation,
                error,
            } => {
                let resumed = match resume {
                    CcOperationResume::Unissued(attempt) => {
                        attempt.issued(identifier.identifier().clone())
                    }
                    CcOperationResume::Issued(resumed) => resumed,
                };
                Err(resumed.identifier_reported(identifier, observation, error))
            }
            CreateOwnershipDecision::Retry {
                token,
                poll_after_secs,
            } => match resume {
                CcOperationResume::Unissued(attempt) => attempt.resend().pending(
                    token.into(),
                    Sent::AllRequestAttributes,
                    poll_after_secs,
                ),
                CcOperationResume::Issued(resumed) => {
                    resumed.pending(token.into(), poll_after_secs)
                }
            },
            CreateOwnershipDecision::Pending => {
                unreachable!("a terminal failure never stays in flight")
            }
        }
    }

    async fn finish_resumed_read<R: CcResumedCreate>(
        &self,
        resource: &Resource<impl Sized, NoPlaceholder, AbsoluteBindingAddress, impl Sized>,
        config: &AwsccSchemaConfig,
        resumed: R,
        wait_identifier: RecordableCreateIdentifier,
        read_back: Result<ReadOutcome, ReadFailure>,
        poll_request: PollRequest,
    ) -> Result<R::Step, R::Verdict> {
        let completion = self
            .create_completion_from_read(
                resource,
                config,
                wait_identifier.identifier().clone(),
                read_back,
            )
            .await;
        match poll_request.finality {
            PollFinality::FinalAttempt => self.finish_resumed_terminal(
                &resource.id,
                resumed,
                finish_final_read_back(completion),
                wait_identifier,
            ),
            PollFinality::Continue => match completion {
                CreateCompletion::ReadBackPending { continuation, .. } => {
                    resumed.pending(CcCreateToken::ReadBack(continuation), POLL_AFTER_SECS)
                }
                terminal @ (CreateCompletion::Success { .. }
                | CreateCompletion::Partial { .. }
                | CreateCompletion::Failed { .. }) => self.finish_resumed_terminal(
                    &resource.id,
                    resumed,
                    finish_final_read_back(terminal),
                    wait_identifier,
                ),
            },
        }
    }

    fn finish_resumed_terminal<R: CcResumedCreate>(
        &self,
        id: &ResourceId,
        resumed: R,
        completion: ReadBackCompletion,
        proof: RecordableCreateIdentifier,
    ) -> Result<R::Step, R::Verdict> {
        match completion {
            ReadBackCompletion::Success {
                identifier,
                attributes,
            } => {
                let state =
                    AppliedState::from_identifier(id.clone(), identifier.clone(), attributes);
                resumed.completed(identifier, state)
            }
            ReadBackCompletion::Partial {
                identifier,
                attributes,
                reason,
                missing_attributes,
            } => resumed.partial(identifier, attributes, reason, missing_attributes),
            ReadBackCompletion::Failed { identifier, error } => {
                debug_assert_eq!(proof.identifier(), &identifier);
                let (observation, error) = failed_read(error);
                Err(resumed.identifier_reported(proof, observation, error))
            }
        }
    }

    pub(crate) async fn drive_native_resume(
        &self,
        request: ResumeCreateRequest,
    ) -> Result<ResumeOutcome, ResumeFailure> {
        let budget =
            self.operation_budget(request.id().resource_type.as_str(), OperationKind::Create);
        let read_back_budget = self.read_back_budget(request.id().resource_type.as_str());
        let (resume, create_request) = request.into_parts();
        let resource = create_request.resource().as_resource();
        let outcome = drive_pending_infallible(
            budget,
            read_back_budget,
            async {
                let token = match decode_create_token(resume.token()) {
                    Ok(token) => token,
                    Err(error) => return OperationStep::Verdict(resume.preserve(error)),
                };
                let resume = match resume {
                    Resume::Unissued(attempt) => match token.into_operation() {
                        Ok(operation) => CcCreateResume::Unissued(attempt, operation),
                        Err(_) => {
                            return OperationStep::Verdict(
                                attempt.not_created(
                                    ProviderError::invalid_input(
                                        "read-back requires an issued identifier",
                                    )
                                    .for_resource(resource.id.clone()),
                                ),
                            );
                        }
                    },
                    Resume::Issued(resumed) => CcCreateResume::Issued(resumed, token),
                };
                native_resume_step(
                    Box::pin(self.resume_create_step(
                        resource,
                        resume,
                        PollRequest {
                            finality: PollFinality::Continue,
                        },
                    ))
                    .await,
                )
            },
            |pending: NativeResumePending, finality| async move {
                let poll_request = PollRequest { finality };
                match pending {
                    NativeResumePending::Resume { resume, token } => {
                        let resume = match *resume {
                            Resume::Unissued(attempt) => match token.into_operation() {
                                Ok(operation) => CcCreateResume::Unissued(attempt, operation),
                                Err(_) => {
                                    return OperationStep::Verdict(
                                        attempt.not_created(
                                            ProviderError::invalid_input(
                                                "read-back requires an issued identifier",
                                            )
                                            .for_resource(resource.id.clone()),
                                        ),
                                    );
                                }
                            },
                            Resume::Issued(resumed) => CcCreateResume::Issued(resumed, token),
                        };
                        native_resume_step(
                            Box::pin(self.resume_create_step(resource, resume, poll_request)).await,
                        )
                    }
                    NativeResumePending::Resent { pending, token } => {
                        let poll = match pending.into_poll() {
                            ResentPoll::Unissued(attempt) => match token.into_operation() {
                                Ok(operation) => CcCreatePoll::Unissued(attempt, operation),
                                Err(_) => {
                                    return OperationStep::Verdict(
                                        attempt.not_created(
                                            ProviderError::invalid_input(
                                                "read-back requires an issued identifier",
                                            )
                                            .for_resource(resource.id.clone()),
                                        ),
                                    );
                                }
                            },
                            ResentPoll::Issued(issued) => CcCreatePoll::Issued(issued, token),
                        };
                        native_resume_step(
                            Box::pin(self.poll_create_step(resource, poll, poll_request)).await,
                        )
                    }
                }
            },
            tokio::time::sleep,
        )
        .await;
        match outcome {
            DriveOutcome::Done(done) => Ok(ResumeOutcome::from_host_completion(done)),
            DriveOutcome::Verdict(error) => Err(error),
            DriveOutcome::OverBudget { last_pending } => Err(last_pending.preserve(
                ProviderError::timeout(format!(
                    "create of {} did not finish within {budget:?}",
                    resource.id.resource_type
                ))
                .for_resource(resource.id.clone()),
            )),
            DriveOutcome::ProtocolViolation { last_pending } => Err(last_pending.preserve(
                ProviderError::internal("Cloud Control resume returned an invalid pending phase")
                    .for_resource(resource.id.clone()),
            )),
        }
    }

    /// Perform the initial, non-blocking CloudControl update step.
    pub async fn update_step(
        &self,
        id: &ResourceId,
        identifier: &AppliedIdentifier,
        from: &State<impl StateValueLeaf>,
        patch: &UpdatePatch,
    ) -> ProviderResult<CcUpdateStep> {
        self.ensure_initialized(id)?;
        let config = get_schema_config(&id.resource_type).ok_or_else(|| {
            ProviderError::internal(format!("Unknown resource type: {}", id.resource_type))
                .for_resource(id.clone())
        })?;
        let patch_plan = build_update_patches(&self.diagnostics, config, &id.resource_type, patch);
        let step = self
            .cc_update_step(
                config.aws_type_name,
                identifier.as_str(),
                patch_plan.ops.clone(),
                config.schema.as_schema().operation_config(),
            )
            .await
            .map_err(|error| error.for_resource(id.clone()))?;
        self.finish_update_step(
            id,
            config,
            identifier,
            post_update_attributes(from, patch),
            patch_plan,
            step,
            PollRequest {
                finality: PollFinality::Continue,
            },
        )
        .await
    }

    /// Perform one CloudControl status or read-back step for update.
    pub async fn poll_update_step(
        &self,
        id: &ResourceId,
        identifier: &AppliedIdentifier,
        from: &State<impl StateValueLeaf>,
        patch: &UpdatePatch,
        token: CcUpdateToken,
        poll_request: PollRequest,
    ) -> ProviderResult<CcUpdateStep> {
        self.ensure_initialized(id)?;
        let config = get_schema_config(&id.resource_type).ok_or_else(|| {
            ProviderError::internal(format!("Unknown resource type: {}", id.resource_type))
                .for_resource(id.clone())
        })?;
        let patch_plan = build_update_patches(&self.diagnostics, config, &id.resource_type, patch);
        let fallback = post_update_attributes(from, patch);
        match token {
            CcUpdateToken::ReadBack(continuation) => {
                continuation.read_back.validate(id, identifier)?;
                let read_back = self
                    .read_resource(id, continuation.read_back.identifier())
                    .await;
                Ok(self.finish_update_read_back(
                    id,
                    config,
                    identifier,
                    fallback,
                    read_back,
                    &patch_plan,
                    continuation.handler_failure.as_deref(),
                    poll_request,
                ))
            }
            CcUpdateToken::Operation(token) => {
                let step = self
                    .cc_poll_update_step(
                        config.aws_type_name,
                        identifier.as_str(),
                        patch_plan.ops.clone(),
                        config.schema.as_schema().operation_config(),
                        token,
                    )
                    .await
                    .map_err(|error| error.for_resource(id.clone()))?;
                self.finish_update_step(
                    id,
                    config,
                    identifier,
                    fallback,
                    patch_plan,
                    step,
                    poll_request,
                )
                .await
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn finish_update_step(
        &self,
        id: &ResourceId,
        config: &AwsccSchemaConfig,
        identifier: &AppliedIdentifier,
        fallback: BTreeMap<String, SnapshotValue>,
        patch_plan: UpdatePatchPlan,
        step: OperationStep<WaitOutcome, ProviderError, CcRequestPhase>,
        poll_request: PollRequest,
    ) -> ProviderResult<CcUpdateStep> {
        let outcome = match step {
            OperationStep::Pending {
                pending,
                poll_after_secs,
                phase,
            } => {
                return Ok(OperationStep::Pending {
                    pending: CcUpdateToken::Operation(pending),
                    poll_after_secs,
                    phase,
                });
            }
            OperationStep::Verdict(error) => return Ok(OperationStep::Verdict(error)),
            OperationStep::Done(outcome) => outcome,
        };
        let handler_failure = match outcome {
            WaitOutcome::Success { .. } => None,
            WaitOutcome::PartialOrFailed { status_message, .. } => Some(status_message),
        };
        let read_back = self.read_resource(id, identifier).await;
        Ok(self.finish_update_read_back(
            id,
            config,
            identifier,
            fallback,
            read_back,
            &patch_plan,
            handler_failure.as_deref(),
            poll_request,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_update_read_back(
        &self,
        id: &ResourceId,
        config: &AwsccSchemaConfig,
        identifier: &AppliedIdentifier,
        fallback: BTreeMap<String, SnapshotValue>,
        read_back: Result<ReadOutcome, ReadFailure>,
        patch_plan: &UpdatePatchPlan,
        handler_failure: Option<&str>,
        poll_request: PollRequest,
    ) -> CcUpdateStep {
        let observed = matches!(&read_back, Ok(ReadOutcome::Found { .. }))
            || read_back
                .as_ref()
                .err()
                .is_some_and(|error| error.attributes.is_some());
        let completion = match classify_read_back(
            id,
            config,
            identifier.clone(),
            fallback,
            read_back,
            ReadBackKind::Update,
            Ok,
        ) {
            ReadBackObservation::Found(attributes) => {
                return OperationStep::Done(update_outcome_from_read_back(
                    id,
                    identifier,
                    attributes,
                    patch_plan,
                    handler_failure,
                ));
            }
            ReadBackObservation::Incomplete(completion) => completion,
        };
        // Confirmation is checked even while a declared attribute is missing.
        let completion = add_update_confirmation(completion, patch_plan, handler_failure, observed);
        match poll_request.finality {
            PollFinality::FinalAttempt => {
                self.finish_update_terminal(id, finish_final_read_back(completion))
            }
            PollFinality::Continue => match completion {
                CreateCompletion::ReadBackPending { continuation, .. } => OperationStep::Pending {
                    pending: CcUpdateToken::ReadBack(
                        super::read_back::UpdateReadBackContinuation {
                            read_back: continuation,
                            handler_failure: handler_failure.map(str::to_owned),
                        },
                    ),
                    poll_after_secs: POLL_AFTER_SECS,
                    phase: PendingPhase::ReadBack,
                },
                terminal @ (CreateCompletion::Success { .. }
                | CreateCompletion::Partial { .. }
                | CreateCompletion::Failed { .. }) => {
                    self.finish_update_terminal(id, finish_final_read_back(terminal))
                }
            },
        }
    }

    fn finish_update_terminal(
        &self,
        id: &ResourceId,
        completion: ReadBackCompletion<SnapshotValue>,
    ) -> CcUpdateStep {
        match completion {
            ReadBackCompletion::Success {
                identifier,
                attributes,
            } => OperationStep::Done(UpdateOutcome::success(AppliedState::from_snapshot_parts(
                id.clone(),
                identifier,
                attributes,
            ))),
            ReadBackCompletion::Partial {
                identifier,
                attributes,
                reason,
                missing_attributes,
            } => OperationStep::Done(UpdateOutcome::partial_success(
                AppliedState::from_snapshot_parts(id.clone(), identifier, attributes),
                carina_core::provider_text::ProviderDiagnostic::new(reason),
                missing_attributes.into(),
            )),
            ReadBackCompletion::Failed {
                identifier: _,
                error,
            } => OperationStep::Verdict(error),
        }
    }

    /// Drive update steps to a settled result for native callers.
    pub async fn update_resource(
        &self,
        id: ResourceId,
        identifier: &AppliedIdentifier,
        from: &State<impl StateValueLeaf>,
        patch: &UpdatePatch,
    ) -> ProviderResult<UpdateOutcome> {
        let budget = self.operation_budget(id.resource_type.as_str(), OperationKind::Update);
        drive_operation(
            &id,
            OperationKind::Update,
            budget,
            self.read_back_budget(id.resource_type.as_str()),
            self.update_step(&id, identifier, from, patch),
            |token, poll_request| {
                self.poll_update_step(&id, identifier, from, patch, token, poll_request)
            },
            tokio::time::sleep,
        )
        .await
        .map(UpdateOutcome::from_host_completion)
    }

    /// Perform the initial, non-blocking CloudControl delete step.
    pub async fn delete_step(
        &self,
        id: &ResourceId,
        identifier: &AppliedIdentifier,
        request: &DeleteRequest,
    ) -> ProviderResult<CcDeleteStep> {
        self.ensure_initialized(id)?;
        let config = get_schema_config(&id.resource_type).ok_or_else(|| {
            ProviderError::internal(format!("Unknown resource type: {}", id.resource_type))
                .for_resource(id.clone())
        })?;

        if let Some(patch_ops) = self
            .internet_gateway_detach_patch_if_attached(id, config, identifier.as_str())
            .await?
        {
            let detach = self
                .cc_update_step(
                    config.aws_type_name,
                    identifier.as_str(),
                    patch_ops,
                    config.schema.as_schema().operation_config(),
                )
                .await
                .map_err(|error| detach_igw_error(id, error))?;
            return self
                .continue_after_igw_detach(id, config, identifier, detach)
                .await;
        }

        if request.directives().force_delete() && id.resource_type == "s3.Bucket" {
            self.empty_s3_bucket(identifier.as_str())
                .await
                .map_err(|error| {
                    ProviderError::api_error_caused_by(
                        "Failed to empty S3 bucket before deletion",
                        error,
                    )
                    .for_resource(id.clone())
                })?;
        }

        self.cc_delete_step(
            config.aws_type_name,
            identifier.as_str(),
            config.schema.as_schema().operation_config(),
        )
        .await
        .map(wrap_delete_phase)
        .map_err(|error| error.for_resource(id.clone()))
    }

    /// Perform one CloudControl status or re-issue step for delete.
    pub async fn poll_delete_step(
        &self,
        id: &ResourceId,
        identifier: &AppliedIdentifier,
        _request: &DeleteRequest,
        token: CcDeleteToken,
    ) -> ProviderResult<CcDeleteStep> {
        self.ensure_initialized(id)?;
        let config = get_schema_config(&id.resource_type).ok_or_else(|| {
            ProviderError::internal(format!("Unknown resource type: {}", id.resource_type))
                .for_resource(id.clone())
        })?;

        match token {
            CcDeleteToken::DetachIgw(CcRequestPhase::NotIssued(token)) => {
                self.poll_not_issued_igw_detach(id, config, identifier, token)
                    .await
            }
            CcDeleteToken::DetachIgw(
                phase @ (CcRequestPhase::Unconfirmed(_) | CcRequestPhase::InFlight(_)),
            ) => {
                let detach = self
                    .cc_poll_update_step(
                        config.aws_type_name,
                        identifier.as_str(),
                        internet_gateway_detach_patch(),
                        config.schema.as_schema().operation_config(),
                        phase,
                    )
                    .await
                    .map_err(|error| detach_igw_error(id, error))?;
                self.continue_after_igw_detach(id, config, identifier, detach)
                    .await
            }
            CcDeleteToken::Delete(phase) => self
                .cc_poll_delete_step(
                    config.aws_type_name,
                    identifier.as_str(),
                    config.schema.as_schema().operation_config(),
                    phase,
                )
                .await
                .map(wrap_delete_phase)
                .map_err(|error| error.for_resource(id.clone())),
        }
    }

    async fn poll_not_issued_igw_detach(
        &self,
        id: &ResourceId,
        config: &AwsccSchemaConfig,
        identifier: &AppliedIdentifier,
        token: NotIssuedRequest,
    ) -> ProviderResult<CcDeleteStep> {
        let Some(patch_ops) = self
            .internet_gateway_detach_patch_if_attached(id, config, identifier.as_str())
            .await?
        else {
            return self
                .cc_delete_step(
                    config.aws_type_name,
                    identifier.as_str(),
                    config.schema.as_schema().operation_config(),
                )
                .await
                .map(wrap_delete_phase)
                .map_err(|error| error.for_resource(id.clone()));
        };
        let detach = self
            .cc_poll_update_step(
                config.aws_type_name,
                identifier.as_str(),
                patch_ops,
                config.schema.as_schema().operation_config(),
                token.into(),
            )
            .await
            .map_err(|error| detach_igw_error(id, error))?;
        self.continue_after_igw_detach(id, config, identifier, detach)
            .await
    }

    async fn continue_after_igw_detach(
        &self,
        id: &ResourceId,
        config: &AwsccSchemaConfig,
        identifier: &AppliedIdentifier,
        step: OperationStep<WaitOutcome, ProviderError, CcRequestPhase>,
    ) -> ProviderResult<CcDeleteStep> {
        match step {
            OperationStep::Pending {
                pending,
                poll_after_secs,
                phase,
            } => Ok(OperationStep::Pending {
                pending: CcDeleteToken::DetachIgw(pending),
                poll_after_secs,
                phase,
            }),
            OperationStep::Verdict(error) => Ok(OperationStep::Verdict(error)),
            OperationStep::Done(WaitOutcome::Success { .. }) => self
                .cc_delete_step(
                    config.aws_type_name,
                    identifier.as_str(),
                    config.schema.as_schema().operation_config(),
                )
                .await
                .map(wrap_delete_phase)
                .map_err(|error| error.for_resource(id.clone())),
            OperationStep::Done(WaitOutcome::PartialOrFailed { status_message, .. }) => {
                Err(ProviderError::api_error_caused_by(
                    "Failed to detach Internet Gateway from VPC before deletion",
                    crate::provider::error_helpers::CloudControlOperationFailure::new(
                        status_message,
                    ),
                )
                .for_resource(id.clone()))
            }
        }
    }

    /// Drive delete steps to a settled result for native callers.
    pub async fn delete_resource(
        &self,
        id: &ResourceId,
        identifier: &AppliedIdentifier,
        request: DeleteRequest,
    ) -> ProviderResult<()> {
        let budget = self.operation_budget(id.resource_type.as_str(), OperationKind::Delete);
        drive_operation(
            id,
            OperationKind::Delete,
            budget,
            self.read_back_budget(id.resource_type.as_str()),
            self.delete_step(id, identifier, &request),
            |token, _poll_request| self.poll_delete_step(id, identifier, &request, token),
            tokio::time::sleep,
        )
        .await
        .map(CompletedOperation::into_output)
    }
}

fn wrap_delete_phase(step: OperationStep<(), ProviderError, CcRequestPhase>) -> CcDeleteStep {
    match step {
        OperationStep::Done(()) => OperationStep::Done(()),
        OperationStep::Verdict(error) => OperationStep::Verdict(error),
        OperationStep::Pending {
            pending,
            poll_after_secs,
            phase,
        } => OperationStep::Pending {
            pending: CcDeleteToken::Delete(pending),
            poll_after_secs,
            phase,
        },
    }
}

fn detach_igw_error(id: &ResourceId, error: ProviderError) -> ProviderError {
    ProviderError::api_error_caused_by(
        "Failed to detach Internet Gateway from VPC before deletion",
        error,
    )
    .for_resource(id.clone())
}

fn applied_identifier(
    id: &ResourceId,
    operation: &'static str,
    identifier: String,
) -> ProviderResult<AppliedIdentifier> {
    AppliedIdentifier::new(identifier).map_err(|_| {
        ProviderError::api_error(format!(
            "Cloud Control {operation} returned an empty provider identifier"
        ))
        .for_resource(id.clone())
        .with_operation(operation)
    })
}

fn token_identifier(id: &ResourceId, token: &CcCreateOperation) -> Option<AppliedIdentifier> {
    token
        .identifier()
        .and_then(|identifier| applied_identifier(id, "create", identifier.to_string()).ok())
}

pub(super) fn create_max_attempts(config: &AwsccSchemaConfig) -> u32 {
    config
        .schema
        .as_schema()
        .operation_config()
        .and_then(|operation| operation.create_max_retries)
        .unwrap_or(super::CREATE_RETRY_MAX_ATTEMPTS)
}

pub(super) fn create_retry_delay(attempt: u32) -> u32 {
    let delay = super::CREATE_RETRY_INITIAL_DELAY_SECS
        .saturating_mul(2_u64.saturating_pow(attempt))
        .min(super::CREATE_RETRY_MAX_DELAY_SECS);
    u32::try_from(delay).unwrap_or(u32::MAX)
}

pub(super) fn handler_failure_retryable(status_message: &str) -> bool {
    AwsccProvider::is_retryable_status_message(status_message)
}

pub(super) fn cloudcontrol_create_failure(
    id: &ResourceId,
    status: &OperationStatus,
    error_code: Option<&HandlerErrorCode>,
    status_message: &str,
    already_applied: bool,
    unowned_identifier: Option<&AppliedIdentifier>,
) -> ProviderError {
    let retryability = if already_applied {
        Retryability::Unclassified
    } else {
        cloudcontrol_failure_retryability(OperationKind::Create, error_code, status_message)
    };
    let message = format!(
        "Cloud Control create ended with {}: {status_message}",
        status.as_str()
    );
    let mut error = match unowned_identifier {
        Some(identifier) => ProviderError::api_error_caused_by(
            "Cloud Control create failed",
            CloudControlOperationFailure::CreateNotOwned {
                status_message: message,
                conflict: CreateOwnershipConflict::new(identifier.as_str()),
            },
        ),
        None => ProviderError::api_error(message),
    }
    .for_resource(id.clone())
    .with_operation("cloudcontrol.CreateResource")
    .with_retryability(retryability);
    if let Some(error_code) = error_code {
        error = error.with_code(error_code.as_str());
    }
    error
}

#[derive(Clone, Copy)]
enum ReadBackKind {
    Create,
    Update,
}

enum ReadBackObservation<A> {
    Found(BTreeMap<String, A>),
    Incomplete(CreateCompletion<A>),
}

fn missing_schema_attributes<A>(
    config: &AwsccSchemaConfig,
    attributes: &BTreeMap<String, A>,
) -> Vec<String> {
    config
        .schema
        .as_schema()
        .attributes()
        .keys()
        .filter(|name| !attributes.contains_key(*name))
        .cloned()
        .collect()
}

fn classify_read_back<A>(
    id: &ResourceId,
    config: &AwsccSchemaConfig,
    identifier: AppliedIdentifier,
    fallback: BTreeMap<String, A>,
    read: Result<ReadOutcome, ReadFailure>,
    kind: ReadBackKind,
    observed_attributes: impl Fn(BTreeMap<String, SnapshotValue>) -> ProviderResult<BTreeMap<String, A>>,
) -> ReadBackObservation<A> {
    if let Err(error) = validate_declarations(id, config) {
        return ReadBackObservation::Incomplete(CreateCompletion::Failed { identifier, error });
    }
    let (attributes, missing, reason, transience) = match read {
        Ok(ReadOutcome::Found { state }) => {
            let attributes = match observed_attributes(state.into_parts().2) {
                Ok(attributes) => attributes,
                Err(error) => {
                    return ReadBackObservation::Incomplete(CreateCompletion::Failed {
                        identifier,
                        error,
                    });
                }
            };
            let missing = ReadBackRequirements::declared(config).missing(&attributes);
            if missing.is_empty() {
                return ReadBackObservation::Found(attributes);
            }
            let reason = ProviderError::api_error(format!(
                "read-back missing declared attributes: {}",
                missing.join(", ")
            ));
            (attributes, missing, reason, Transience::Transient)
        }
        Ok(ReadOutcome::NotFound { .. }) => {
            let missing = config
                .schema
                .as_schema()
                .attributes()
                .keys()
                .cloned()
                .collect();
            let reason = match kind {
                ReadBackKind::Create => "read-back returned not_found",
                ReadBackKind::Update => "post-update read-back did not find the updated resource",
            };
            (
                fallback,
                missing,
                ProviderError::not_found(reason),
                Transience::Transient,
            )
        }
        Err(error) => {
            let (error, transience, observed) = error.into_parts();
            let (attributes, missing) = match observed {
                Some(attributes) => {
                    let attributes = match observed_attributes(
                        attributes
                            .into_iter()
                            .map(|(key, value)| (key, value.to_snapshot()))
                            .collect(),
                    ) {
                        Ok(attributes) => attributes,
                        Err(error) => {
                            return ReadBackObservation::Incomplete(CreateCompletion::Failed {
                                identifier,
                                error,
                            });
                        }
                    };
                    let declared_missing =
                        ReadBackRequirements::declared(config).missing(&attributes);
                    let missing = if declared_missing.is_empty() {
                        missing_schema_attributes(config, &attributes)
                    } else {
                        declared_missing
                    };
                    (attributes, missing)
                }
                None => {
                    let missing = config
                        .schema
                        .as_schema()
                        .attributes()
                        .keys()
                        .cloned()
                        .collect();
                    (fallback, missing)
                }
            };
            (
                attributes,
                missing,
                ProviderError::api_error_caused_by("read error", error),
                transience,
            )
        }
    };
    ReadBackObservation::Incomplete(incomplete_read_back(
        id, identifier, attributes, reason, missing, transience,
    ))
}

fn incomplete_read_back<A>(
    id: &ResourceId,
    identifier: AppliedIdentifier,
    attributes: BTreeMap<String, A>,
    reason: ProviderError,
    missing: Vec<String>,
    transience: Transience,
) -> CreateCompletion<A> {
    let missing_attributes = match NonEmptyAttributeNames::try_from(missing) {
        Ok(missing) => missing,
        Err(error) => {
            return CreateCompletion::Failed {
                identifier,
                error: ProviderError::internal_caused_by(
                    "invalid read-back missing attributes",
                    std::io::Error::other(error),
                )
                .for_resource(id.clone()),
            };
        }
    };
    match transience {
        Transience::Transient => CreateCompletion::ReadBackPending {
            continuation: ReadBackContinuation::new(id, identifier),
            attributes,
            reason,
            missing_attributes,
        },
        Transience::Permanent => CreateCompletion::Partial {
            identifier,
            attributes,
            reason,
            missing_attributes,
        },
    }
}

fn add_update_confirmation(
    completion: CreateCompletion<SnapshotValue>,
    patch_plan: &UpdatePatchPlan,
    handler_failure: Option<&str>,
    observed: bool,
) -> CreateCompletion<SnapshotValue> {
    let update = |attributes: &BTreeMap<String, SnapshotValue>,
                  reason: ProviderError,
                  missing: NonEmptyAttributeNames| {
        let missing_sent = patch_plan
            .requires_confirmation
            .iter()
            .filter(|name| {
                observed
                    && !patch_plan.unsent.contains(name)
                    && !attributes.contains_key(name.as_str())
            })
            .cloned()
            .collect::<Vec<_>>();
        let context =
            update_confirmation_failure_reason(&missing_sent, &patch_plan.unsent, handler_failure);
        let reason = if context.is_empty() {
            reason
        } else {
            ProviderError::api_error_caused_by(
                carina_core::provider_text::ProviderText::new(context)
                    .with_context("post-update read-back incomplete"),
                reason,
            )
        };
        missing
            .extend(
                missing_sent
                    .into_iter()
                    .chain(patch_plan.unsent.iter().cloned()),
            )
            .map(|missing| (reason, missing))
    };
    match completion {
        CreateCompletion::ReadBackPending {
            continuation,
            attributes,
            reason,
            missing_attributes,
        } => match update(&attributes, reason, missing_attributes) {
            Ok((reason, missing_attributes)) => CreateCompletion::ReadBackPending {
                continuation,
                attributes,
                reason,
                missing_attributes,
            },
            Err(error) => CreateCompletion::Failed {
                identifier: continuation.identifier().clone(),
                error,
            },
        },
        CreateCompletion::Partial {
            identifier,
            attributes,
            reason,
            missing_attributes,
        } => match update(&attributes, reason, missing_attributes) {
            Ok((reason, missing_attributes)) => CreateCompletion::Partial {
                identifier,
                attributes,
                reason,
                missing_attributes,
            },
            Err(error) => CreateCompletion::Failed { identifier, error },
        },
        terminal @ (CreateCompletion::Success { .. } | CreateCompletion::Failed { .. }) => terminal,
    }
}

fn post_update_attributes(
    from: &State<impl StateValueLeaf>,
    patch: &UpdatePatch,
) -> BTreeMap<String, SnapshotValue> {
    use carina_core::provider::PatchOp;
    let mut attributes = from.to_snapshot().attributes;
    for op in &patch.ops {
        match op {
            PatchOp::Add { key, value }
            | PatchOp::Replace { key, value }
            | PatchOp::Reassert { key, value } => {
                attributes.insert(key.clone(), value.to_snapshot());
            }
            PatchOp::Remove { key } => {
                attributes.remove(key);
            }
        }
    }
    attributes
}

/// Create handles consume live read-back attributes; historical update state never
/// passes through this conversion. Preserve the selected attribute's typed cause.
fn create_read_back_values(
    id: &ResourceId,
    attributes: BTreeMap<String, SnapshotValue>,
) -> ProviderResult<BTreeMap<String, Value>> {
    attributes
        .into_iter()
        .map(|(key, value)| {
            value
                .to_value_at(format!("{id}.{key}"))
                .map(|value| (key, value))
                .map_err(|error| {
                    ProviderError::invalid_input_caused_by(
                        "create read-back attribute is unavailable",
                        error,
                    )
                    .for_resource(id.clone())
                })
        })
        .collect()
}

pub(super) fn canonicalize_identifier(
    config: &AwsccSchemaConfig,
    id: &ResourceId,
    attributes: &BTreeMap<String, Value>,
) -> ProviderResult<Option<AppliedIdentifier>> {
    let mut segments = Vec::with_capacity(config.primary_identifier.len());
    for attr in config.primary_identifier {
        let Some(value) = attributes.get(attr.dsl_name) else {
            return Ok(None);
        };
        let Some(segment) = primary_identifier_segment(value) else {
            return Ok(None);
        };
        segments.push(segment);
    }
    AppliedIdentifier::new(segments.join("|"))
        .map(Some)
        .map_err(|error| {
            ProviderError::api_error_caused_by(
                "Cloud Control read-back produced an empty canonical identifier",
                error,
            )
            .for_resource(id.clone())
            .with_operation("cloudcontrol.GetResource")
        })
}

fn missing_primary_identifier_attributes(
    config: &AwsccSchemaConfig,
    attributes: &BTreeMap<String, Value>,
) -> Vec<String> {
    config
        .primary_identifier
        .iter()
        .filter(|attr| {
            attributes
                .get(attr.dsl_name)
                .and_then(primary_identifier_segment)
                .is_none()
        })
        .map(|attr| attr.dsl_name.to_string())
        .collect()
}

fn primary_identifier_segment(value: &Value) -> Option<String> {
    match value {
        Value::Concrete(ConcreteValue::String(value)) if !value.expose_plaintext().is_empty() => {
            Some(value.expose_plaintext().to_string())
        }
        Value::Concrete(ConcreteValue::CanonicalEnum(value)) => Some(value.api_value().to_string()),
        Value::Concrete(ConcreteValue::Int(value)) => Some(value.to_string()),
        Value::Concrete(ConcreteValue::Float(value)) => Some(value.to_string()),
        Value::Concrete(ConcreteValue::Bool(value)) => Some(value.to_string()),
        _ => None,
    }
}

/// Classify a post-update read-back without fabricating omitted attributes.
///
/// When the handler reported failure, no operation was dropped before sending, and every
/// confirmation-required sent attribute is present in the read-back, this deliberately
/// returns success and drops the handler status to preserve pre-existing behavior. Value
/// divergence, including a read-back of the old value, is the differ's responsibility
/// because confirmation here is presence-only.
fn update_outcome_from_read_back(
    id: &ResourceId,
    identifier: &AppliedIdentifier,
    attributes: BTreeMap<String, SnapshotValue>,
    patch_plan: &UpdatePatchPlan,
    handler_failure: Option<&str>,
) -> UpdateOutcome {
    // Cloud Control can report UPDATE SUCCESS while silently discarding a property:
    // AWS::S3::Bucket ObjectLockEnabled add-on-update returned OperationStatus SUCCESS
    // with no error while GetResource afterwards showed the property absent. Measured
    // ap-northeast-1, 2026-08-14 (issue #419). Attributes actually sent that the
    // read-back does not confirm, and requested attributes the provider could not send,
    // are therefore reported as partial success and never fabricated into state.
    let missing_sent_attributes = patch_plan
        .requires_confirmation
        .iter()
        .filter(|key| !patch_plan.unsent.contains(key) && !attributes.contains_key(key.as_str()))
        .cloned()
        .collect::<Vec<_>>();
    let unconfirmed_attributes = patch_plan
        .requires_confirmation
        .iter()
        .filter(|key| patch_plan.unsent.contains(key) || !attributes.contains_key(key.as_str()))
        .cloned()
        .collect::<Vec<_>>();

    let state = AppliedState::from_snapshot_parts(id.clone(), identifier.clone(), attributes);

    if unconfirmed_attributes.is_empty() {
        return UpdateOutcome::success(state);
    }

    let reason = update_confirmation_failure_reason(
        &missing_sent_attributes,
        &patch_plan.unsent,
        handler_failure,
    );
    UpdateOutcome::partial_success(
        state,
        carina_core::provider_text::ProviderDiagnostic::message(
            carina_core::provider_text::ProviderText::new(reason),
        ),
        carina_plugin_sdk::expect_diagnostic(
            carina_core::provider::NonEmptyMissingAttributes::try_from(unconfirmed_attributes)
                .map_err(carina_core::provider_text::ProviderDiagnostic::new),
        ),
    )
}

fn update_confirmation_failure_reason(
    missing_sent_attributes: &[String],
    unsent_attributes: &[String],
    handler_failure: Option<&str>,
) -> String {
    let mut reasons = Vec::new();
    if let Some(status_message) = handler_failure {
        reasons.push(format!("handler failed: {status_message}"));
    }
    if !missing_sent_attributes.is_empty() {
        let absence_reason = format!(
            "the post-update read-back does not contain patched attributes: {}",
            missing_sent_attributes.join(", ")
        );
        reasons.push(if handler_failure.is_some() {
            absence_reason
        } else {
            format!("Cloud Control reported success, but {absence_reason}")
        });
    }
    if !unsent_attributes.is_empty() {
        reasons.push(unsent_attributes_reason(unsent_attributes));
    }
    reasons.join("; ")
}

fn unsent_attributes_reason(attributes: &[String]) -> String {
    format!(
        "update attributes were not sent to Cloud Control (schema marks the attribute read-only/create-only or the value is not convertible): {}",
        attributes.join(", ")
    )
}

/// Map a CloudControl `GetResource` properties payload onto the DSL
/// attribute map declared by `schema_attributes`.
///
/// CloudControl omits empty optional list/map fields from its read
/// response. If we treated "absent" as "untracked", the differ would
/// see `(none) → []` against a user that explicitly wrote `= []`,
/// producing a persistent plan diff (carina-rs/carina#2544).
///
/// This helper canonicalizes the read shape at the provider boundary:
/// when an optional list- or map-typed attribute is absent from the
/// AWS response, an empty `Value::List` / `Value::Map` is inserted in
/// its place. Scalars and structs are not synthesized — for them an absent
/// value remains an honest absence for the differ to reconcile.
///
/// Tags are skipped here because they go through a dedicated parsing
/// path in [`AwsccProvider::read_resource`].
fn map_aws_props_to_attributes(
    diagnostics: &carina_plugin_sdk::ProviderDiagnostics,
    props: &serde_json::Value,
    schema_attributes: &BTreeMap<String, CompiledAttributeSchema>,
    resource_type: &str,
    defs: &std::collections::BTreeMap<String, CompiledAttributeType>,
) -> BTreeMap<String, Value> {
    let mut attributes = BTreeMap::new();
    let schema_view = defs.iter().fold(
        CompiledResourceSchema::new(resource_type),
        |schema, (name, attr_type)| schema.with_def(name.clone(), attr_type.clone()),
    );

    for (dsl_name, attr_schema) in schema_attributes {
        // Compatibility blocks are an input spelling of tags, not a second
        // independently managed copy of the same provider property in state.
        if dsl_name == "tags" {
            continue;
        }
        let Some(aws_name) = attr_schema.provider_name() else {
            continue;
        };
        match props.get(aws_name) {
            Some(value) => {
                if let Some(v) = aws_value_to_dsl_with_defs(
                    diagnostics,
                    dsl_name,
                    value,
                    attr_schema.attr_type(),
                    resource_type,
                    defs,
                ) {
                    attributes.insert(dsl_name.clone(), v);
                }
            }
            None if !attr_schema.is_required() && !attr_schema.is_write_only() => {
                match schema_view.shape_of(attr_schema.attr_type()) {
                    Shape::List { .. } => {
                        attributes.insert(
                            dsl_name.clone(),
                            Value::Concrete(ConcreteValue::List(Vec::new())),
                        );
                    }
                    Shape::Map { .. } => {
                        attributes.insert(
                            dsl_name.clone(),
                            Value::Concrete(ConcreteValue::Map(IndexMap::new())),
                        );
                    }
                    _ => {}
                }
            }
            None => {}
        }
    }

    attributes
}

#[cfg(test)]
mod tests {
    use super::*;
    use carina_core::protocol_convert;
    use carina_core::provider::{
        AppliedIdentifier, CreateFailureKind, CreateObservation, CreateOutcome, CreateOutcomeKind,
        Observation, PatchOp, PersistedAttributes, RawSavedAttrs, ReadOutcome, UnobservedReason,
        UpdateOutcomeKind,
    };
    use carina_core::resource::DeferredValue;
    use carina_core::schema::{AttributeSchema, AttributeType, ResourceSchema, SchemaRegistry};
    use carina_core::test_utils::provider_text::BindProviderText as _;
    use carina_provider_protocol::types as proto;
    use serde_json::json;
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use winterbaume_core::{MockAws, MockRequest, MockResponse, MockService};

    #[test]
    fn typed_retryability_detach_context_inherits_only_its_cause() {
        let id = ResourceId::with_provider_identity("awscc", "ec2.InternetGateway", "test", None);
        for retryability in [
            Retryability::Unclassified,
            Retryability::Transient,
            Retryability::DependencyBlocked,
        ] {
            let inner = ProviderError::api_error("DependencyViolation Throttling")
                .with_retryability(Retryability::DependencyBlocked);
            let cause = ProviderError::api_error_caused_by("detach failed", inner)
                .with_retryability(retryability);
            let error = detach_igw_error(&id, cause).into_host_for_test();
            assert_eq!(error.retryability(), retryability);
            assert_eq!(
                error.is_delete_dependency(),
                retryability == Retryability::DependencyBlocked
            );
        }
    }

    #[test]
    fn typed_retryability_create_handler_failure_respects_applied_outcome() {
        let id = ResourceId::with_provider_identity("awscc", "ec2.Vpc", "test", None);
        for (code, message) in [
            (
                Some(HandlerErrorCode::Throttling),
                "downstream rejected request",
            ),
            (None, "Rate exceeded"),
        ] {
            for already_applied in [false, true] {
                let error = cloudcontrol_create_failure(
                    &id,
                    &OperationStatus::Failed,
                    code.as_ref(),
                    message,
                    already_applied,
                    None,
                )
                .into_host_for_test();
                assert_eq!(error.is_transient(), !already_applied);
                assert!(!error.is_delete_dependency());
                if already_applied {
                    assert_eq!(error.retryability(), Retryability::Unclassified);
                }
            }
        }
    }

    const WEB_ACL_ASSOCIATION_RESOURCE_ARN: &str = "arn:aws:elasticloadbalancing:ap-northeast-1:123456789012:loadbalancer/app/publish-api/abc123";
    const WEB_ACL_ASSOCIATION_WEB_ACL_ARN: &str =
        "arn:aws:wafv2:ap-northeast-1:123456789012:regional/webacl/publish-api/def456";

    // A zero read budget exercises the real native driver and its final poll
    // without spending 120 wall-clock seconds on deliberately permanent misses.
    impl AwsccProvider {
        async fn update_with_final_read_back(
            &self,
            id: ResourceId,
            identifier: &AppliedIdentifier,
            from: &State<impl StateValueLeaf>,
            patch: &UpdatePatch,
        ) -> ProviderResult<UpdateOutcome> {
            drive_operation(
                &id,
                OperationKind::Update,
                DEFAULT_OPERATION_BUDGET,
                Duration::ZERO,
                self.update_step(&id, identifier, from, patch),
                |token, request| {
                    self.poll_update_step(&id, identifier, from, patch, token, request)
                },
                |_| std::future::ready(()),
            )
            .await
            .map(UpdateOutcome::from_host_completion)
        }
    }

    fn schema_attribute_names(resource_type: &str) -> Vec<String> {
        get_schema_config(resource_type)
            .unwrap()
            .schema
            .as_schema()
            .attributes()
            .keys()
            .cloned()
            .collect()
    }

    fn test_string(value: &str) -> Value {
        Value::Concrete(ConcreteValue::String(value.to_string().into()))
    }

    fn test_identifier(value: &str) -> AppliedIdentifier {
        AppliedIdentifier::new(value).expect("test provider identifier must be non-empty")
    }

    async fn create_with_final_read_back(
        provider: &AwsccProvider,
        resource: Resource,
    ) -> Result<CreateOutcome, CreateFailure> {
        let id = resource.id.clone();
        let request = std::thread::Builder::new()
            .name("awscc-test-preparation".to_string())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("test preparation runtime should build");
                let resource_type = resource.id.resource_type.clone();
                runtime.block_on(crate::test_support::with_preparation(
                    &resource_type,
                    async |preparation| {
                        carina_core::executor::prepare_create_request(resource, preparation)
                            .await
                            .expect("test resource should pass checked create preparation")
                    },
                ))
            })
            .expect("test preparation thread should spawn")
            .join()
            .expect("test preparation thread should not panic");
        provider
            .drive_native_create_with_budgets(
                request.resource().as_resource(),
                carina_core::test_utils::provider_text::create_attempt_for_test(id),
                DEFAULT_OPERATION_BUDGET,
                Duration::ZERO,
                |_| std::future::ready(()),
            )
            .await
    }

    #[tokio::test]
    async fn native_driver_maps_over_budget_to_provider_timeout() {
        let id = ResourceId::with_provider_identity("awscc", "ec2.Vpc", "budget", None);
        let error = drive_operation::<(), _, _, _, _, _, _>(
            &id,
            OperationKind::Create,
            Duration::ZERO,
            DEFAULT_READ_BACK_BUDGET,
            std::future::ready(Ok::<_, ProviderError>(OperationStep::Pending {
                pending: (),
                poll_after_secs: 5,
                phase: PendingPhase::Operation,
            })),
            |pending, _poll_request| {
                std::future::ready(Ok(OperationStep::Pending {
                    pending,
                    poll_after_secs: 5,
                    phase: PendingPhase::Operation,
                }))
            },
            |_| std::future::ready(()),
        )
        .await
        .expect_err("pending operation with zero budget must time out");

        assert_eq!(error.variant_name(), "timeout");
        assert!(
            error
                .clone()
                .into_host_for_test()
                .to_string()
                .contains("create of ec2.Vpc did not finish within 0ns")
        );
    }

    #[tokio::test]
    async fn native_driver_accepts_completion_on_final_poll() {
        let id = ResourceId::with_provider_identity("awscc", "ec2.Vpc", "final_poll", None);
        let mut polls = 0;
        drive_operation(
            &id,
            OperationKind::Update,
            Duration::ZERO,
            DEFAULT_READ_BACK_BUDGET,
            std::future::ready(Ok::<_, ProviderError>(OperationStep::Pending {
                pending: (),
                poll_after_secs: 5,
                phase: PendingPhase::Operation,
            })),
            |_, _poll_request| {
                polls += 1;
                std::future::ready(Ok(OperationStep::Done(())))
            },
            |_| std::future::ready(()),
        )
        .await
        .expect("the final poll may settle an operation after its budget expires");

        assert_eq!(polls, 1);
    }

    #[tokio::test]
    async fn native_read_back_uses_schema_budget() {
        let id = ResourceId::with_provider_identity("awscc", "ec2.Vpc", "budget", None);
        let config = carina_core::schema::OperationConfig {
            read_back: carina_provider_protocol::types::ReadBackBudget::from_secs(1),
            ..Default::default()
        };
        let mut sleeps = Vec::new();
        drive_operation(
            &id,
            OperationKind::Create,
            Duration::from_secs(300),
            config.read_back_budget(),
            std::future::ready(Ok::<_, ProviderError>(OperationStep::Pending {
                pending: (),
                poll_after_secs: 5,
                phase: PendingPhase::ReadBack,
            })),
            |_, request| {
                assert_eq!(request.finality, PollFinality::FinalAttempt);
                std::future::ready(Ok(OperationStep::Done(())))
            },
            |delay| {
                sleeps.push(delay);
                std::future::ready(())
            },
        )
        .await
        .unwrap();
        assert_eq!(sleeps.len(), 1);
        assert!(sleeps[0] > Duration::ZERO && sleeps[0] <= Duration::from_secs(1));
    }

    #[tokio::test]
    async fn native_final_partial_retains_host_deadline() {
        let provider = provider_with_partial_create_service(
            PartialCreateCloudControlService::with_not_found(true),
        )
        .await;
        let resource = partial_create_bucket_resource();
        let outcome = provider
            .drive_native_create_with_budgets(
                &resource,
                carina_core::test_utils::provider_text::create_attempt_for_test(
                    resource.id.clone(),
                ),
                DEFAULT_OPERATION_BUDGET,
                Duration::ZERO,
                |_| std::future::ready(()),
            )
            .await
            .unwrap();
        assert_eq!(
            outcome.read_back_end(),
            carina_provider_protocol::ReadBackEnd::HostDeadline
        );
        let CreateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.into_kind() else {
            panic!("expected partial create")
        };
        assert_eq!(state.identifier().as_str(), "partial-bucket");
        assert_eq!(
            state.attributes(),
            &resource
                .to_snapshot()
                .attributes
                .into_iter()
                .collect::<BTreeMap<_, _>>()
        );
        let expected: Vec<_> = get_schema_config("s3.Bucket")
            .unwrap()
            .schema
            .as_schema()
            .attributes()
            .keys()
            .cloned()
            .collect();
        assert_eq!(diagnostic.missing_attributes(), expected);

        let completed = drive_operation(
            &resource.id,
            OperationKind::Update,
            DEFAULT_OPERATION_BUDGET,
            Duration::ZERO,
            std::future::ready(Ok::<_, ProviderError>(OperationStep::Pending {
                pending: (),
                poll_after_secs: 5,
                phase: PendingPhase::ReadBack,
            })),
            |_, request| {
                assert_eq!(request.finality, PollFinality::FinalAttempt);
                std::future::ready(Ok(OperationStep::Done(UpdateOutcome::<
                    carina_core::provider_text::Unbound,
                >::partial_success(
                    AppliedState::from_identifier(
                        resource.id.clone(),
                        test_identifier("partial-bucket"),
                        HashMap::new(),
                    ),
                    carina_core::provider_text::ProviderDiagnostic::message("read failed".into()),
                    vec!["bucket_name".into()].try_into().unwrap(),
                ))))
            },
            |_| std::future::ready(()),
        )
        .await
        .unwrap();
        assert_eq!(
            UpdateOutcome::from_host_completion(completed).read_back_end(),
            carina_provider_protocol::ReadBackEnd::HostDeadline
        );
    }

    #[tokio::test]
    async fn native_driver_maps_phase_regression_to_internal_error() {
        let id = ResourceId::with_provider_identity("awscc", "ec2.Vpc", "phase", None);
        let error = drive_operation::<(), _, _, _, _, _, _>(
            &id,
            OperationKind::Update,
            Duration::from_secs(300),
            DEFAULT_READ_BACK_BUDGET,
            std::future::ready(Ok::<_, ProviderError>(OperationStep::Pending {
                pending: (),
                poll_after_secs: 0,
                phase: PendingPhase::ReadBack,
            })),
            |_, _poll_request| {
                std::future::ready(Ok(OperationStep::Pending {
                    pending: (),
                    poll_after_secs: 0,
                    phase: PendingPhase::Operation,
                }))
            },
            |_| std::future::ready(()),
        )
        .await
        .expect_err("phase regression must be an internal provider error");

        assert_eq!(error.variant_name(), "internal");
        assert!(
            error
                .clone()
                .into_host_for_test()
                .to_string()
                .contains("invalid pending phase")
        );
    }

    fn web_acl_association_state(
        entries: impl IntoIterator<Item = (&'static str, Value)>,
    ) -> State {
        let id = ResourceId::with_provider_identity(
            "awscc",
            "wafv2.WebAclAssociation",
            "publish_api_waf",
            None,
        );
        State::existing(
            id,
            entries
                .into_iter()
                .map(|(key, value)| (key.to_string(), value)),
        )
    }

    fn web_acl_association_config() -> AwsccSchemaConfig {
        crate::schemas::generated::wafv2::web_acl_association::wafv2_web_acl_association_config()
    }

    #[test]
    fn canonicalize_identifier_joins_composite_segments() {
        let config = web_acl_association_config();
        let state = web_acl_association_state([
            (
                "resource_arn",
                test_string(WEB_ACL_ASSOCIATION_RESOURCE_ARN),
            ),
            ("web_acl_arn", test_string(WEB_ACL_ASSOCIATION_WEB_ACL_ARN)),
        ]);

        let identifier = canonicalize_identifier(&config, &state.id, &state.attributes)
            .expect("canonicalization should succeed")
            .expect("both primary identifier attributes are present");
        assert_eq!(
            identifier.as_str(),
            format!(
                "{}|{}",
                WEB_ACL_ASSOCIATION_RESOURCE_ARN, WEB_ACL_ASSOCIATION_WEB_ACL_ARN
            )
        );
    }

    #[test]
    fn canonicalize_identifier_returns_none_for_incomplete_composite_identifier() {
        let config = web_acl_association_config();
        let missing_segment = web_acl_association_state([(
            "resource_arn",
            test_string(WEB_ACL_ASSOCIATION_RESOURCE_ARN),
        )]);
        let unresolved_segment = web_acl_association_state([
            (
                "resource_arn",
                test_string(WEB_ACL_ASSOCIATION_RESOURCE_ARN),
            ),
            (
                "web_acl_arn",
                Value::resource_ref("web_acl", "arn", Vec::new()).resolve_root_for_test(),
            ),
        ]);

        assert!(
            canonicalize_identifier(&config, &missing_segment.id, &missing_segment.attributes,)
                .expect("missing primary identifier attributes are not provider errors")
                .is_none()
        );
        assert!(
            canonicalize_identifier(
                &config,
                &unresolved_segment.id,
                &unresolved_segment.attributes,
            )
            .expect("unresolved primary identifier attributes are not provider errors")
            .is_none()
        );
    }

    #[test]
    fn canonicalize_identifier_rejects_empty_canonical_identifier() {
        let mut config = web_acl_association_config();
        config.primary_identifier = &[];
        let state = web_acl_association_state([]);

        let error = canonicalize_identifier(&config, &state.id, &state.attributes)
            .expect_err("an empty canonical identifier must be a provider error");

        assert!(
            error
                .clone()
                .into_host_for_test()
                .to_string()
                .contains("empty canonical identifier")
        );
    }

    #[derive(Debug)]
    struct PartialCreateCloudControlService {
        wait_succeeds: bool,
        read_succeeds: bool,
        read_not_found: bool,
        pre_read_not_found: bool,
        saw_create_resource: AtomicBool,
        saw_get_resource: AtomicBool,
    }

    impl PartialCreateCloudControlService {
        fn new(read_succeeds: bool) -> Arc<Self> {
            Self::with_wait_result(false, read_succeeds)
        }

        fn with_wait_result(wait_succeeds: bool, read_succeeds: bool) -> Arc<Self> {
            Arc::new(Self {
                wait_succeeds,
                read_succeeds,
                read_not_found: false,
                pre_read_not_found: false,
                saw_create_resource: AtomicBool::new(false),
                saw_get_resource: AtomicBool::new(false),
            })
        }

        fn with_absent_pre_read(read_succeeds: bool) -> Arc<Self> {
            let mut service = Self::new(read_succeeds);
            Arc::get_mut(&mut service)
                .expect("new fixture is uniquely owned")
                .pre_read_not_found = true;
            service
        }

        fn with_not_found(wait_succeeds: bool) -> Arc<Self> {
            Arc::new(Self {
                wait_succeeds,
                read_succeeds: false,
                read_not_found: true,
                pre_read_not_found: false,
                saw_create_resource: AtomicBool::new(false),
                saw_get_resource: AtomicBool::new(false),
            })
        }
    }

    impl MockService for PartialCreateCloudControlService {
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
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.split('.').next_back())
                    .unwrap_or_default();
                match action {
                    "CreateResource" => {
                        self.saw_create_resource.store(true, Ordering::SeqCst);
                        MockResponse::json(
                            200,
                            r#"{"ProgressEvent":{"RequestToken":"request-token-1"}}"#,
                        )
                    }
                    "GetResourceRequestStatus" if self.wait_succeeds => MockResponse::json(
                        200,
                        r#"{"ProgressEvent":{"RequestToken":"request-token-1","OperationStatus":"SUCCESS","Identifier":"partial-bucket"}}"#,
                    ),
                    "GetResourceRequestStatus" => MockResponse::json(
                        200,
                        r#"{"ProgressEvent":{"RequestToken":"request-token-1","OperationStatus":"FAILED","Identifier":"partial-bucket","StatusMessage":"post-create read denied"}}"#,
                    ),
                    "GetResource"
                        if self.pre_read_not_found
                            && !self.saw_create_resource.load(Ordering::SeqCst) =>
                    {
                        MockResponse::json(
                            404,
                            r#"{"__type":"ResourceNotFoundException","message":"bucket absent before create"}"#,
                        )
                    }
                    "GetResource" if self.read_not_found => {
                        self.saw_get_resource.store(true, Ordering::SeqCst);
                        MockResponse::json(
                            404,
                            r#"{"__type":"ResourceNotFoundException","message":"bucket not found"}"#,
                        )
                    }
                    "GetResource" if self.read_succeeds => {
                        self.saw_get_resource.store(true, Ordering::SeqCst);
                        MockResponse::json(
                            200,
                            r#"{"TypeName":"AWS::S3::Bucket","ResourceDescription":{"Identifier":"partial-bucket","Properties":"{}"}}"#,
                        )
                    }
                    "GetResource" => {
                        self.saw_get_resource.store(true, Ordering::SeqCst);
                        MockResponse::json(
                            403,
                            r#"{"__type":"AccessDeniedException","message":"read denied"}"#,
                        )
                    }
                    _ => MockResponse::json(
                        400,
                        format!(
                            r#"{{"__type":"InvalidAction","message":"unexpected action {action}"}}"#
                        ),
                    ),
                }
            })
        }
    }

    async fn provider_with_partial_create_service(
        service: Arc<PartialCreateCloudControlService>,
    ) -> AwsccProvider {
        let mock = MockAws::builder().with_service(service).build();
        let config = mock.sdk_config("us-east-1").await;

        AwsccProvider::from_sdk_config(
            crate::BoundedSdkConfig::for_test(config),
            &super::super::AwsccProviderConfig::default(),
        )
        .await
    }

    struct ErrorTestCreateAttempt;

    struct ErrorTestIssuedCreate {
        identifier: AppliedIdentifier,
    }

    impl CcCreateAttempt for ErrorTestCreateAttempt {
        type Step = ();
        type Verdict = ProviderError;
        type Issued = ErrorTestIssuedCreate;

        fn not_created(self, failure: NotAppliedCreate) -> Self::Verdict {
            failure.into_error()
        }

        fn preserve(self, _token: CcCreateOperation, error: ProviderError) -> Self::Verdict {
            error
        }

        fn issued(self, identifier: AppliedIdentifier, _sent: Sent) -> Self::Issued {
            ErrorTestIssuedCreate { identifier }
        }

        fn pending(
            self,
            _token: CcCreateOperation,
            _sent: Sent,
            _poll_after_secs: u32,
        ) -> Result<Self::Step, Self::Verdict> {
            Ok(())
        }
    }

    impl CcIssuedCreate for ErrorTestIssuedCreate {
        type Step = ();
        type Verdict = ProviderError;

        fn identifier(&self) -> &AppliedIdentifier {
            &self.identifier
        }

        fn succeeded(
            self,
            _identifier: AppliedIdentifier,
            _attributes: BTreeMap<String, Value>,
        ) -> Result<Self::Step, Self::Verdict> {
            Ok(())
        }

        fn partial(
            self,
            _identifier: AppliedIdentifier,
            _attributes: BTreeMap<String, Value>,
            _reason: ProviderError,
            _missing_attributes: NonEmptyAttributeNames,
        ) -> Result<Self::Step, Self::Verdict> {
            Ok(())
        }

        fn identifier_reported(
            self,
            _identifier: RecordableCreateIdentifier,
            _observation: Observation,
            error: ProviderError,
        ) -> Self::Verdict {
            error
        }

        fn no_resource(self, error: ProviderError) -> Self::Verdict {
            error
        }

        fn preserve(self, _token: CcCreateToken, error: ProviderError) -> Self::Verdict {
            error
        }

        fn pending(
            self,
            _token: CcCreateToken,
            _poll_after_secs: u32,
        ) -> Result<Self::Step, Self::Verdict> {
            Ok(())
        }
    }

    fn s3_bucket_resource(tags: Option<Value>) -> Resource {
        let resource = Resource::with_provider("awscc", "s3.Bucket", "invalid_tags", None)
            .with_attribute("bucket_name", test_string("carina-test-invalid-tags"));
        match tags {
            Some(tags) => resource.with_attribute("tags", tags),
            None => resource,
        }
    }

    #[tokio::test]
    async fn create_rejects_non_string_tag_value() {
        let service = PartialCreateCloudControlService::new(true);
        let provider = provider_with_partial_create_service(service.clone()).await;
        let resource =
            s3_bucket_resource(Some(Value::Concrete(ConcreteValue::Map(IndexMap::from([
                (
                    "env".to_string(),
                    Value::Concrete(ConcreteValue::Bool(true)),
                ),
            ])))));

        let error = provider
            .create_step(&resource, ErrorTestCreateAttempt)
            .await
            .expect_err("a non-string tag value must fail before create is sent");

        assert_eq!(error.variant_name(), "invalid_input");
        assert!(
            error
                .clone()
                .into_host_for_test()
                .to_string()
                .contains("`tags`")
        );
        assert!(
            error
                .clone()
                .into_host_for_test()
                .to_string()
                .contains("s3.Bucket")
        );
        assert!(!service.saw_create_resource.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn create_desired_state_omits_absent_or_empty_key_value_list_tags() {
        let provider =
            provider_with_partial_create_service(PartialCreateCloudControlService::new(true)).await;
        let config =
            get_schema_config("s3.Bucket").expect("s3.Bucket schema configuration should exist");
        let resources = [
            ("absent", s3_bucket_resource(None)),
            (
                "empty",
                s3_bucket_resource(Some(Value::Concrete(ConcreteValue::Map(IndexMap::new())))),
            ),
        ];

        for (label, resource) in resources {
            let desired_state = provider
                .create_desired_state(&resource, config)
                .expect("absent or empty tags should be encodable");
            assert!(
                desired_state.get("Tags").is_none(),
                "{label} tags must not emit a Tags property"
            );
        }
    }

    fn ssm_parameter_resource(tags: Option<Value>) -> Resource {
        let resource = Resource::with_provider("awscc", "ssm.Parameter", "invalid_tags", None)
            .with_attribute("name", test_string("/carina/test/invalid-tags"))
            .with_attribute("type", test_string("String"))
            .with_attribute("value", test_string("test"));
        match tags {
            Some(tags) => resource.with_attribute("tags", tags),
            None => resource,
        }
    }

    #[tokio::test]
    async fn create_desired_state_omits_absent_or_empty_map_tags() {
        let provider =
            provider_with_partial_create_service(PartialCreateCloudControlService::new(true)).await;
        let config = get_schema_config("ssm.Parameter")
            .expect("ssm.Parameter schema configuration should exist");
        let resources = [
            ("absent", ssm_parameter_resource(None)),
            (
                "empty",
                ssm_parameter_resource(Some(Value::Concrete(ConcreteValue::Map(IndexMap::new())))),
            ),
        ];

        for (label, resource) in resources {
            let desired_state = provider
                .create_desired_state(&resource, config)
                .expect("absent or empty tags should be encodable");
            assert!(
                desired_state.get("Tags").is_none(),
                "{label} tags must not emit a Tags property"
            );
        }
    }

    #[tokio::test]
    async fn read_resource_accepts_pending_identity_with_applied_identifier() {
        let service = PartialCreateCloudControlService::new(true);
        let provider = provider_with_partial_create_service(service.clone()).await;
        let id = ResourceId::pending_with_provider("awscc", "s3.Bucket", None);
        let identifier = test_identifier("partial-bucket");

        let outcome = provider
            .read_resource(&id, &identifier)
            .await
            .expect("pending identity must not prevent a provider read");

        let ReadOutcome::Found { state } = outcome else {
            panic!("expected the real identifier to be read")
        };
        assert_eq!(state.id(), &id);
        assert!(state.id().identity().is_none());
        assert_eq!(state.identifier(), &identifier);
        assert!(service.saw_get_resource.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn read_resource_still_enforces_initialization_error_for_pending_identity() {
        let service = PartialCreateCloudControlService::new(true);
        let mut provider = provider_with_partial_create_service(service.clone()).await;
        provider.initialized = Err(ProviderError::invalid_input(
            "provider initialization failed",
        ));
        let id = ResourceId::pending_with_provider("awscc", "s3.Bucket", None);
        let identifier = test_identifier("partial-bucket");

        let error = provider
            .read_resource(&id, &identifier)
            .await
            .expect_err("initialization error must still short-circuit provider reads");

        assert_eq!(
            error
                .into_error()
                .clone()
                .into_host_for_test()
                .detail()
                .context()
                .to_string(),
            "provider initialization failed"
        );
        assert!(!service.saw_get_resource.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn read_data_source_reports_unsupported_type_without_managed_read() {
        let service = PartialCreateCloudControlService::new(true);
        let mut provider = provider_with_partial_create_service(service.clone()).await;
        provider.initialized = Err(ProviderError::invalid_input(
            "provider initialization failed",
        ));
        let id = ResourceId::pending_with_provider("awscc", "s3.Bucket", None);

        let error = provider
            .read_data_source_resource(&id)
            .await
            .expect_err("awscc must reject data-source reads");

        assert!(
            error
                .clone()
                .into_host_for_test()
                .to_string()
                .contains("awscc does not provide data sources; requested type s3.Bucket")
        );
        assert!(!service.saw_get_resource.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn create_outcome_preserves_wait_identifier_when_canonicalization_fails() {
        let service = PartialCreateCloudControlService::new(true);
        let provider = provider_with_partial_create_service(service).await;
        let resource = partial_create_bucket_resource();
        let wait_identifier = test_identifier("partial-bucket");
        let mut config = crate::schemas::generated::s3::bucket::s3_bucket_config();
        config.primary_identifier = &[];
        let read_back = ReadOutcome::found(AppliedState::from_identifier(
            resource.id.clone(),
            wait_identifier.clone(),
            HashMap::from([("bucket_name".to_string(), test_string("partial-bucket"))]),
        ));

        let outcome = provider
            .create_completion_from_read(&resource, &config, wait_identifier.clone(), Ok(read_back))
            .await;

        let CreateCompletion::Partial {
            identifier,
            attributes,
            reason,
            missing_attributes: _,
        } = outcome
        else {
            panic!("canonicalization failure must preserve the created resource");
        };
        assert_eq!(identifier, wait_identifier);
        assert_eq!(
            attributes.get("bucket_name"),
            Some(&test_string("partial-bucket"))
        );
        assert!(
            reason
                .clone()
                .into_host_for_test()
                .to_string()
                .contains("empty canonical identifier")
        );
    }

    #[tokio::test]
    async fn create_read_back_does_not_fabricate_unreturned_desired_attribute() {
        let service = PartialCreateCloudControlService::new(true);
        let provider = provider_with_partial_create_service(service).await;
        let resource = partial_create_bucket_resource().with_attribute(
            "object_lock_enabled",
            Value::Concrete(ConcreteValue::Bool(true)),
        );
        let config = crate::schemas::generated::s3::bucket::s3_bucket_config();
        let wait_identifier = test_identifier("partial-bucket");
        let read_back = ReadOutcome::found(AppliedState::from_identifier(
            resource.id.clone(),
            wait_identifier.clone(),
            HashMap::from([("bucket_name".to_string(), test_string("partial-bucket"))]),
        ));

        let outcome = provider
            .create_completion_from_read(&resource, &config, wait_identifier, Ok(read_back))
            .await;

        let CreateCompletion::Success { attributes, .. } = outcome else {
            panic!("complete read-back should produce a successful create");
        };
        assert!(
            !attributes.contains_key("object_lock_enabled"),
            "an attribute omitted by the create read-back must not be fabricated from desired config"
        );
    }

    #[tokio::test]
    async fn read_back_does_not_wait_for_undeclared_required_attributes() {
        let provider =
            provider_with_partial_create_service(PartialCreateCloudControlService::new(true)).await;
        let resource = partial_create_bucket_resource();
        let mut config = crate::schemas::generated::s3::bucket::s3_bucket_config();
        config.schema = ResourceSchema::new("s3.Bucket")
            .attribute(AttributeSchema::required("bucket_name", AttributeType::string()).build())
            .attribute(AttributeSchema::required("future_output", AttributeType::string()).build())
            .validate()
            .expect("test schema must pass admission");
        let identifier = test_identifier("partial-bucket");
        let read = ReadOutcome::found(AppliedState::from_identifier(
            resource.id.clone(),
            identifier.clone(),
            HashMap::from([("bucket_name".into(), test_string("partial-bucket"))]),
        ));
        assert!(matches!(
            provider
                .create_completion_from_read(&resource, &config, identifier, Ok(read))
                .await,
            CreateCompletion::Success { .. }
        ));
    }

    #[tokio::test]
    async fn read_back_missing_undeclared_primary_identifier_uses_dsl_name_without_waiting() {
        let provider =
            provider_with_partial_create_service(PartialCreateCloudControlService::new(true)).await;
        let resource = partial_create_bucket_resource();
        let config = crate::schemas::generated::s3::bucket::s3_bucket_config();
        let identifier = test_identifier("partial-bucket");
        let read = ReadOutcome::found(AppliedState::from_identifier(
            resource.id.clone(),
            identifier.clone(),
            HashMap::new(),
        ));
        let CreateCompletion::Partial {
            missing_attributes, ..
        } = provider
            .create_completion_from_read(&resource, &config, identifier, Ok(read))
            .await
        else {
            panic!("undeclared identity must not start read-back waiting")
        };
        assert_eq!(missing_attributes.as_slice(), ["bucket_name"]);
    }

    #[derive(Clone, Copy, Debug)]
    enum IamRoleReadMode {
        WithRoleName,
        WithoutRoleName,
        NotFound,
    }

    #[derive(Debug)]
    struct IamRoleCreateCloudControlService {
        read_mode: IamRoleReadMode,
        wait_succeeds: bool,
        saw_create_resource: AtomicBool,
        saw_get_resource: AtomicBool,
    }

    impl IamRoleCreateCloudControlService {
        fn new(include_role_name_in_read: bool) -> Arc<Self> {
            let read_mode = if include_role_name_in_read {
                IamRoleReadMode::WithRoleName
            } else {
                IamRoleReadMode::WithoutRoleName
            };
            Self::with_read_mode(read_mode, true)
        }

        fn with_read_mode(read_mode: IamRoleReadMode, wait_succeeds: bool) -> Arc<Self> {
            Arc::new(Self {
                read_mode,
                wait_succeeds,
                saw_create_resource: AtomicBool::new(false),
                saw_get_resource: AtomicBool::new(false),
            })
        }
    }

    impl MockService for IamRoleCreateCloudControlService {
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
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.split('.').next_back())
                    .unwrap_or_default();
                match action {
                    "CreateResource" => {
                        self.saw_create_resource.store(true, Ordering::SeqCst);
                        MockResponse::json(
                            200,
                            r#"{"ProgressEvent":{"RequestToken":"iam-role-token"}}"#,
                        )
                    }
                    "GetResourceRequestStatus" if self.wait_succeeds => MockResponse::json(
                        200,
                        r#"{"ProgressEvent":{"RequestToken":"iam-role-token","OperationStatus":"SUCCESS","Identifier":"flow-log-role"}}"#,
                    ),
                    "GetResourceRequestStatus" => MockResponse::json(
                        200,
                        r#"{"ProgressEvent":{"RequestToken":"iam-role-token","OperationStatus":"FAILED","Identifier":"flow-log-role","StatusMessage":"post-create validation failed"}}"#,
                    ),
                    "GetResource" => {
                        self.saw_get_resource.store(true, Ordering::SeqCst);
                        let properties = match self.read_mode {
                            IamRoleReadMode::WithRoleName => {
                                r#"{"Path":"/service-role/","RoleName":"flow-log-role","RoleId":"AROATESTROLEID"}"#
                            }
                            IamRoleReadMode::WithoutRoleName => {
                                r#"{"Path":"/service-role/","RoleId":"AROATESTROLEID"}"#
                            }
                            IamRoleReadMode::NotFound => {
                                return MockResponse::json(
                                    404,
                                    r#"{"__type":"ResourceNotFoundException","message":"role not found"}"#,
                                );
                            }
                        };
                        MockResponse::json(
                            200,
                            format!(
                                r#"{{"TypeName":"AWS::IAM::Role","ResourceDescription":{{"Identifier":"flow-log-role","Properties":{properties:?}}}}}"#
                            ),
                        )
                    }
                    _ => MockResponse::json(
                        400,
                        format!(
                            r#"{{"__type":"InvalidAction","message":"unexpected action {action}"}}"#
                        ),
                    ),
                }
            })
        }
    }

    #[derive(Debug)]
    struct CallerIdentityService {
        succeeds: bool,
        transient_failures: AtomicUsize,
        saw_get_caller_identity: AtomicBool,
    }

    impl CallerIdentityService {
        fn new() -> Arc<Self> {
            Self::with_result(true)
        }

        fn failing() -> Arc<Self> {
            Self::with_result(false)
        }

        fn with_result(succeeds: bool) -> Arc<Self> {
            Arc::new(Self {
                succeeds,
                transient_failures: AtomicUsize::new(0),
                saw_get_caller_identity: AtomicBool::new(false),
            })
        }

        fn transient() -> Arc<Self> {
            Arc::new(Self {
                succeeds: true,
                transient_failures: AtomicUsize::new(3),
                saw_get_caller_identity: AtomicBool::new(false),
            })
        }
    }

    impl MockService for CallerIdentityService {
        fn service_name(&self) -> &str {
            "sts"
        }

        fn url_patterns(&self) -> Vec<&str> {
            vec![
                r"https?://sts\..*\.amazonaws\.com",
                r"https?://sts\.amazonaws\.com",
            ]
        }

        fn handle(
            &self,
            _request: MockRequest,
        ) -> Pin<Box<dyn Future<Output = MockResponse> + Send + '_>> {
            Box::pin(async move {
                self.saw_get_caller_identity.store(true, Ordering::SeqCst);
                if self
                    .transient_failures
                    .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
                    .is_ok()
                {
                    return MockResponse::xml(
                        503,
                        r#"<ErrorResponse xmlns="https://sts.amazonaws.com/doc/2011-06-15/"><Error><Type>Receiver</Type><Code>ServiceUnavailable</Code><Message>synthesis temporarily unavailable</Message></Error><RequestId>transient-sts</RequestId></ErrorResponse>"#,
                    );
                }
                if !self.succeeds {
                    return MockResponse::xml(
                        403,
                        r#"<ErrorResponse xmlns="https://sts.amazonaws.com/doc/2011-06-15/">
  <Error>
    <Type>Sender</Type>
    <Code>AccessDenied</Code>
    <Message>synthesis denied</Message>
  </Error>
  <RequestId>00000000-0000-0000-0000-000000000000</RequestId>
</ErrorResponse>"#,
                    );
                }
                MockResponse::xml(
                    200,
                    r#"<GetCallerIdentityResponse xmlns="https://sts.amazonaws.com/doc/2011-06-15/">
  <GetCallerIdentityResult>
    <Arn>arn:aws-us-gov:iam::123456789012:user/test</Arn>
    <UserId>AIDATESTUSER</UserId>
    <Account>123456789012</Account>
  </GetCallerIdentityResult>
  <ResponseMetadata>
    <RequestId>00000000-0000-0000-0000-000000000000</RequestId>
  </ResponseMetadata>
</GetCallerIdentityResponse>"#,
                )
            })
        }
    }

    async fn provider_with_iam_role_create_service(
        cloudcontrol: Arc<IamRoleCreateCloudControlService>,
        sts: Arc<CallerIdentityService>,
    ) -> AwsccProvider {
        let mock = MockAws::builder()
            .with_service(cloudcontrol)
            .with_service(sts)
            .build();
        let config = mock.sdk_config("us-gov-west-1").await;

        AwsccProvider::from_sdk_config(
            crate::BoundedSdkConfig::for_test(config),
            &super::super::AwsccProviderConfig::default(),
        )
        .await
    }

    #[derive(Debug)]
    struct PartialUpdateCloudControlService {
        wait_succeeds: bool,
        read_succeeds: bool,
        read_not_found: bool,
        read_properties: &'static str,
        saw_update_resource: AtomicBool,
        saw_get_resource: AtomicBool,
        update_request_body: Mutex<Option<String>>,
    }

    impl PartialUpdateCloudControlService {
        fn new(wait_succeeds: bool, read_succeeds: bool) -> Arc<Self> {
            Arc::new(Self {
                wait_succeeds,
                read_succeeds,
                read_not_found: false,
                read_properties: r#"{"Tags":[{"Key":"env","Value":"prod"}]}"#,
                saw_update_resource: AtomicBool::new(false),
                saw_get_resource: AtomicBool::new(false),
                update_request_body: Mutex::new(None),
            })
        }

        fn with_read_properties(wait_succeeds: bool, read_properties: &'static str) -> Arc<Self> {
            Arc::new(Self {
                wait_succeeds,
                read_succeeds: true,
                read_not_found: false,
                read_properties,
                saw_update_resource: AtomicBool::new(false),
                saw_get_resource: AtomicBool::new(false),
                update_request_body: Mutex::new(None),
            })
        }

        fn with_not_found(wait_succeeds: bool) -> Arc<Self> {
            Arc::new(Self {
                wait_succeeds,
                read_succeeds: false,
                read_not_found: true,
                read_properties: "{}",
                saw_update_resource: AtomicBool::new(false),
                saw_get_resource: AtomicBool::new(false),
                update_request_body: Mutex::new(None),
            })
        }
    }

    impl MockService for PartialUpdateCloudControlService {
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
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.split('.').next_back())
                    .unwrap_or_default();
                match action {
                    "UpdateResource" => {
                        self.saw_update_resource.store(true, Ordering::SeqCst);
                        *self
                            .update_request_body
                            .lock()
                            .expect("update request body lock poisoned") =
                            Some(String::from_utf8_lossy(&request.body).into_owned());
                        MockResponse::json(
                            200,
                            r#"{"ProgressEvent":{"RequestToken":"update-token-1"}}"#,
                        )
                    }
                    "GetResourceRequestStatus" if self.wait_succeeds => MockResponse::json(
                        200,
                        r#"{"ProgressEvent":{"RequestToken":"update-token-1","OperationStatus":"SUCCESS","Identifier":"partial-bucket"}}"#,
                    ),
                    "GetResourceRequestStatus" => MockResponse::json(
                        200,
                        r#"{"ProgressEvent":{"RequestToken":"update-token-1","OperationStatus":"FAILED","Identifier":"partial-bucket","StatusMessage":"post-update read denied"}}"#,
                    ),
                    "GetResource" if self.read_not_found => {
                        self.saw_get_resource.store(true, Ordering::SeqCst);
                        MockResponse::json(
                            404,
                            r#"{"__type":"ResourceNotFoundException","message":"bucket not found"}"#,
                        )
                    }
                    "GetResource" if self.read_succeeds => {
                        self.saw_get_resource.store(true, Ordering::SeqCst);
                        MockResponse::json(
                            200,
                            format!(
                                r#"{{"TypeName":"AWS::S3::Bucket","ResourceDescription":{{"Identifier":"partial-bucket","Properties":{:?}}}}}"#,
                                self.read_properties
                            ),
                        )
                    }
                    "GetResource" => {
                        self.saw_get_resource.store(true, Ordering::SeqCst);
                        MockResponse::json(
                            403,
                            r#"{"__type":"AccessDeniedException","message":"read denied"}"#,
                        )
                    }
                    _ => MockResponse::json(
                        400,
                        format!(
                            r#"{{"__type":"InvalidAction","message":"unexpected action {action}"}}"#
                        ),
                    ),
                }
            })
        }
    }

    async fn provider_with_partial_update_service(
        service: Arc<PartialUpdateCloudControlService>,
    ) -> AwsccProvider {
        let mock = MockAws::builder().with_service(service).build();
        let config = mock.sdk_config("us-east-1").await;

        AwsccProvider::from_sdk_config(
            crate::BoundedSdkConfig::for_test(config),
            &super::super::AwsccProviderConfig::default(),
        )
        .await
    }

    fn partial_update_bucket_state() -> State {
        State::existing(
            ResourceId::with_provider_identity("awscc", "s3.Bucket", "partial_bucket", None),
            HashMap::from([(
                "bucket_name".to_string(),
                Value::Concrete(ConcreteValue::String("partial-bucket".to_string().into())),
            )]),
        )
        .with_identifier("partial-bucket")
    }

    fn partial_update_bucket_patch() -> UpdatePatch {
        let mut tags = indexmap::IndexMap::new();
        tags.insert(
            "env".to_string(),
            Value::Concrete(ConcreteValue::String("prod".to_string().into())),
        );
        UpdatePatch {
            ops: vec![PatchOp::Replace {
                key: "tags".to_string(),
                value: Value::Concrete(ConcreteValue::Map(tags)),
            }],
        }
    }

    fn persisted_secret_snapshot() -> SnapshotValue {
        let digest = concat!(
            "$argon2id$v=19$m=19456,t=2,p=1$MDEyMzQ1Njc4OWFiY2RlZg$",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"
        );
        SnapshotValue::redacted(
            carina_core::resource::RedactedSecretHash::from_encoded_digest(digest)
                .expect("valid persisted secret digest"),
        )
    }

    // The process and WASM adapter in af3d9ff merges post-patch persisted state
    // only after the provider has classified the read-back and its omissions.
    fn persisted_update_attributes(
        outcome: &UpdateOutcome,
        from: &State<impl StateValueLeaf>,
        patch: &UpdatePatch,
    ) -> BTreeMap<String, proto::PersistedValue> {
        let request = proto::UpdateRequest {
            from: protocol_convert::try_state_to_persisted_protocol(&from.to_snapshot()).unwrap(),
            patch: protocol_convert::try_update_patch_to_protocol(patch).unwrap(),
        };
        match protocol_convert::try_update_outcome_to_protocol(outcome, request.state_after_patch())
            .unwrap()
        {
            proto::UpdateOutcome::Success { state }
            | proto::UpdateOutcome::PartialSuccess { state, .. } => state.attributes,
        }
    }

    /// carina#4227: tags-only updates must never materialize unrelated historical
    /// secrets, including when the final read omits those inputs and old outputs.
    #[tokio::test]
    async fn update_preserves_untouched_secret_snapshot_in_persisted_state() {
        for read_succeeds in [true, false] {
            let service = PartialUpdateCloudControlService::new(true, read_succeeds);
            let provider = provider_with_partial_update_service(service.clone()).await;
            let mut from = partial_update_bucket_state().to_snapshot();
            let secret = persisted_secret_snapshot();
            assert!(secret.to_value_at("notification_configuration").is_err());
            from.attributes
                .insert("notification_configuration".into(), secret.clone());
            from.attributes.insert(
                "access_control".into(),
                test_string("Private").to_snapshot(),
            );
            from.attributes.insert(
                "arn".into(),
                test_string("arn:aws:s3:::stale-output").to_snapshot(),
            );
            let patch = partial_update_bucket_patch();

            let outcome = provider
                .update_with_final_read_back(
                    from.id.clone(),
                    &test_identifier("partial-bucket"),
                    &from,
                    &patch,
                )
                .await
                .expect("an unrelated persisted secret must not prevent update");
            let state = match outcome.kind() {
                UpdateOutcomeKind::Success { state } => {
                    assert!(read_succeeds);
                    state
                }
                UpdateOutcomeKind::PartialSuccess { state, .. } => {
                    assert!(!read_succeeds);
                    state
                }
            };
            if read_succeeds {
                assert!(
                    !state
                        .attributes()
                        .contains_key("notification_configuration")
                );
                assert!(!state.attributes().contains_key("access_control"));
                assert!(!state.attributes().contains_key("arn"));
            } else {
                // af3d9ff keeps the complete post-patch fallback when no read
                // was available, including historical outputs and secrets.
                let mut expected = from.attributes.clone();
                expected.insert(
                    "tags".into(),
                    Value::Concrete(ConcreteValue::Map(IndexMap::from([(
                        "env".into(),
                        test_string("prod"),
                    )])))
                    .to_snapshot(),
                );
                assert_eq!(state.attributes(), &expected);
            }
            let persisted = persisted_update_attributes(&outcome, &from, &patch);
            let historical =
                protocol_convert::try_core_to_protocol_persisted_value_map(&from.attributes)
                    .unwrap();
            for key in ["notification_configuration", "access_control", "arn"] {
                assert_eq!(persisted.get(key), historical.get(key));
            }
            let request: serde_json::Value = serde_json::from_str(
                service
                    .update_request_body
                    .lock()
                    .unwrap()
                    .as_deref()
                    .unwrap(),
            )
            .unwrap();
            let sent_patch: serde_json::Value =
                serde_json::from_str(request["PatchDocument"].as_str().unwrap()).unwrap();
            assert_eq!(
                sent_patch,
                json!([{"op": "add", "path": "/Tags", "value": [{"Key": "env", "Value": "prod"}]}])
            );
        }
    }

    #[tokio::test]
    async fn update_read_back_matches_main_for_secret_bearing_objects() {
        for (returns_metadata, read_properties) in [
            (false, r#"{"Tags":[{"Key":"env","Value":"prod"}]}"#),
            (
                true,
                r#"{"Tags":[{"Key":"env","Value":"prod"}],"MetadataTableConfiguration":{"S3TablesDestination":{"TableBucketArn":"arn:aws:s3tables:us-east-1:123456789012:bucket/metadata","TableName":"observed"}}}"#,
            ),
        ] {
            let service =
                PartialUpdateCloudControlService::with_read_properties(true, read_properties);
            let provider = provider_with_partial_update_service(service).await;
            let mut from = partial_update_bucket_state().to_snapshot();
            let historical = SnapshotValue::Concrete(ConcreteValue::Map(IndexMap::from([(
                "s3_tables_destination".into(),
                SnapshotValue::Concrete(ConcreteValue::Map(IndexMap::from([
                    ("table_name".into(), persisted_secret_snapshot()),
                    (
                        "table_bucket_arn".into(),
                        test_string("arn:aws:s3tables:us-east-1:123456789012:bucket/metadata")
                            .to_snapshot(),
                    ),
                    (
                        "table_arn".into(),
                        test_string(
                            "arn:aws:s3tables:us-east-1:123456789012:bucket/metadata/table/stale",
                        )
                        .to_snapshot(),
                    ),
                    (
                        "table_namespace".into(),
                        test_string("aws_s3_metadata").to_snapshot(),
                    ),
                ]))),
            )])));
            assert!(historical.contains_secret_hash());
            from.attributes
                .insert("metadata_table_configuration".into(), historical.clone());
            let identifier = test_identifier("partial-bucket");
            let patch = partial_update_bucket_patch();
            let ReadOutcome::Found { state: observed } =
                provider.read_resource(&from.id, &identifier).await.unwrap()
            else {
                panic!("expected a successful read-back")
            };
            assert_eq!(
                observed
                    .attributes()
                    .contains_key("metadata_table_configuration"),
                returns_metadata
            );
            let outcome = provider
                .update_with_final_read_back(from.id.clone(), &identifier, &from, &patch)
                .await
                .unwrap();
            let UpdateOutcomeKind::Success { state } = outcome.kind() else {
                panic!("tags-only update must succeed")
            };
            // af3d9ff's native outcome contains only the read-back. Retaining a
            // whole secret-bearing object here resurrects its nested outputs.
            assert_eq!(state.attributes(), observed.attributes());
            assert!(
                state
                    .attributes()
                    .get("metadata_table_configuration")
                    .and_then(|value| value.get("s3_tables_destination"))
                    .and_then(|value| value.get("table_arn"))
                    .is_none()
            );

            let persisted = persisted_update_attributes(&outcome, &from, &patch);
            let key = "metadata_table_configuration";
            if let Some(observed) = observed.attributes().get(key) {
                // The boundary merge is shallow: a returned root replaces the
                // entire historical object, including its omitted table_arn.
                let expected =
                    protocol_convert::try_core_to_protocol_persisted_value_map(&BTreeMap::from([
                        (key.into(), observed.clone()),
                    ]))
                    .unwrap();
                assert_eq!(persisted.get(key), expected.get(key));
            } else {
                // An entirely absent root is retained at the boundary, exactly
                // like arn; af3d9ff does not prune its historical children.
                let expected =
                    protocol_convert::try_core_to_protocol_persisted_value_map(&BTreeMap::from([
                        (key.into(), historical),
                    ]))
                    .unwrap();
                assert_eq!(persisted.get(key), expected.get(key));
            }
        }
    }

    #[test]
    fn consumed_create_read_back_attribute_retains_typed_secret_error() {
        let id = partial_update_bucket_state().id;
        let error = create_read_back_values(
            &id,
            BTreeMap::from([("bucket_name".into(), persisted_secret_snapshot())]),
        )
        .expect_err("a consumed attribute must report an unavailable secret");
        assert!(
            error
                .detail()
                .cause()
                .unwrap()
                .as_cause()
                .matches_for_test::<carina_core::resource::UnavailableSecretError>(|cause| cause
                    .path()
                    == format!("{}.bucket_name", partial_update_bucket_state().id))
        );
    }

    fn create_only_bucket_name_patch() -> UpdatePatch {
        let mut patch = partial_update_bucket_patch();
        patch.ops.insert(
            0,
            PatchOp::Replace {
                key: "bucket_name".to_string(),
                value: Value::Concrete(ConcreteValue::String("renamed-bucket".to_string().into())),
            },
        );
        patch
    }

    fn empty_tags_patch() -> UpdatePatch {
        UpdatePatch {
            ops: vec![PatchOp::Replace {
                key: "tags".to_string(),
                value: Value::Concrete(ConcreteValue::Map(IndexMap::new())),
            }],
        }
    }

    fn object_lock_enabled_patch() -> UpdatePatch {
        UpdatePatch {
            ops: vec![PatchOp::Add {
                key: "object_lock_enabled".to_string(),
                value: Value::Concrete(ConcreteValue::Bool(true)),
            }],
        }
    }

    fn replace_object_lock_enabled_patch() -> UpdatePatch {
        UpdatePatch {
            ops: vec![PatchOp::Replace {
                key: "object_lock_enabled".to_string(),
                value: Value::Concrete(ConcreteValue::Bool(true)),
            }],
        }
    }

    fn access_control_patch() -> UpdatePatch {
        UpdatePatch {
            ops: vec![PatchOp::Add {
                key: "access_control".to_string(),
                value: Value::Concrete(ConcreteValue::String("private".to_string().into())),
            }],
        }
    }

    #[tokio::test]
    async fn update_resource_returns_partial_success_when_successful_update_drops_patched_attribute()
     {
        let service = PartialUpdateCloudControlService::new(true, true);
        let provider = provider_with_partial_update_service(service.clone()).await;
        let from = partial_update_bucket_state();
        let patch = object_lock_enabled_patch();

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &patch,
            )
            .await
            .expect("update should return a partial outcome");

        let UpdateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.kind() else {
            panic!("expected partial success when read-back omits a patched attribute");
        };
        assert!(service.saw_update_resource.load(Ordering::SeqCst));
        assert!(service.saw_get_resource.load(Ordering::SeqCst));
        assert!(
            !state.attributes().contains_key("object_lock_enabled"),
            "an unconfirmed patched value must not be fabricated into state"
        );
        assert_eq!(
            diagnostic.missing_attributes(),
            &["object_lock_enabled".to_string()]
        );
        assert_eq!(
            diagnostic.clone().into_host_for_test().reason().to_string(),
            "Cloud Control reported success, but the post-update read-back does not contain patched attributes: object_lock_enabled"
        );
    }

    #[tokio::test]
    async fn update_resource_reports_unsent_create_only_attribute_as_partial_success() {
        for (read_properties, expected_bucket_name, label) in [
            (r#"{"Tags":[{"Key":"env","Value":"prod"}]}"#, None, "absent"),
            (
                r#"{"BucketName":"partial-bucket","Tags":[{"Key":"env","Value":"prod"}]}"#,
                Some("partial-bucket"),
                "present with its old value",
            ),
        ] {
            let service =
                PartialUpdateCloudControlService::with_read_properties(true, read_properties);
            let provider = provider_with_partial_update_service(service.clone()).await;
            let from = partial_update_bucket_state();
            let patch = create_only_bucket_name_patch();

            let outcome = provider
                .update_with_final_read_back(
                    from.id.clone(),
                    &test_identifier("partial-bucket"),
                    &from,
                    &patch,
                )
                .await
                .expect("an unsent requested update should return a partial outcome");

            let UpdateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.kind() else {
                panic!("expected partial success when the create-only value is {label}");
            };
            assert!(service.saw_update_resource.load(Ordering::SeqCst));
            assert_eq!(
                diagnostic.missing_attributes(),
                &["bucket_name".to_string()]
            );
            assert_eq!(
                diagnostic.clone().into_host_for_test().reason().to_string(),
                "update attributes were not sent to Cloud Control (schema marks the attribute read-only/create-only or the value is not convertible): bucket_name"
            );
            let actual_bucket_name = state.attributes().get("bucket_name").and_then(|value| {
                let Value::Concrete(ConcreteValue::String(name)) = value else {
                    return None;
                };
                Some(name.expose_plaintext())
            });
            assert_eq!(
                actual_bucket_name, expected_bucket_name,
                "read-back must remain honest when the create-only value is {label}"
            );
            assert_ne!(
                state.attributes().get("bucket_name"),
                Some(&Value::Concrete(ConcreteValue::String(
                    "renamed-bucket".to_string().into()
                )))
            );
        }
    }

    #[tokio::test]
    async fn update_resource_returns_success_when_read_back_confirms_patched_attribute() {
        let service = PartialUpdateCloudControlService::with_read_properties(
            true,
            r#"{"ObjectLockEnabled":true}"#,
        );
        let provider = provider_with_partial_update_service(service).await;
        let from = partial_update_bucket_state();
        let patch = object_lock_enabled_patch();

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &patch,
            )
            .await
            .expect("update should succeed");

        let UpdateOutcomeKind::Success { state } = outcome.kind() else {
            panic!("expected success when read-back confirms the patched attribute");
        };
        assert_eq!(
            state.attributes().get("object_lock_enabled"),
            Some(&Value::Concrete(ConcreteValue::Bool(true)))
        );
    }

    #[tokio::test]
    async fn update_resource_returns_success_when_failed_handler_read_back_has_old_patched_value() {
        let service = PartialUpdateCloudControlService::with_read_properties(
            false,
            r#"{"ObjectLockEnabled":false}"#,
        );
        let provider = provider_with_partial_update_service(service).await;
        let mut from = partial_update_bucket_state();
        from.attributes.insert(
            "object_lock_enabled".to_string(),
            Value::Concrete(ConcreteValue::Bool(false)),
        );
        let patch = replace_object_lock_enabled_patch();

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &patch,
            )
            .await
            .expect("confirmed read-back should preserve pre-existing success behavior");

        let UpdateOutcomeKind::Success { state } = outcome.kind() else {
            panic!("expected success when the patched attribute is present in read-back");
        };
        assert_eq!(
            state.attributes().get("object_lock_enabled"),
            Some(&Value::Concrete(ConcreteValue::Bool(false))),
            "the read-back value must win even when it differs from the patch"
        );
    }

    #[tokio::test]
    async fn update_read_back_does_not_fabricate_patched_write_only_attribute() {
        let service = PartialUpdateCloudControlService::new(true, true);
        let provider = provider_with_partial_update_service(service).await;
        let from = partial_update_bucket_state();
        let patch = access_control_patch();

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &patch,
            )
            .await
            .expect("update should succeed");

        let UpdateOutcomeKind::Success { state } = outcome.kind() else {
            panic!("expected success for an absent patched write-only attribute");
        };
        assert!(
            !state.attributes().contains_key("access_control"),
            "a write-only attribute omitted by the read-back must remain absent"
        );
    }

    #[tokio::test]
    async fn update_read_back_does_not_fabricate_unreturned_desired_attribute() {
        let service = PartialUpdateCloudControlService::new(true, true);
        let provider = provider_with_partial_update_service(service).await;
        let mut from = partial_update_bucket_state();
        from.attributes.insert(
            "object_lock_enabled".to_string(),
            Value::Concrete(ConcreteValue::Bool(false)),
        );
        let patch = partial_update_bucket_patch();

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &patch,
            )
            .await
            .expect("update should succeed");

        let UpdateOutcomeKind::Success { state } = outcome.kind() else {
            panic!("expected success when only an unpatched attribute is absent");
        };
        assert!(
            !state.attributes().contains_key("object_lock_enabled"),
            "an attribute omitted by the update read-back must not be fabricated from desired config"
        );
    }

    #[tokio::test]
    async fn update_read_back_preserves_unpatched_redacted_secret_without_sending_digest() {
        let service = PartialUpdateCloudControlService::new(true, true);
        let provider = provider_with_partial_update_service(service.clone()).await;
        let mut from = partial_update_bucket_state().to_snapshot();
        let secret = Value::Deferred(DeferredValue::Secret(
            Box::new(Value::Concrete(ConcreteValue::String(
                "stored-write-only-secret".into(),
            )))
            .into(),
        ));
        let redacted = carina_core::value::redact_secrets_in_value(&secret)
            .expect("redact saved-state placeholder");
        let digest = redacted
            .secret_hash()
            .expect("expected a redacted secret")
            .encoded_digest();
        from.attributes
            .insert("access_control".to_string(), redacted.clone());

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &partial_update_bucket_patch(),
            )
            .await
            .expect("update should succeed");

        let UpdateOutcomeKind::Success { state } = outcome.kind() else {
            panic!("expected success when an unpatched secret is absent from read-back");
        };
        assert!(!state.attributes().contains_key("access_control"));
        let persisted =
            persisted_update_attributes(&outcome, &from, &partial_update_bucket_patch());
        assert_eq!(
            persisted.get("access_control"),
            Some(&proto::PersistedValue::RedactedSecret(digest.clone()))
        );

        let request_body = service
            .update_request_body
            .lock()
            .expect("update request body lock poisoned")
            .clone()
            .expect("CloudControl update request should be captured");
        assert!(
            !request_body.contains(&digest),
            "persisted redacted-secret digests must never be sent to CloudControl"
        );
        assert!(
            !request_body.contains("AccessControl"),
            "an unpatched persisted attribute must not enter the patch document"
        );
    }

    #[tokio::test]
    async fn update_resource_returns_success_when_unset_attribute_is_absent_from_read_back() {
        let service = PartialUpdateCloudControlService::new(true, true);
        let provider = provider_with_partial_update_service(service).await;
        let mut from = partial_update_bucket_state();
        from.attributes.insert(
            "object_lock_enabled".to_string(),
            Value::Concrete(ConcreteValue::Bool(true)),
        );
        let patch = UpdatePatch {
            ops: vec![PatchOp::Remove {
                key: "object_lock_enabled".to_string(),
            }],
        };

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &patch,
            )
            .await
            .expect("unset update should succeed");

        let UpdateOutcomeKind::Success { state } = outcome.kind() else {
            panic!("expected success when the removed attribute is absent");
        };
        assert!(
            !state.attributes().contains_key("object_lock_enabled"),
            "removed attribute must remain absent"
        );
    }

    #[tokio::test]
    async fn update_resource_returns_partial_success_when_failed_update_read_back_omits_patched_attribute()
     {
        let service = PartialUpdateCloudControlService::new(false, true);
        let provider = provider_with_partial_update_service(service).await;
        let from = partial_update_bucket_state();
        let patch = object_lock_enabled_patch();

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &patch,
            )
            .await
            .expect("update should return a partial outcome");

        let UpdateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.kind() else {
            panic!("expected partial success when read-back omits a patched attribute");
        };
        assert!(!state.attributes().contains_key("object_lock_enabled"));
        assert_eq!(
            diagnostic.missing_attributes(),
            &["object_lock_enabled".to_string()]
        );
        assert_eq!(
            diagnostic.clone().into_host_for_test().reason().to_string(),
            "handler failed: post-update read denied; the post-update read-back does not contain patched attributes: object_lock_enabled"
        );
    }

    #[tokio::test]
    async fn update_resource_returns_success_when_wait_success() {
        let service = PartialUpdateCloudControlService::new(true, true);
        let provider = provider_with_partial_update_service(service.clone()).await;
        let from = partial_update_bucket_state();
        let patch = partial_update_bucket_patch();

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &patch,
            )
            .await
            .expect("update should succeed");

        let UpdateOutcomeKind::Success { state } = outcome.kind() else {
            panic!("expected success when wait succeeds");
        };
        assert!(service.saw_update_resource.load(Ordering::SeqCst));
        assert!(service.saw_get_resource.load(Ordering::SeqCst));
        assert_eq!(state.identifier().as_str(), "partial-bucket");
        assert!(state.attributes().contains_key("tags"));
    }

    #[tokio::test]
    async fn update_resource_returns_success_when_clearing_all_tags() {
        let service = PartialUpdateCloudControlService::with_read_properties(true, r#"{}"#);
        let provider = provider_with_partial_update_service(service).await;
        let from = partial_update_bucket_state();
        let patch = empty_tags_patch();

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &patch,
            )
            .await
            .expect("clearing all tags should succeed");

        let UpdateOutcomeKind::Success { state } = outcome.kind() else {
            panic!("expected success when read-back omits the cleared tags property");
        };
        assert_eq!(
            state.attributes().get("tags"),
            Some(&Value::Concrete(ConcreteValue::Map(IndexMap::new())))
        );
    }

    #[tokio::test]
    async fn read_resource_canonicalizes_missing_or_empty_tags_to_empty_map() {
        for (read_properties, label) in [(r#"{}"#, "missing"), (r#"{"Tags":[]}"#, "empty")] {
            let service =
                PartialUpdateCloudControlService::with_read_properties(true, read_properties);
            let provider = provider_with_partial_update_service(service).await;
            let identifier = test_identifier("partial-bucket");

            let outcome = provider
                .read_resource(
                    &ResourceId::with_provider_identity(
                        "awscc",
                        "s3.Bucket",
                        "partial_bucket",
                        None,
                    ),
                    &identifier,
                )
                .await
                .expect("read should succeed");
            let ReadOutcome::Found { state } = outcome else {
                panic!("expected the bucket to be found")
            };

            assert_eq!(
                state.attributes().get("tags"),
                Some(&Value::Concrete(ConcreteValue::Map(IndexMap::new()))),
                "{label} Tags must use the canonical empty-map shape"
            );
        }
    }

    #[tokio::test]
    async fn read_resource_maps_hosted_zone_tags_to_tags() {
        let config = get_schema_config("route53.HostedZone")
            .expect("route53.HostedZone schema should exist");
        assert_eq!(
            config.tags.as_ref().unwrap().provider_name,
            "HostedZoneTags"
        );
        assert_eq!(
            config.schema.as_schema().attributes()["tags"].provider_name(),
            Some("HostedZoneTags")
        );

        for (read_properties, label, expected) in [
            (r#"{}"#, "missing", IndexMap::new()),
            (
                r#"{"Tags":[{"Key":"env","Value":"prod"}]}"#,
                "unrelated Tags",
                IndexMap::new(),
            ),
            (
                r#"{"HostedZoneTags":[{"Key":"env","Value":"prod"}]}"#,
                "present",
                IndexMap::from([("env".to_string(), test_string("prod"))]),
            ),
            (
                r#"{"HostedZoneTags":[{"Key":"env","Value":"prod"}],"Tags":[{"Key":"env","Value":"wrong"}]}"#,
                "both wire keys",
                IndexMap::from([("env".to_string(), test_string("prod"))]),
            ),
        ] {
            let service =
                PartialUpdateCloudControlService::with_read_properties(true, read_properties);
            let provider = provider_with_partial_update_service(service).await;
            let identifier = test_identifier("Z123456789");

            let outcome = provider
                .read_resource(
                    &ResourceId::with_provider_identity(
                        "awscc",
                        "route53.HostedZone",
                        "hosted_zone",
                        None,
                    ),
                    &identifier,
                )
                .await
                .expect("read should succeed");
            let ReadOutcome::Found { state } = outcome else {
                panic!("expected the hosted zone to be found")
            };

            assert!(
                !state.attributes().contains_key("hosted_zone_tags"),
                "{label} must use the canonical DSL tag name"
            );
            assert_eq!(
                state.attributes().get("tags"),
                Some(&Value::Concrete(ConcreteValue::Map(expected)).to_snapshot()),
                "{label}"
            );
        }
    }

    fn assert_structured_partial_read_error(reason: &str, status_message: &str) {
        assert!(
            reason.contains("read error: Failed to get resource"),
            "unexpected partial-success reason: {reason}"
        );
        assert!(
            reason.contains(status_message),
            "handler failure was discarded: {reason}"
        );
        for expected in [
            "operation: cloudcontrol.GetResource",
            "status: 403 AccessDeniedException",
            "resource type AWS::S3::Bucket, identifier partial-bucket",
            "read denied",
        ] {
            assert!(
                reason.contains(expected),
                "partial-success reason lost `{expected}`: {reason}"
            );
        }
    }

    #[tokio::test]
    async fn update_resource_returns_partial_success_when_failed_identifier_read_fails() {
        let service = PartialUpdateCloudControlService::new(false, false);
        let provider = provider_with_partial_update_service(service.clone()).await;
        let from = partial_update_bucket_state();
        let patch = partial_update_bucket_patch();

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &patch,
            )
            .await
            .expect("update should return a partial outcome instead of error");

        let UpdateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.kind() else {
            panic!("expected partial success when post-update read fails");
        };
        assert!(service.saw_update_resource.load(Ordering::SeqCst));
        assert!(
            service.saw_get_resource.load(Ordering::SeqCst),
            "provider must retry read with the identifier from failed progress"
        );
        assert_eq!(state.identifier().as_str(), "partial-bucket");
        assert_eq!(state.attributes(), &post_update_attributes(&from, &patch));

        assert_structured_partial_read_error(
            diagnostic
                .clone()
                .into_host_for_test()
                .reason()
                .to_string()
                .as_str(),
            "post-update read denied",
        );
        assert_eq!(
            diagnostic.missing_attributes(),
            schema_attribute_names("s3.Bucket")
        );
    }

    #[tokio::test]
    async fn update_resource_preserves_identifier_when_read_back_is_not_found() {
        let service = PartialUpdateCloudControlService::with_not_found(true);
        let provider = provider_with_partial_update_service(service.clone()).await;
        let from = partial_update_bucket_state();
        let identifier = test_identifier("partial-bucket");
        let patch = partial_update_bucket_patch();

        let outcome = provider
            .update_with_final_read_back(from.id.clone(), &identifier, &from, &patch)
            .await
            .expect("update should return a partial outcome instead of losing its identifier");

        let UpdateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.kind() else {
            panic!("expected partial success when post-update read returns not_found");
        };
        assert!(service.saw_update_resource.load(Ordering::SeqCst));
        assert!(service.saw_get_resource.load(Ordering::SeqCst));
        assert_eq!(state.identifier(), &identifier);
        assert_eq!(state.attributes(), &post_update_attributes(&from, &patch));

        assert_eq!(
            diagnostic.missing_attributes(),
            schema_attribute_names("s3.Bucket")
        );
        assert_eq!(
            diagnostic.clone().into_host_for_test().reason().to_string(),
            "post-update read-back did not find the updated resource"
        );
    }

    #[tokio::test]
    async fn update_resource_preserves_identifier_when_failed_wait_read_back_is_not_found() {
        let service = PartialUpdateCloudControlService::with_not_found(false);
        let provider = provider_with_partial_update_service(service.clone()).await;
        let from = partial_update_bucket_state();
        let identifier = test_identifier("partial-bucket");
        let patch = partial_update_bucket_patch();

        let outcome = provider
            .update_with_final_read_back(from.id.clone(), &identifier, &from, &patch)
            .await
            .expect("update should return a partial outcome instead of losing its identifier");

        let UpdateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.kind() else {
            panic!("expected partial success when failed-update read-back returns not_found");
        };
        assert!(service.saw_update_resource.load(Ordering::SeqCst));
        assert!(service.saw_get_resource.load(Ordering::SeqCst));
        assert_eq!(state.identifier(), &identifier);
        assert_eq!(state.attributes(), &post_update_attributes(&from, &patch));

        assert_eq!(
            diagnostic.missing_attributes(),
            schema_attribute_names("s3.Bucket")
        );
        assert!(
            diagnostic
                .clone()
                .into_host_for_test()
                .reason()
                .to_string()
                .contains("handler failed: post-update read denied")
        );
        assert!(
            diagnostic
                .clone()
                .into_host_for_test()
                .reason()
                .to_string()
                .contains("post-update read-back did not find the updated resource")
        );
    }

    #[tokio::test]
    async fn update_resource_preserves_identifier_when_successful_wait_read_back_fails() {
        let service = PartialUpdateCloudControlService::new(true, false);
        let provider = provider_with_partial_update_service(service.clone()).await;
        let from = partial_update_bucket_state();
        let identifier = test_identifier("partial-bucket");
        let patch = partial_update_bucket_patch();

        let outcome = provider
            .update_with_final_read_back(from.id.clone(), &identifier, &from, &patch)
            .await
            .expect("update should return a partial outcome instead of losing its identifier");

        let UpdateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.kind() else {
            panic!("expected partial success when post-update read fails");
        };
        assert!(service.saw_update_resource.load(Ordering::SeqCst));
        assert!(service.saw_get_resource.load(Ordering::SeqCst));
        assert_eq!(state.identifier(), &identifier);
        assert_eq!(state.attributes(), &post_update_attributes(&from, &patch));

        assert_eq!(
            diagnostic.missing_attributes(),
            schema_attribute_names("s3.Bucket")
        );
        assert!(
            diagnostic
                .clone()
                .into_host_for_test()
                .reason()
                .to_string()
                .starts_with("read error: Failed to get resource")
        );
    }

    #[tokio::test]
    async fn update_resource_read_error_retains_request_attributes_and_schema_missing_names() {
        let service = PartialUpdateCloudControlService::new(false, false);
        let provider = provider_with_partial_update_service(service).await;
        let from = partial_update_bucket_state();
        let mut patch = UpdatePatch {
            ops: vec![PatchOp::Reassert {
                key: "access_control".to_string(),
                value: Value::Concrete(ConcreteValue::String("private".to_string().into())),
            }],
        };
        patch.ops.push(PatchOp::Remove {
            key: "website_configuration".to_string(),
        });

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &patch,
            )
            .await
            .expect("failed read-back should return a partial outcome");

        let UpdateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.kind() else {
            panic!("expected partial success when the post-update read fails");
        };
        assert_eq!(state.attributes(), &post_update_attributes(&from, &patch));
        assert_eq!(
            diagnostic.missing_attributes(),
            schema_attribute_names("s3.Bucket")
        );
    }

    #[tokio::test]
    async fn update_resource_read_error_with_only_write_only_add_stays_partial() {
        let service = PartialUpdateCloudControlService::new(false, false);
        let provider = provider_with_partial_update_service(service).await;
        let from = partial_update_bucket_state();
        let patch = access_control_patch();

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &patch,
            )
            .await
            .expect("failed read-back should return a partial outcome");

        let UpdateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.kind() else {
            panic!("a failed handler and failed read must not degrade to success");
        };
        assert_eq!(state.attributes(), &post_update_attributes(&from, &patch));
        assert_eq!(
            diagnostic.missing_attributes(),
            schema_attribute_names("s3.Bucket")
        );
        assert_structured_partial_read_error(
            diagnostic
                .clone()
                .into_host_for_test()
                .reason()
                .to_string()
                .as_str(),
            "post-update read denied",
        );
    }

    #[tokio::test]
    async fn update_resource_read_error_reports_unsent_create_only_attribute() {
        let service = PartialUpdateCloudControlService::new(false, false);
        let provider = provider_with_partial_update_service(service).await;
        let from = partial_update_bucket_state();
        let patch = create_only_bucket_name_patch();

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &patch,
            )
            .await
            .expect("failed read-back should return a partial outcome");

        let UpdateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.kind() else {
            panic!("expected partial success when the post-update read fails");
        };
        assert_eq!(state.attributes(), &post_update_attributes(&from, &patch));
        assert_eq!(
            diagnostic.missing_attributes(),
            schema_attribute_names("s3.Bucket")
        );
        assert_structured_partial_read_error(
            diagnostic
                .clone()
                .into_host_for_test()
                .reason()
                .to_string()
                .as_str(),
            "post-update read denied",
        );
        assert!(
            diagnostic
                .clone()
                .into_host_for_test()
                .reason()
                .to_string()
                .contains("not sent to Cloud Control"),
            "the diagnostic must distinguish provider-dropped updates from read-back omissions"
        );
    }

    #[tokio::test]
    async fn update_resource_returns_success_when_failed_identifier_read_succeeds() {
        let service = PartialUpdateCloudControlService::new(false, true);
        let provider = provider_with_partial_update_service(service.clone()).await;
        let from = partial_update_bucket_state();
        let patch = partial_update_bucket_patch();

        let outcome = provider
            .update_with_final_read_back(
                from.id.clone(),
                &test_identifier("partial-bucket"),
                &from,
                &patch,
            )
            .await
            .expect("update should recover when post-update read succeeds");

        let UpdateOutcomeKind::Success { state } = outcome.kind() else {
            panic!("expected full success when post-update read succeeds");
        };
        assert!(service.saw_update_resource.load(Ordering::SeqCst));
        assert!(
            service.saw_get_resource.load(Ordering::SeqCst),
            "provider must retry read with the identifier from failed progress"
        );
        assert_eq!(state.identifier().as_str(), "partial-bucket");
        assert!(state.attributes().contains_key("tags"));
    }

    fn partial_create_bucket_resource() -> Resource {
        Resource::with_provider("awscc", "s3.Bucket", "partial_bucket", None).with_attribute(
            "bucket_name",
            Value::Concrete(ConcreteValue::String("partial-bucket".to_string().into())),
        )
    }

    fn assume_role_policy_document() -> Value {
        let mut statement = indexmap::IndexMap::new();
        statement.insert(
            "effect".to_string(),
            Value::Concrete(ConcreteValue::enum_identifier("allow")),
        );
        statement.insert(
            "action".to_string(),
            Value::Concrete(ConcreteValue::String("sts:AssumeRole".to_string().into())),
        );
        statement.insert(
            "principal".to_string(),
            Value::Concrete(ConcreteValue::Map(indexmap::IndexMap::from([(
                "service".to_string(),
                Value::Concrete(ConcreteValue::String(
                    "vpc-flow-logs.amazonaws.com".to_string().into(),
                )),
            )]))),
        );

        Value::Concrete(ConcreteValue::Map(indexmap::IndexMap::from([
            (
                "version".to_string(),
                Value::Concrete(ConcreteValue::enum_identifier("2012_10_17")),
            ),
            (
                "statement".to_string(),
                Value::Concrete(ConcreteValue::List(vec![Value::Concrete(
                    ConcreteValue::Map(statement),
                )])),
            ),
        ])))
    }

    fn iam_role_resource(include_role_name: bool) -> Resource {
        let resource = Resource::with_provider("awscc", "iam.Role", "flow_log_role", None)
            .with_attribute("assume_role_policy_document", assume_role_policy_document());
        if include_role_name {
            resource.with_attribute(
                "role_name",
                Value::Concrete(ConcreteValue::String("flow-log-role".to_string().into())),
            )
        } else {
            resource
        }
    }

    #[tokio::test(start_paused = true)]
    async fn create_resource_preserves_identifier_when_successful_wait_read_back_is_not_found() {
        let service = PartialCreateCloudControlService::with_not_found(true);
        let provider = provider_with_partial_create_service(service.clone()).await;

        let outcome = create_with_final_read_back(&provider, partial_create_bucket_resource())
            .await
            .expect("create should return a partial outcome instead of losing its identifier");

        let CreateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.into_kind() else {
            panic!("expected partial success when post-create read returns not_found");
        };
        assert!(service.saw_get_resource.load(Ordering::SeqCst));
        assert_eq!(state.identifier().as_str(), "partial-bucket");
        assert_eq!(
            state.attributes(),
            &partial_create_bucket_resource()
                .to_snapshot()
                .attributes
                .into_iter()
                .collect::<BTreeMap<_, _>>()
        );
        assert_eq!(
            diagnostic.clone().into_host_for_test().reason().to_string(),
            "read-back returned not_found"
        );
        assert_eq!(
            diagnostic.missing_attributes(),
            schema_attribute_names("s3.Bucket")
        );
    }

    #[tokio::test(start_paused = true)]
    async fn create_resource_does_not_record_an_unwitnessed_failed_bucket() {
        for read_succeeds in [false, true] {
            let service = PartialCreateCloudControlService::new(read_succeeds);
            let provider = provider_with_partial_create_service(service.clone()).await;
            let failure = create_with_final_read_back(&provider, partial_create_bucket_resource())
                .await
                .unwrap_err();
            let CreateFailureKind::NoResource(error) = failure.into_kind() else {
                panic!("an echoed bucket name without evidence must leave no resource");
            };
            let text = error.into_host_for_test().to_string();
            assert!(text.contains("post-create read denied"), "{text}");
            if read_succeeds {
                for expected in [
                    "partial-bucket",
                    "no evidence",
                    "not recorded in state",
                    "remove the conflicting resource, or import it",
                ] {
                    assert!(text.contains(expected), "{text}");
                }
            }
            assert!(service.saw_create_resource.load(Ordering::SeqCst));
            assert!(service.saw_get_resource.load(Ordering::SeqCst));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn create_resource_reports_identifier_when_failed_identifier_read_fails() {
        let service = PartialCreateCloudControlService::with_absent_pre_read(false);
        let provider = provider_with_partial_create_service(service.clone()).await;

        let failure = create_with_final_read_back(&provider, partial_create_bucket_resource())
            .await
            .expect_err("a terminal CloudControl failure must remain a failure");

        let CreateFailureKind::IdentifierReported { identified, error } = failure.into_kind()
        else {
            panic!("a witnessed failed create must preserve the identifier and observation");
        };
        assert!(
            service.saw_get_resource.load(Ordering::SeqCst),
            "provider must retry read with the identifier from failed progress"
        );
        assert_eq!(identified.identifier().as_str(), "partial-bucket");
        assert!(matches!(
            identified.observation(),
            CreateObservation::Unobserved(UnobservedReason::ReadFailed(_))
        ));
        assert!(
            error
                .clone()
                .into_host_for_test()
                .to_string()
                .contains("post-create read denied")
        );
    }

    #[tokio::test(start_paused = true)]
    async fn create_resource_preserves_identifier_when_successful_wait_read_back_fails() {
        let service = PartialCreateCloudControlService::with_wait_result(true, false);
        let provider = provider_with_partial_create_service(service.clone()).await;

        let outcome = create_with_final_read_back(&provider, partial_create_bucket_resource())
            .await
            .expect("create should return a partial outcome instead of losing its identifier");

        let CreateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.into_kind() else {
            panic!("expected partial success when post-create read fails");
        };
        assert!(service.saw_get_resource.load(Ordering::SeqCst));
        assert_eq!(state.identifier().as_str(), "partial-bucket");
        assert!(
            diagnostic
                .clone()
                .into_host_for_test()
                .reason()
                .to_string()
                .starts_with("read error: Failed to get resource")
        );
    }

    #[tokio::test(start_paused = true)]
    async fn create_resource_reports_identifier_when_failed_identifier_read_succeeds() {
        let service = PartialCreateCloudControlService::with_absent_pre_read(true);
        let provider = provider_with_partial_create_service(service.clone()).await;

        let failure = create_with_final_read_back(&provider, partial_create_bucket_resource())
            .await
            .expect_err("read-back must not turn a terminal CloudControl failure into success");

        let CreateFailureKind::IdentifierReported { identified, .. } = failure.into_kind() else {
            panic!("a witnessed failed create must preserve the identifier and observation");
        };
        assert!(
            service.saw_get_resource.load(Ordering::SeqCst),
            "provider must retry read with the identifier from failed progress"
        );
        assert_eq!(identified.identifier().as_str(), "partial-bucket");
        let CreateObservation::Observed(state) = identified.observation() else {
            panic!("successful read-back must be retained as the failure observation");
        };
        assert_eq!(state.identifier().as_str(), "partial-bucket");
        assert!(
            state.attributes().get("bucket_name").is_none(),
            "the observation must preserve the read result instead of merging sent values"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn create_iam_role_does_not_use_desired_role_name_when_read_omits_it() {
        let cloudcontrol = IamRoleCreateCloudControlService::new(false);
        let sts = CallerIdentityService::new();
        let provider =
            provider_with_iam_role_create_service(cloudcontrol.clone(), sts.clone()).await;

        let outcome = create_with_final_read_back(&provider, iam_role_resource(true))
            .await
            .expect("IAM role create should report a partial read-back");

        let CreateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.into_kind() else {
            panic!("an omitted primary identifier must prevent full success");
        };
        assert!(cloudcontrol.saw_create_resource.load(Ordering::SeqCst));
        assert!(cloudcontrol.saw_get_resource.load(Ordering::SeqCst));
        assert!(
            !sts.saw_get_caller_identity.load(Ordering::SeqCst),
            "ARN synthesis must not use a desired value that the read omitted"
        );
        assert!(
            !state.attributes().contains_key("role_name"),
            "the read-back must not fabricate RoleName from desired config"
        );
        assert!(!state.attributes().contains_key("arn"));
        assert_eq!(diagnostic.missing_attributes(), &["arn".to_string()]);
        assert_eq!(
            diagnostic.clone().into_host_for_test().reason().to_string(),
            "read-back missing declared attributes: arn"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn create_iam_role_preserves_wait_identifier_when_synthesis_fails() {
        let cloudcontrol = IamRoleCreateCloudControlService::new(true);
        let sts = CallerIdentityService::failing();
        let provider =
            provider_with_iam_role_create_service(cloudcontrol.clone(), sts.clone()).await;
        let resource = iam_role_resource(true);
        let config = crate::schemas::generated::iam::role::iam_role_config();
        let wait_identifier = test_identifier("flow-log-role");
        let read_back = provider.read_resource(&resource.id, &wait_identifier).await;

        let outcome = provider
            .create_completion_from_read(&resource, &config, wait_identifier.clone(), read_back)
            .await;

        let ReadBackCompletion::Partial {
            identifier,
            attributes,
            reason,
            ..
        } = finish_final_read_back(outcome)
        else {
            panic!("synthesis failure must preserve the created resource");
        };
        assert_eq!(identifier, wait_identifier);
        assert!(!cloudcontrol.saw_create_resource.load(Ordering::SeqCst));
        assert!(cloudcontrol.saw_get_resource.load(Ordering::SeqCst));
        assert!(sts.saw_get_caller_identity.load(Ordering::SeqCst));
        assert_eq!(
            attributes.get("role_name"),
            Some(&test_string("flow-log-role"))
        );
        assert!(
            reason
                .clone()
                .into_host_for_test()
                .to_string()
                .contains("Failed to call sts:GetCallerIdentity")
        );
        assert!(
            reason
                .clone()
                .into_host_for_test()
                .to_string()
                .contains("synthesis denied")
        );
    }

    #[tokio::test]
    async fn synthesis_permanent_error_finishes_partial_immediately() {
        let cloudcontrol = IamRoleCreateCloudControlService::new(true);
        let provider =
            provider_with_iam_role_create_service(cloudcontrol, CallerIdentityService::failing())
                .await;
        let resource = iam_role_resource(true);
        let config = crate::schemas::generated::iam::role::iam_role_config();
        let identifier = test_identifier("flow-log-role");
        let read = provider.read_resource(&resource.id, &identifier).await;
        let completion = provider
            .create_completion_from_read(&resource, &config, identifier, read)
            .await;
        let CreateCompletion::Partial {
            attributes,
            missing_attributes,
            ..
        } = completion
        else {
            panic!("permanent synthesis failure must finish immediately: {completion:?}")
        };
        assert_eq!(missing_attributes.as_slice(), ["arn"]);
        assert_eq!(
            attributes.get("role_name"),
            Some(&test_string("flow-log-role"))
        );
    }

    #[tokio::test(start_paused = true)]
    async fn synthesis_transient_error_waits_with_declared_missing_then_completes() {
        let cloudcontrol = IamRoleCreateCloudControlService::new(true);
        let provider = provider_with_iam_role_create_service(
            cloudcontrol.clone(),
            CallerIdentityService::transient(),
        )
        .await;
        let resource = iam_role_resource(true);
        let config = crate::schemas::generated::iam::role::iam_role_config();
        let identifier = test_identifier("flow-log-role");
        let read = provider.read_resource(&resource.id, &identifier).await;
        let completion = provider
            .create_completion_from_read(&resource, &config, identifier.clone(), read)
            .await;
        let CreateCompletion::ReadBackPending {
            attributes,
            missing_attributes,
            continuation,
            ..
        } = &completion
        else {
            panic!("transient synthesis failure should wait: {completion:?}")
        };
        assert_eq!(
            attributes.get("role_name"),
            Some(&test_string("flow-log-role"))
        );
        assert_eq!(missing_attributes.as_slice(), ["arn"]);
        let proof = RecordableCreateIdentifier::after_read_back(continuation);
        let issued =
            carina_core::test_utils::provider_text::create_attempt_for_test(resource.id.clone())
                .issued(identifier, Sent::AllRequestAttributes);
        let CoreCreateStep::Pending(pending) = provider
            .finish_issued_completion(
                issued,
                completion,
                proof,
                PollRequest {
                    finality: PollFinality::Continue,
                },
            )
            .unwrap()
        else {
            panic!("read-back pending")
        };
        let token = decode_create_token(pending.token()).unwrap();
        let Poll::Issued(issued) = pending.into_poll() else {
            panic!("issued read-back")
        };
        let step = provider
            .poll_create_step(
                &resource,
                CcCreatePoll::<PollAttempt, IssuedCreate>::Issued(issued, token),
                PollRequest {
                    finality: PollFinality::Continue,
                },
            )
            .await
            .unwrap();
        let CoreCreateStep::Done(outcome) = step else {
            panic!("synthesis should recover")
        };
        let CreateOutcomeKind::Success { state } = outcome.kind() else {
            panic!("complete ARN")
        };
        assert!(state.attributes().contains_key("arn"));
        assert!(!cloudcontrol.saw_create_resource.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn read_error_retains_typed_source_through_final_completion() {
        let provider =
            provider_with_partial_create_service(PartialCreateCloudControlService::new(true)).await;
        let resource = partial_create_bucket_resource();
        let config = crate::schemas::generated::s3::bucket::s3_bucket_config();
        let completion = provider
            .create_completion_from_read(
                &resource,
                &config,
                test_identifier("partial-bucket"),
                Err(ProviderError::api_error_caused_by(
                    "read denied",
                    std::io::Error::other("source witness"),
                )
                .into()),
            )
            .await;
        let super::super::read_back::ReadBackCompletion::Partial { reason, .. } =
            finish_final_read_back(completion)
        else {
            panic!("final partial")
        };
        let mut source = reason.detail().cause().map(|cause| cause.as_cause());
        while let Some(error) = source {
            if error.is::<std::io::Error>() {
                return;
            }
            source = error.source();
        }
        panic!("typed I/O source was discarded");
    }

    #[test]
    fn update_confirmation_retains_rendered_reason_and_cause() {
        let completion = CreateCompletion::Partial {
            identifier: test_identifier("partial-bucket"),
            attributes: BTreeMap::new(),
            reason: ProviderError::api_error_caused_by(
                "read denied",
                std::io::Error::other("reason witness"),
            ),
            missing_attributes: vec!["arn".to_string()].try_into().unwrap(),
        };
        let CreateCompletion::Partial { reason, .. } = add_update_confirmation(
            completion,
            &UpdatePatchPlan::default(),
            Some("handler witness"),
            true,
        ) else {
            panic!("partial read-back must retain its reason")
        };

        assert_eq!(
            reason.clone().into_host_for_test().to_string(),
            "post-update read-back incomplete: handler failed: handler witness: read denied: reason witness"
        );
        assert!(
            reason.detail().cause().unwrap().source().is_some(),
            "the cause chain must still reach the original read failure"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn create_iam_role_synthesizes_arn_from_cloudcontrol_role_name() {
        let cloudcontrol = IamRoleCreateCloudControlService::new(true);
        let sts = CallerIdentityService::new();
        let provider = provider_with_iam_role_create_service(cloudcontrol, sts.clone()).await;

        let outcome = create_with_final_read_back(&provider, iam_role_resource(false))
            .await
            .expect("IAM role create should succeed when read-back includes RoleName");

        let CreateOutcomeKind::Success { state } = outcome.into_kind() else {
            panic!("expected full success when CloudControl returns RoleName");
        };
        assert!(
            sts.saw_get_caller_identity.load(Ordering::SeqCst),
            "ARN synthesis must use the existing account lookup"
        );
        assert_eq!(
            state.attributes().get("arn"),
            Some(&Value::Concrete(ConcreteValue::String(
                "arn:aws-us-gov:iam::123456789012:role/service-role/flow-log-role"
                    .to_string()
                    .into()
            )))
        );
    }

    #[tokio::test(start_paused = true)]
    async fn create_iam_role_returns_partial_success_when_post_create_read_is_not_found() {
        let cloudcontrol =
            IamRoleCreateCloudControlService::with_read_mode(IamRoleReadMode::NotFound, true);
        let sts = CallerIdentityService::new();
        let provider =
            provider_with_iam_role_create_service(cloudcontrol.clone(), sts.clone()).await;

        let outcome = create_with_final_read_back(&provider, iam_role_resource(true))
            .await
            .expect("IAM role create should report partial success");

        let CreateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.into_kind() else {
            panic!("expected partial success when post-create read returns not_found");
        };
        assert!(cloudcontrol.saw_create_resource.load(Ordering::SeqCst));
        assert!(cloudcontrol.saw_get_resource.load(Ordering::SeqCst));
        assert_eq!(state.identifier().as_str(), "flow-log-role");
        assert_eq!(
            state.attributes().get("role_name"),
            Some(&test_string("flow-log-role").to_snapshot())
        );
        assert!(
            state
                .attributes()
                .contains_key("assume_role_policy_document")
        );
        assert_eq!(
            diagnostic.clone().into_host_for_test().reason().to_string(),
            "read-back returned not_found"
        );
        assert_eq!(
            diagnostic.missing_attributes(),
            schema_attribute_names("iam.Role")
        );
        assert!(
            !sts.saw_get_caller_identity.load(Ordering::SeqCst),
            "not_found read-back must stop before ARN synthesis"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn create_iam_role_reports_identifier_when_failed_create_read_back_is_not_found() {
        let cloudcontrol =
            IamRoleCreateCloudControlService::with_read_mode(IamRoleReadMode::NotFound, false);
        let sts = CallerIdentityService::new();
        let provider =
            provider_with_iam_role_create_service(cloudcontrol.clone(), sts.clone()).await;

        let failure = create_with_final_read_back(&provider, iam_role_resource(true))
            .await
            .expect_err("a terminal CloudControl failure must remain a failure");

        let CreateFailureKind::IdentifierReported { identified, .. } = failure.into_kind() else {
            panic!("an identifier from a failed create must be classified as identifier-reported");
        };
        assert!(cloudcontrol.saw_create_resource.load(Ordering::SeqCst));
        assert!(cloudcontrol.saw_get_resource.load(Ordering::SeqCst));
        assert_eq!(identified.identifier().as_str(), "flow-log-role");
        assert!(matches!(
            identified.observation(),
            CreateObservation::Unobserved(UnobservedReason::NotFound)
        ));
        assert!(
            !sts.saw_get_caller_identity.load(Ordering::SeqCst),
            "not_found read-back must stop before ARN synthesis"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn create_iam_role_returns_partial_success_when_role_name_is_unknown() {
        let cloudcontrol = IamRoleCreateCloudControlService::new(false);
        let sts = CallerIdentityService::new();
        let provider = provider_with_iam_role_create_service(cloudcontrol, sts.clone()).await;

        let outcome = create_with_final_read_back(&provider, iam_role_resource(false))
            .await
            .expect("IAM role create should report partial success");

        let CreateOutcomeKind::PartialSuccess { state, diagnostic } = outcome.into_kind() else {
            panic!("expected partial success when primaryIdentifier cannot be canonicalized");
        };
        assert_eq!(state.identifier().as_str(), "flow-log-role");
        assert!(
            !state.attributes().contains_key("arn"),
            "unknown ARN must not be published as a successful attribute"
        );
        assert_eq!(diagnostic.missing_attributes(), &["arn".to_string()]);
        assert_eq!(
            diagnostic.clone().into_host_for_test().reason().to_string(),
            "read-back missing declared attributes: arn"
        );
        assert!(
            !sts.saw_get_caller_identity.load(Ordering::SeqCst),
            "missing role_name should not call STS because the ARN is not synthesizable"
        );
    }

    fn make_schema_attrs(
        entries: Vec<(&str, &str, AttributeType, bool)>,
    ) -> carina_core::schema::ValidatedResourceSchema {
        let mut schema = ResourceSchema::new("test.Resource");
        for (dsl_name, provider_name, attr_type, required) in entries {
            let s = if required {
                AttributeSchema::required(dsl_name, attr_type)
                    .with_provider_name(provider_name.to_string())
                    .build()
            } else {
                AttributeSchema::optional(dsl_name, attr_type)
                    .with_provider_name(provider_name.to_string())
                    .build()
            };
            schema = schema.attribute(s);
        }
        schema.validate().expect("test schema must pass admission")
    }

    /// Real `GetResource` shape measured in us-east-1 on 2026-10-27 with
    /// `carina-test-000`. CloudFront returns every unset security-header member
    /// as an empty object. Those provider-filled objects must not create a plan
    /// diff against the two security-header members declared by the user.
    #[test]
    fn response_headers_policy_real_read_shape_converts_without_diff() {
        let config = crate::schemas::generated::cloudfront::response_headers_policy::cloudfront_response_headers_policy_config();
        let props: serde_json::Value = serde_json::from_str(
            r#"{"Id":"5100bde3-b286-4270-9ae4-4e8c41e2320c","LastModifiedTime":"2026-10-27T04:30:37.862Z","ResponseHeadersPolicyConfig":{"Comment":"probe","Name":"carina-469-probe","SecurityHeadersConfig":{"ContentSecurityPolicy":{"ContentSecurityPolicy":"default-src 'self'","Override":true},"ContentTypeOptions":{"Override":true},"FrameOptions":{},"ReferrerPolicy":{},"StrictTransportSecurity":{},"XSSProtection":{}}}}"#,
        )
        .expect("captured CloudControl Properties must be valid JSON");

        let attributes = map_aws_props_to_attributes(
            &crate::test_support::diagnostics(),
            &props,
            config.schema.as_schema().attributes(),
            "cloudfront.ResponseHeadersPolicy",
            config.schema.as_schema().defs(),
        );

        assert_eq!(
            attributes.get("id"),
            Some(&test_string("5100bde3-b286-4270-9ae4-4e8c41e2320c"))
        );
        assert_eq!(
            attributes.get("last_modified_time"),
            Some(&test_string("2026-10-27T04:30:37.862Z"))
        );
        let Some(Value::Concrete(ConcreteValue::Map(policy_config))) =
            attributes.get("response_headers_policy_config")
        else {
            panic!("ResponseHeadersPolicyConfig must convert to a map");
        };
        assert_eq!(policy_config.get("comment"), Some(&test_string("probe")));
        assert_eq!(
            policy_config.get("name"),
            Some(&test_string("carina-469-probe"))
        );
        let Some(Value::Concrete(ConcreteValue::Map(security_headers))) =
            policy_config.get("security_headers_config")
        else {
            panic!("SecurityHeadersConfig must convert to a map");
        };
        let Some(Value::Concrete(ConcreteValue::Map(content_security_policy))) =
            security_headers.get("content_security_policy")
        else {
            panic!("ContentSecurityPolicy must convert to a map");
        };
        assert_eq!(
            content_security_policy.get("content_security_policy"),
            Some(&test_string("default-src 'self'"))
        );
        assert_eq!(
            content_security_policy.get("override"),
            Some(&Value::Concrete(ConcreteValue::Bool(true)))
        );
        let Some(Value::Concrete(ConcreteValue::Map(content_type_options))) =
            security_headers.get("content_type_options")
        else {
            panic!("ContentTypeOptions must convert to a map");
        };
        assert_eq!(
            content_type_options.get("override"),
            Some(&Value::Concrete(ConcreteValue::Bool(true)))
        );
        for empty_member in [
            "frame_options",
            "referrer_policy",
            "strict_transport_security",
            "xss_protection",
        ] {
            assert!(
                matches!(
                    security_headers.get(empty_member),
                    Some(Value::Concrete(ConcreteValue::Map(fields))) if fields.is_empty()
                ),
                "{empty_member} must preserve the empty object returned by CloudControl"
            );
        }

        let desired_security_headers = Value::Concrete(ConcreteValue::Map(IndexMap::from([
            (
                "content_security_policy".to_string(),
                Value::Concrete(ConcreteValue::Map(IndexMap::from([
                    (
                        "content_security_policy".to_string(),
                        test_string("default-src 'self'"),
                    ),
                    (
                        "override".to_string(),
                        Value::Concrete(ConcreteValue::Bool(true)),
                    ),
                ]))),
            ),
            (
                "content_type_options".to_string(),
                Value::Concrete(ConcreteValue::Map(IndexMap::from([(
                    "override".to_string(),
                    Value::Concrete(ConcreteValue::Bool(true)),
                )]))),
            ),
        ])));
        let desired_policy_config = Value::Concrete(ConcreteValue::Map(IndexMap::from([
            ("comment".to_string(), test_string("probe")),
            ("name".to_string(), test_string("carina-469-probe")),
            (
                "security_headers_config".to_string(),
                desired_security_headers,
            ),
        ])));
        let desired = carina_core::resource::ResolvedResource::new(
            Resource::with_provider(
                "awscc",
                "cloudfront.ResponseHeadersPolicy",
                "measured_read_shape",
                None,
            )
            .with_attribute("response_headers_policy_config", desired_policy_config)
            .into_resolved_dependency_phase_for_test(),
        );
        let current = State::existing(desired.id.clone(), attributes)
            .with_identifier("5100bde3-b286-4270-9ae4-4e8c41e2320c");

        let registry = crate::schemas::schema_registry();
        let saved_attrs = RawSavedAttrs::default().lift(&registry);
        let router = crate::test_comparison_router();
        let comparison = router
            .comparison_for(&registry, &desired.id)
            .expect("ResponseHeadersPolicy comparison context");
        let diff = comparison
            .context()
            .with_references(
                &carina_core::references::prepare_empty_for_tests(),
                &desired.id,
                |context| {
                    carina_core::differ::diff(
                        &desired,
                        &current.to_snapshot(),
                        &saved_attrs,
                        None,
                        comparison,
                        context,
                    )
                },
            )
            .expect("AWSCC fixtures must not require reference resolution")
            .expect("schema-bound diff should succeed");
        assert!(
            matches!(diff, carina_core::differ::Diff::NoChange(_)),
            "provider-filled empty security-header objects must not produce a diff: {diff:?}"
        );
    }

    /// Real `GetResource` shape measured in us-east-1 on 2026-10-27 with
    /// `carina-test-000`. CloudControl omits the write-only `AutoPublish` even
    /// though it returns the updated code and reports `Stage: LIVE`. Persisted
    /// write-only provenance must prevent that omission from causing a phantom
    /// diff after create or update.
    #[test]
    fn cloudfront_function_real_read_shape_has_no_diff_with_auto_publish_provenance() {
        let config = crate::schemas::generated::cloudfront::function::cloudfront_function_config();
        let function_arn = "arn:aws:cloudfront::123456789012:function/carina-acc-test-fn";
        let function_code = "function handler(event) { return event.request; }";
        let props = json!({
            "FunctionConfig": {
                "Comment": "Carina acceptance test function",
                "Runtime": "cloudfront-js-2.0"
            },
            "FunctionARN": function_arn,
            "FunctionMetadata": {"FunctionARN": function_arn},
            "FunctionCode": function_code,
            "Stage": "LIVE",
            "Tags": [],
            "Name": "carina-acc-test-fn"
        });

        let attributes = map_aws_props_to_attributes(
            &crate::test_support::diagnostics(),
            &props,
            config.schema.as_schema().attributes(),
            "cloudfront.Function",
            config.schema.as_schema().defs(),
        );
        assert!(
            !attributes.contains_key("auto_publish"),
            "CloudControl read conversion must not fabricate the write-only AutoPublish field"
        );
        assert_eq!(
            attributes.get("function_arn"),
            Some(&test_string(function_arn))
        );
        assert_eq!(
            attributes.get("function_metadata"),
            Some(&Value::Concrete(ConcreteValue::Map(IndexMap::from([(
                "function_arn".to_string(),
                test_string(function_arn),
            )]))))
        );
        assert_eq!(attributes.get("stage"), Some(&test_string("LIVE")));

        let desired = carina_core::resource::ResolvedResource::new(
            Resource::with_provider("awscc", "cloudfront.Function", "measured_read_shape", None)
                .with_attribute("name", test_string("carina-acc-test-fn"))
                .with_attribute("function_code", test_string(function_code))
                .with_attribute(
                    "function_config",
                    Value::Concrete(ConcreteValue::Map(IndexMap::from([
                        (
                            "comment".to_string(),
                            test_string("Carina acceptance test function"),
                        ),
                        ("runtime".to_string(), test_string("cloudfront-js-2.0")),
                    ]))),
                )
                .with_attribute("auto_publish", Value::Concrete(ConcreteValue::Bool(true)))
                .into_resolved_dependency_phase_for_test(),
        );
        let mut current = State::existing(desired.id.clone(), attributes)
            .with_identifier(function_arn)
            .to_snapshot();

        let persisted = PersistedAttributes::from_typed_persisted_wire_values(HashMap::from([(
            "auto_publish".to_string(),
            Value::Concrete(ConcreteValue::Bool(true)),
        )]))
        .expect("AutoPublish should encode as persisted provider state");
        let mut registry = SchemaRegistry::new();
        registry.insert("awscc", config.schema.clone());
        let saved_attrs = RawSavedAttrs::from_persisted(
            HashMap::from([(desired.id.clone(), persisted)]),
            HashMap::new(),
        )
        .lift(&registry);

        assert!(
            !current.attributes.contains_key("auto_publish"),
            "the provider read must leave omitted AutoPublish absent"
        );

        // The host's managed-read boundary restores recorded top-level
        // write-only values before calling the differ. Model that boundary
        // here without reintroducing provider-owned hydration.
        let auto_publish = saved_attrs
            .as_provider_saved_attrs()
            .get(&desired.id)
            .and_then(|attributes| attributes.get("auto_publish"))
            .expect("persisted AutoPublish provenance should be available")
            .clone();
        assert!(
            config
                .schema
                .as_schema()
                .attributes()
                .get("auto_publish")
                .expect("AutoPublish schema should exist")
                .is_write_only(),
            "only schema-declared write-only provenance may be restored"
        );
        current
            .attributes
            .insert("auto_publish".to_string(), auto_publish);

        let router = crate::test_comparison_router();
        let comparison = router
            .comparison_for(&registry, &desired.id)
            .expect("CloudFront Function comparison context");
        let diff = comparison
            .context()
            .with_references(
                &carina_core::references::prepare_empty_for_tests(),
                &desired.id,
                |context| {
                    carina_core::differ::diff(
                        &desired,
                        &current.to_snapshot(),
                        &saved_attrs,
                        None,
                        comparison,
                        context,
                    )
                },
            )
            .expect("AWSCC fixtures must not require reference resolution")
            .expect("schema-bound diff should succeed");
        assert!(
            matches!(diff, carina_core::differ::Diff::NoChange(_)),
            "omitted AutoPublish must be reconciled from persisted provenance: {diff:?}"
        );
    }

    #[test]
    fn cloudfront_function_code_change_is_an_in_place_update() {
        let function_config = Value::Concrete(ConcreteValue::Map(IndexMap::from([
            (
                "comment".to_string(),
                test_string("Verify AutoPublish reassertion on code updates"),
            ),
            ("runtime".to_string(), test_string("cloudfront-js-2.0")),
        ])));
        let desired = carina_core::resource::ResolvedResource::new(
            Resource::with_provider("awscc", "cloudfront.Function", "publish", None)
                .with_attribute("name", test_string("carina-acc-test-fn-publish"))
                .with_attribute("function_code", test_string("step2"))
                .with_attribute("function_config", function_config.clone())
                .with_attribute("auto_publish", Value::Concrete(ConcreteValue::Bool(true)))
                .into_resolved_dependency_phase_for_test(),
        );
        let current = State::existing(
            desired.id.clone(),
            HashMap::from([
                (
                    "name".to_string(),
                    test_string("carina-acc-test-fn-publish"),
                ),
                ("function_code".to_string(), test_string("step1")),
                ("function_config".to_string(), function_config),
                (
                    "auto_publish".to_string(),
                    Value::Concrete(ConcreteValue::Bool(true)),
                ),
            ]),
        );

        let registry = crate::schemas::schema_registry();
        let saved_attrs = RawSavedAttrs::default().lift(&registry);
        let router = crate::test_comparison_router();
        let comparison = router
            .comparison_for(&registry, &desired.id)
            .expect("CloudFront Function comparison context");
        let diff = comparison
            .context()
            .with_references(
                &carina_core::references::prepare_empty_for_tests(),
                &desired.id,
                |context| {
                    carina_core::differ::diff(
                        &desired,
                        &current.to_snapshot(),
                        &saved_attrs,
                        None,
                        comparison,
                        context,
                    )
                },
            )
            .expect("AWSCC fixtures must not require reference resolution")
            .expect("schema-bound diff should succeed");
        assert!(
            matches!(
                diff,
                carina_core::differ::Diff::Update {
                    ref changed_attributes,
                    ..
                } if changed_attributes == &["function_code".to_string()]
            ),
            "FunctionCode must plan as an in-place Update, not replacement: {diff:?}"
        );
    }

    /// carina-rs/carina#2544: CloudControl omits empty optional list
    /// fields from `GetResource`. The provider read path must canonicalize
    /// these absent-but-empty fields to `Value::Concrete(ConcreteValue::List(vec![]))` so the
    /// differ does not see `(none) → []` against a user-specified `= []`.
    #[test]
    fn absent_optional_list_becomes_empty_list() {
        let attrs = make_schema_attrs(vec![(
            "managed_policy_arns",
            "ManagedPolicyArns",
            AttributeType::list(AttributeType::string()),
            false,
        )]);
        let props = json!({});

        let result = map_aws_props_to_attributes(
            &crate::test_support::diagnostics(),
            &props,
            attrs.as_schema().attributes(),
            "iam.Role",
            &std::collections::BTreeMap::new(),
        );

        assert_eq!(
            result.get("managed_policy_arns"),
            Some(&Value::Concrete(ConcreteValue::List(Vec::new()))),
            "absent optional list-typed attribute must canonicalize to empty list, not be dropped"
        );
    }

    /// Same shape but for an optional map-typed attribute.
    #[test]
    fn absent_optional_map_becomes_empty_map() {
        let attrs = make_schema_attrs(vec![(
            "metadata",
            "Metadata",
            AttributeType::map(AttributeType::string()),
            false,
        )]);
        let props = json!({});

        let result = map_aws_props_to_attributes(
            &crate::test_support::diagnostics(),
            &props,
            attrs.as_schema().attributes(),
            "some.Resource",
            &std::collections::BTreeMap::new(),
        );

        assert_eq!(
            result.get("metadata"),
            Some(&Value::Concrete(ConcreteValue::Map(
                indexmap::IndexMap::new()
            ))),
            "absent optional map-typed attribute must canonicalize to empty map"
        );
    }

    /// Required attributes that are unexpectedly absent must NOT be
    /// fabricated — that would mask a real provider-side bug.
    #[test]
    fn absent_required_list_is_not_fabricated() {
        let attrs = make_schema_attrs(vec![(
            "required_list",
            "RequiredList",
            AttributeType::list(AttributeType::string()),
            true,
        )]);
        let props = json!({});

        let result = map_aws_props_to_attributes(
            &crate::test_support::diagnostics(),
            &props,
            attrs.as_schema().attributes(),
            "some.Resource",
            &std::collections::BTreeMap::new(),
        );

        assert!(
            !result.contains_key("required_list"),
            "required attributes must not be synthesized when AWS omits them"
        );
    }

    /// Scalar absence remains observable as absence. Synthesizing a default
    /// here would hide provider drift.
    #[test]
    fn absent_optional_scalar_is_not_fabricated() {
        let attrs = make_schema_attrs(vec![(
            "description",
            "Description",
            AttributeType::string(),
            false,
        )]);
        let props = json!({});

        let result = map_aws_props_to_attributes(
            &crate::test_support::diagnostics(),
            &props,
            attrs.as_schema().attributes(),
            "some.Resource",
            &std::collections::BTreeMap::new(),
        );

        assert!(
            !result.contains_key("description"),
            "absent scalar attributes must not be synthesized"
        );
    }

    /// Present list values flow through `aws_value_to_dsl` unchanged.
    #[test]
    fn present_list_passes_through() {
        let attrs = make_schema_attrs(vec![(
            "managed_policy_arns",
            "ManagedPolicyArns",
            AttributeType::list(AttributeType::string()),
            false,
        )]);
        let props = json!({
            "ManagedPolicyArns": ["arn:aws:iam::aws:policy/ReadOnlyAccess"]
        });

        let result = map_aws_props_to_attributes(
            &crate::test_support::diagnostics(),
            &props,
            attrs.as_schema().attributes(),
            "iam.Role",
            &std::collections::BTreeMap::new(),
        );

        assert_eq!(
            result.get("managed_policy_arns"),
            Some(&Value::Concrete(ConcreteValue::List(vec![
                Value::Concrete(ConcreteValue::String(
                    "arn:aws:iam::aws:policy/ReadOnlyAccess".to_string().into()
                ))
            ]))),
        );
    }

    /// Tags are always skipped at this layer.
    #[test]
    fn tags_attribute_is_skipped() {
        let attrs = make_schema_attrs(vec![(
            "tags",
            "Tags",
            AttributeType::map(AttributeType::string()),
            false,
        )]);
        let props = json!({});

        let result = map_aws_props_to_attributes(
            &crate::test_support::diagnostics(),
            &props,
            attrs.as_schema().attributes(),
            "some.Resource",
            &std::collections::BTreeMap::new(),
        );

        assert!(
            !result.contains_key("tags"),
            "tags must be skipped here; AwsccProvider::read_resource owns that path"
        );
    }
}
