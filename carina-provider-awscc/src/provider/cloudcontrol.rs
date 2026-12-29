//! Cloud Control API interaction layer.
//!
//! This module contains low-level methods for interacting with the AWS Cloud Control
//! API: creating, reading, updating, and deleting resources, as well as polling for
//! operation completion and retry/error handling logic.

use aws_smithy_runtime_api::client::{orchestrator::HttpResponse, result::SdkError};
use aws_smithy_types::error::metadata::ProvideErrorMetadata;
use aws_smithy_types::retry::ProvideErrorKind;
use carina_aws_types::sdk::cloudcontrol::{
    operation::{
        create_resource::{CreateResourceError, CreateResourceOutput},
        delete_resource::DeleteResourceError,
        update_resource::UpdateResourceError,
    },
    types::{HandlerErrorCode, OperationStatus, ProgressEvent},
};
use carina_aws_types::{FinalAttempt, SendClassification, Transience};
use carina_core::provider::{ProviderError, ProviderResult};
#[cfg(test)]
use carina_core::test_utils::provider_text::BindProviderText as _;
use carina_plugin_sdk::PhasedToken;
use carina_provider_protocol::{OperationKind, OperationStep, PendingPhase};
use serde::{Deserialize, Serialize};

use super::create_ownership::{ClassifiedCreateFailure, CreateSucceeded, DeferredCreateError};
use super::read_back::{ReadBackContinuation, ReadFailure, UpdateReadBackContinuation};

use super::{
    AwsccProvider, CREATE_RETRY_INITIAL_DELAY_SECS, CREATE_RETRY_MAX_ATTEMPTS,
    CREATE_RETRY_MAX_DELAY_SECS, DELETE_RETRY_INITIAL_DELAY_SECS, DELETE_RETRY_MAX_ATTEMPTS,
    DELETE_RETRY_MAX_DELAY_SECS,
    error_helpers::{
        CloudControlOperationFailure, api_error_with_create_ownership,
        api_error_with_meta_and_subject,
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaitOutcome {
    Success {
        identifier: String,
    },
    PartialOrFailed {
        identifier: String,
        status_message: String,
        error_code: Option<HandlerErrorCode>,
    },
}

/// Opaque CloudControl continuation identifier returned by a mutating request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RequestToken(String);

impl RequestToken {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for RequestToken {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<String> for RequestToken {
    fn from(value: String) -> Self {
        Self(value)
    }
}

mod client_token {
    use super::{OperationStatus, PhasedToken, ProviderError, ReadBackContinuation, RequestToken};
    use crate::provider::operations::CcPollAttempt;
    use carina_aws_types::{FreshToken, unix_timestamp_now};
    use serde::{Deserialize, Serialize};

    const CLIENT_TOKEN_WINDOW_SECS: u64 = 36 * 60 * 60;

    /// Opaque idempotency token for one logical CloudControl request.
    #[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(try_from = "String")]
    pub struct ClientToken(String);

    impl ClientToken {
        pub(super) fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl std::fmt::Debug for ClientToken {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("ClientToken(<redacted>)")
        }
    }

    impl TryFrom<String> for ClientToken {
        type Error = String;

        fn try_from(value: String) -> Result<Self, Self::Error> {
            if !(1..=128).contains(&value.len()) {
                return Err("CloudControl ClientToken length must be between 1 and 128".into());
            }
            if !value.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'+' | b'/' | b'=')
            }) {
                return Err(
                    "CloudControl ClientToken must match the pattern [-A-Za-z0-9+/=]+".into(),
                );
            }
            Ok(Self(value))
        }
    }

    fn fresh_client_token() -> ClientToken {
        ClientToken(uuid::Uuid::new_v4().to_string())
    }

    fn default_create_poll_after_secs() -> u32 {
        super::POLL_AFTER_SECS
    }

    /// A non-create mutation that has not been sent.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct NotIssuedRequest {
        attempt: u32,
        client_token: ClientToken,
    }

    impl NotIssuedRequest {
        pub fn attempt(&self) -> u32 {
            self.attempt
        }

        pub(super) fn start() -> Self {
            Self {
                attempt: 0,
                client_token: fresh_client_token(),
            }
        }

        pub(super) fn client_token(&self) -> &ClientToken {
            &self.client_token
        }

        pub(super) fn into_in_flight(self, request: RequestToken) -> InFlightRequest {
            InFlightRequest::new(request, self.attempt)
        }
    }

    /// A non-create mutation whose previous send may have been accepted.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct UnconfirmedRequest {
        attempt: u32,
        resends: u32,
        client_token: ClientToken,
    }

    impl UnconfirmedRequest {
        pub fn attempt(&self) -> u32 {
            self.attempt
        }

        pub fn resends(&self) -> u32 {
            self.resends
        }

        pub(super) fn client_token(&self) -> &ClientToken {
            &self.client_token
        }

        pub(super) fn into_in_flight(self, request: RequestToken) -> InFlightRequest {
            InFlightRequest::new(request, self.attempt)
        }
    }

    /// A non-create mutation accepted by CloudControl.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct InFlightRequest {
        request: RequestToken,
        attempt: u32,
    }

    impl InFlightRequest {
        pub fn request(&self) -> &RequestToken {
            &self.request
        }

        pub fn attempt(&self) -> u32 {
            self.attempt
        }

        fn new(request: RequestToken, attempt: u32) -> Self {
            Self { request, attempt }
        }
    }

    /// Proof that an accepted non-create mutation reached a terminal failure.
    #[derive(Debug)]
    pub(crate) struct TerminallyFailedRequest {
        request: InFlightRequest,
    }

    impl TerminallyFailedRequest {
        pub(super) fn from_status(
            request: InFlightRequest,
            status: OperationStatus,
        ) -> Option<Self> {
            matches!(
                status,
                OperationStatus::Failed | OperationStatus::CancelComplete
            )
            .then_some(Self { request })
        }

        pub(crate) fn attempt(&self) -> u32 {
            self.request.attempt
        }

        pub(crate) fn retry_after_terminal_failure(self) -> NotIssuedRequest {
            NotIssuedRequest {
                attempt: self.request.attempt + 1,
                client_token: fresh_client_token(),
            }
        }
    }

    /// Shared continuation state for one CloudControl mutating request.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(tag = "phase", rename_all = "snake_case")]
    pub enum CcRequestPhase {
        /// No send could have been accepted by CloudControl.
        NotIssued(NotIssuedRequest),
        /// A send may have been accepted; only the same request and token may be resent.
        Unconfirmed(UnconfirmedRequest),
        /// CloudControl accepted the request and returned a request token.
        InFlight(InFlightRequest),
    }

    impl CcRequestPhase {
        pub(super) fn start() -> Self {
            NotIssuedRequest::start().into()
        }
    }

    impl From<NotIssuedRequest> for CcRequestPhase {
        fn from(request: NotIssuedRequest) -> Self {
            Self::NotIssued(request)
        }
    }

    impl From<UnconfirmedRequest> for CcRequestPhase {
        fn from(request: UnconfirmedRequest) -> Self {
            Self::Unconfirmed(request)
        }
    }

    impl From<InFlightRequest> for CcRequestPhase {
        fn from(request: InFlightRequest) -> Self {
            Self::InFlight(request)
        }
    }

    /// Whether a create that terminally fails may be sent again with a new ClientToken.
    ///
    /// The host keeps the row it loaded while a resume runs, so a new ClientToken sent
    /// by a killed resume would be unknown to the next apply (issue #690).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(from = "CreateRetryWire", into = "CreateRetryWire")]
    enum CreateRetry {
        /// Not re-sent by a resume. A retry is possible up to the attempt limit, but
        /// only from a poll: a loaded in-flight create is `Allowed` too, and a resume
        /// has no `CcPollAttempt` to retry with.
        Allowed { attempt: u32 },
        /// The create was loaded from state and sent again by a resume.
        Forbidden { attempt: u32 },
    }

    impl CreateRetry {
        fn attempt(self) -> u32 {
            match self {
                Self::Allowed { attempt } | Self::Forbidden { attempt } => attempt,
            }
        }

        fn forbid(self) -> Self {
            Self::Forbidden {
                attempt: self.attempt(),
            }
        }
    }

    // WASM polls a resumed create through the ordinary poll export, so the token
    // itself must carry the prohibition. Rows from older releases omit the field;
    // loading them for a resend always sets it.
    #[derive(Serialize, Deserialize)]
    struct CreateRetryWire {
        attempt: u32,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        new_client_token_forbidden: bool,
    }

    impl From<CreateRetryWire> for CreateRetry {
        fn from(wire: CreateRetryWire) -> Self {
            let CreateRetryWire {
                attempt,
                new_client_token_forbidden,
            } = wire;
            if new_client_token_forbidden {
                Self::Forbidden { attempt }
            } else {
                Self::Allowed { attempt }
            }
        }
    }

    impl From<CreateRetry> for CreateRetryWire {
        fn from(retry: CreateRetry) -> Self {
            Self {
                attempt: retry.attempt(),
                new_client_token_forbidden: matches!(retry, CreateRetry::Forbidden { .. }),
            }
        }
    }

    /// A create with no accepted send in the running apply.
    #[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct NotIssuedCreate {
        attempt: u32,
        #[serde(default = "fresh_client_token")]
        client_token: ClientToken,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        client_token_created_at_unix_secs: Option<u64>,
        #[serde(default = "default_create_poll_after_secs")]
        poll_after_secs: u32,
    }

    impl NotIssuedCreate {
        pub fn attempt(&self) -> u32 {
            self.attempt
        }

        fn start() -> Self {
            Self {
                attempt: 0,
                client_token: fresh_client_token(),
                client_token_created_at_unix_secs: unix_timestamp_now().ok(),
                poll_after_secs: default_create_poll_after_secs(),
            }
        }

        fn client_token(&self) -> &ClientToken {
            &self.client_token
        }

        pub(super) fn into_in_flight(
            self,
            request: RequestToken,
            identifier: Option<String>,
        ) -> InFlightCreateRequest {
            InFlightCreateRequest::new(
                request,
                CreateRetry::Allowed {
                    attempt: self.attempt,
                },
                identifier,
                self.poll_after_secs,
            )
        }

        pub(crate) fn into_not_applied(self, error: ProviderError) -> NotAppliedCreate {
            NotAppliedCreate(error)
        }
    }

    /// A create client token borrowed from an unsent or fresh create.
    pub(super) struct CreateSendToken<'a>(&'a ClientToken);

    impl CreateSendToken<'_> {
        pub(super) fn as_str(&self) -> &str {
            self.0.as_str()
        }
    }

    /// Proof that no create send was accepted in the running apply.
    pub(crate) struct UnsentCreate {
        not_issued: NotIssuedCreate,
    }

    impl UnsentCreate {
        pub(crate) fn start() -> Self {
            Self {
                not_issued: NotIssuedCreate::start(),
            }
        }

        pub(crate) fn for_poll(not_issued: NotIssuedCreate, _attempt: &impl CcPollAttempt) -> Self {
            Self { not_issued }
        }

        pub(crate) fn into_not_applied(self, error: ProviderError) -> NotAppliedCreate {
            self.not_issued.into_not_applied(error)
        }

        pub(super) fn send_token(&self) -> CreateSendToken<'_> {
            CreateSendToken(self.not_issued.client_token())
        }

        pub(super) fn into_in_flight(
            self,
            request: RequestToken,
            identifier: Option<String>,
        ) -> InFlightCreateRequest {
            self.not_issued.into_in_flight(request, identifier)
        }
    }

    /// A create request whose previous send may have been accepted.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct UnconfirmedCreate {
        #[serde(flatten)]
        retry: CreateRetry,
        resends: u32,
        client_token: ClientToken,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        client_token_created_at_unix_secs: Option<u64>,
        #[serde(default = "default_create_poll_after_secs")]
        poll_after_secs: u32,
    }

    impl UnconfirmedCreate {
        pub fn attempt(&self) -> u32 {
            self.retry.attempt()
        }

        pub fn resends(&self) -> u32 {
            self.resends
        }

        fn client_token(&self) -> &ClientToken {
            &self.client_token
        }

        pub(crate) fn check_resend(&self, now_unix_secs: u64) -> Option<FreshCreate<'_>> {
            FreshToken::check(self, self.client_token_created_at_unix_secs?, now_unix_secs)
                .map(|token| FreshCreate { token })
        }

        pub(super) fn to_in_flight(
            &self,
            request: RequestToken,
            identifier: Option<String>,
        ) -> InFlightCreateRequest {
            InFlightCreateRequest::new(request, self.retry, identifier, self.poll_after_secs)
        }
    }

    /// Proof that an unconfirmed create is inside the client-token window.
    pub(crate) struct FreshCreate<'a> {
        token: FreshToken<&'a UnconfirmedCreate, CLIENT_TOKEN_WINDOW_SECS>,
    }

    impl FreshCreate<'_> {
        pub(super) fn send_token(&self) -> CreateSendToken<'_> {
            CreateSendToken(self.token().client_token())
        }

        pub(super) fn token(&self) -> &UnconfirmedCreate {
            self.token.token()
        }
    }

    /// A create request accepted by CloudControl.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct InFlightCreateRequest {
        request: RequestToken,
        #[serde(flatten)]
        retry: CreateRetry,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        identifier: Option<String>,
        #[serde(default = "default_create_poll_after_secs")]
        poll_after_secs: u32,
    }

    impl InFlightCreateRequest {
        pub fn request(&self) -> &RequestToken {
            &self.request
        }

        pub fn attempt(&self) -> u32 {
            self.retry.attempt()
        }

        pub fn identifier(&self) -> Option<&str> {
            self.identifier.as_deref()
        }

        fn new(
            request: RequestToken,
            retry: CreateRetry,
            identifier: Option<String>,
            poll_after_secs: u32,
        ) -> Self {
            Self {
                request,
                retry,
                identifier,
                poll_after_secs,
            }
        }

        pub(super) fn with_identifier(self, identifier: Option<String>) -> Self {
            Self { identifier, ..self }
        }
    }

    /// Proof that an accepted create reached a terminal failure.
    #[derive(Debug)]
    pub(crate) struct TerminallyFailedCreate {
        request: InFlightCreateRequest,
        status: OperationStatus,
    }

    impl TerminallyFailedCreate {
        pub(super) fn from_status(
            request: InFlightCreateRequest,
            status: OperationStatus,
        ) -> Option<Self> {
            matches!(
                status,
                OperationStatus::Failed | OperationStatus::CancelComplete
            )
            .then_some(Self { request, status })
        }

        pub(crate) fn status(&self) -> &OperationStatus {
            &self.status
        }

        pub(crate) fn identifier(&self) -> Option<&str> {
            self.request.identifier()
        }

        /// Mint a new ClientToken for a create polled by the apply that recorded it.
        /// Returns the new create and the attempt that failed. A resume has no
        /// `CcPollAttempt`, and a create it sent again is `Forbidden`.
        pub(crate) fn retry_after_terminal_failure(
            self,
            max_attempts: u32,
            _attempt: &impl CcPollAttempt,
        ) -> Result<(NotIssuedCreate, u32), Self> {
            match self.request.retry {
                CreateRetry::Allowed { attempt } if attempt < max_attempts => Ok((
                    NotIssuedCreate {
                        attempt: attempt + 1,
                        client_token: fresh_client_token(),
                        client_token_created_at_unix_secs: unix_timestamp_now().ok(),
                        poll_after_secs: self.request.poll_after_secs,
                    },
                    attempt,
                )),
                CreateRetry::Allowed { .. } | CreateRetry::Forbidden { .. } => Err(self),
            }
        }

        pub(crate) fn into_not_applied(self, error: ProviderError) -> NotAppliedCreate {
            NotAppliedCreate(error)
        }
    }

    /// A create failure backed by proof that no send was accepted
    /// (`UnsentCreate`) or that an accepted create terminally failed
    /// (`TerminallyFailedCreate`) and the ownership decision leaves no resource.
    #[derive(Debug)]
    #[doc(hidden)]
    pub struct NotAppliedCreate(ProviderError);

    impl NotAppliedCreate {
        pub fn into_error(self) -> ProviderError {
            self.0
        }

        pub(crate) fn for_resource(self, id: carina_core::resource::ResourceId) -> Self {
            Self(self.0.for_resource(id))
        }
    }

    /// Mutation continuations that can be carried before an identifier is known.
    #[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(tag = "phase", rename_all = "snake_case")]
    pub enum CcCreateOperation {
        /// No send was accepted during the running apply; loading loses this proof.
        NotIssued(NotIssuedCreate),
        /// A create send may have been accepted; resend only the same client token.
        Unconfirmed(UnconfirmedCreate),
        /// CloudControl accepted the create and returned a request token.
        InFlight(InFlightCreateRequest),
    }

    /// An unconfirmed create loaded from state. Resumes send it through `for_resend`,
    /// which forbids a later retry with a new ClientToken. Converting it back to a
    /// `CcCreateOperation` is for keeping the row as loaded, not for sending it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LoadedUnconfirmedCreate(UnconfirmedCreate);

    impl LoadedUnconfirmedCreate {
        pub(crate) fn for_resend(&self) -> UnconfirmedCreate {
            UnconfirmedCreate {
                retry: self.0.retry.forbid(),
                ..self.0.clone()
            }
        }
    }

    impl From<LoadedUnconfirmedCreate> for CcCreateOperation {
        /// The row as loaded, for preserving it without a send.
        fn from(create: LoadedUnconfirmedCreate) -> Self {
            Self::Unconfirmed(create.0)
        }
    }

    /// A saved create cannot prove that no send was accepted.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum CcLoadedCreateOperation {
        Unconfirmed(LoadedUnconfirmedCreate),
        InFlight(InFlightCreateRequest),
    }

    impl From<CcCreateOperation> for CcLoadedCreateOperation {
        fn from(operation: CcCreateOperation) -> Self {
            match operation {
                CcCreateOperation::NotIssued(create) => {
                    Self::Unconfirmed(LoadedUnconfirmedCreate(UnconfirmedCreate {
                        retry: CreateRetry::Allowed {
                            attempt: create.attempt,
                        },
                        resends: 1,
                        client_token: create.client_token,
                        client_token_created_at_unix_secs: create.client_token_created_at_unix_secs,
                        poll_after_secs: create.poll_after_secs,
                    }))
                }
                CcCreateOperation::Unconfirmed(create) => {
                    Self::Unconfirmed(LoadedUnconfirmedCreate(create))
                }
                CcCreateOperation::InFlight(create) => Self::InFlight(create),
            }
        }
    }

    impl From<CcLoadedCreateOperation> for CcCreateOperation {
        fn from(operation: CcLoadedCreateOperation) -> Self {
            match operation {
                CcLoadedCreateOperation::Unconfirmed(create) => create.into(),
                CcLoadedCreateOperation::InFlight(create) => Self::InFlight(create),
            }
        }
    }

    /// A host continuation, including the identifier-only read-back phase.
    /// The untagged operation arm retains the persisted mutation token JSON.
    #[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(tag = "phase", rename_all = "snake_case", from = "CreateTokenWire")]
    pub enum CcCreateToken {
        ReadBack(ReadBackContinuation),
        #[serde(untagged)]
        Operation(CcCreateOperation),
    }

    impl std::fmt::Debug for CcCreateToken {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::Operation(operation) => std::fmt::Debug::fmt(operation, f),
                Self::ReadBack(read_back) => f.debug_tuple("ReadBack").field(read_back).finish(),
            }
        }
    }

    // Decode the original tagged representation directly so malformed operation
    // payloads retain their specific validation error instead of an untagged error.
    #[derive(Deserialize)]
    #[serde(tag = "phase", rename_all = "snake_case")]
    enum CreateTokenWire {
        NotIssued(NotIssuedCreate),
        Unconfirmed(UnconfirmedCreate),
        InFlight(InFlightCreateRequest),
        ReadBack(ReadBackContinuation),
    }

    impl From<CreateTokenWire> for CcCreateToken {
        fn from(wire: CreateTokenWire) -> Self {
            match wire {
                CreateTokenWire::NotIssued(create) => create.into(),
                CreateTokenWire::Unconfirmed(create) => create.into(),
                CreateTokenWire::InFlight(create) => create.into(),
                CreateTokenWire::ReadBack(read_back) => Self::ReadBack(read_back),
            }
        }
    }

    impl PhasedToken for CcCreateToken {
        type Operation = CcCreateOperation;

        fn from_operation(operation: CcCreateOperation) -> Self {
            Self::Operation(operation)
        }

        fn into_operation(self) -> Result<CcCreateOperation, Self> {
            match self {
                Self::Operation(operation) => Ok(operation),
                Self::ReadBack(_) => Err(self),
            }
        }

        fn operation(&self) -> Option<&CcCreateOperation> {
            match self {
                Self::Operation(operation) => Some(operation),
                Self::ReadBack(_) => None,
            }
        }
    }

    impl std::fmt::Debug for CcCreateOperation {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::NotIssued(create) => f
                    .debug_struct("NotIssued")
                    .field("attempt", &create.attempt)
                    .field("poll_after_secs", &create.poll_after_secs)
                    .finish(),
                Self::Unconfirmed(create) => f
                    .debug_struct("Unconfirmed")
                    .field("retry", &create.retry)
                    .field("resends", &create.resends)
                    .field("poll_after_secs", &create.poll_after_secs)
                    .finish(),
                Self::InFlight(create) => f
                    .debug_struct("InFlight")
                    .field("request", &create.request)
                    .field("retry", &create.retry)
                    .field("identifier", &create.identifier)
                    .field("poll_after_secs", &create.poll_after_secs)
                    .finish(),
            }
        }
    }

    impl CcCreateOperation {
        pub fn identifier(&self) -> Option<&str> {
            match self {
                Self::NotIssued(_) | Self::Unconfirmed(_) => None,
                Self::InFlight(create) => create.identifier(),
            }
        }

        pub fn attempt(&self) -> u32 {
            match self {
                Self::NotIssued(create) => create.attempt(),
                Self::Unconfirmed(create) => create.attempt(),
                Self::InFlight(create) => create.attempt(),
            }
        }

        pub fn poll_after_secs(&self) -> u32 {
            match self {
                Self::NotIssued(create) => create.poll_after_secs,
                Self::Unconfirmed(create) => create.poll_after_secs,
                Self::InFlight(create) => create.poll_after_secs,
            }
        }

        #[doc(hidden)]
        pub fn with_poll_after_secs(mut self, poll_after_secs: u32) -> Self {
            match &mut self {
                Self::NotIssued(create) => create.poll_after_secs = poll_after_secs,
                Self::Unconfirmed(create) => create.poll_after_secs = poll_after_secs,
                Self::InFlight(create) => create.poll_after_secs = poll_after_secs,
            }
            self
        }

        pub(crate) fn with_identifier(self, identifier: Option<String>) -> Self {
            match self {
                Self::InFlight(create) => Self::InFlight(create.with_identifier(identifier)),
                token @ (Self::NotIssued(_) | Self::Unconfirmed(_)) => token,
            }
        }
    }

    impl CcCreateToken {
        pub fn identifier(&self) -> Option<&str> {
            match self {
                Self::Operation(operation) => operation.identifier(),
                Self::ReadBack(read_back) => Some(read_back.identifier().as_str()),
            }
        }

        pub fn attempt(&self) -> u32 {
            match self {
                Self::Operation(operation) => operation.attempt(),
                Self::ReadBack(_) => 0,
            }
        }

        /// Cadence re-emitted together with an error-bearing continuation.
        pub fn poll_after_secs(&self) -> u32 {
            match self {
                Self::Operation(operation) => operation.poll_after_secs(),
                Self::ReadBack(_) => super::POLL_AFTER_SECS,
            }
        }

        #[doc(hidden)]
        pub fn with_poll_after_secs(self, poll_after_secs: u32) -> Self {
            match self {
                Self::Operation(operation) => {
                    Self::Operation(operation.with_poll_after_secs(poll_after_secs))
                }
                read_back @ Self::ReadBack(_) => read_back,
            }
        }
    }

    impl From<CcCreateOperation> for CcCreateToken {
        fn from(operation: CcCreateOperation) -> Self {
            Self::Operation(operation)
        }
    }

    impl From<NotIssuedCreate> for CcCreateOperation {
        fn from(create: NotIssuedCreate) -> Self {
            Self::NotIssued(create)
        }
    }

    impl From<NotIssuedCreate> for CcCreateToken {
        fn from(create: NotIssuedCreate) -> Self {
            Self::Operation(create.into())
        }
    }

    impl From<UnconfirmedCreate> for CcCreateOperation {
        fn from(create: UnconfirmedCreate) -> Self {
            Self::Unconfirmed(create)
        }
    }

    impl From<UnconfirmedCreate> for CcCreateToken {
        fn from(create: UnconfirmedCreate) -> Self {
            Self::Operation(create.into())
        }
    }

    impl From<InFlightCreateRequest> for CcCreateOperation {
        fn from(create: InFlightCreateRequest) -> Self {
            Self::InFlight(create)
        }
    }

    impl From<InFlightCreateRequest> for CcCreateToken {
        fn from(create: InFlightCreateRequest) -> Self {
            Self::Operation(create.into())
        }
    }

    pub(super) trait NotIssuedPhase: Sized {
        type NotIssued;
        type Unconfirmed;

        fn attempt(&self) -> u32;
        fn into_not_issued(self) -> Self::NotIssued;
        fn retry_not_issued(self) -> Self::NotIssued;
        fn into_unconfirmed(self, resends: u32) -> Self::Unconfirmed;
    }

    pub(super) trait UnconfirmedPhase: Sized {
        fn resends(&self) -> u32;
        fn resend(&self, resends: u32) -> Self;
    }

    impl NotIssuedPhase for UnsentCreate {
        type NotIssued = NotIssuedCreate;
        type Unconfirmed = UnconfirmedCreate;

        fn attempt(&self) -> u32 {
            self.not_issued.attempt
        }

        fn into_not_issued(self) -> Self::NotIssued {
            self.not_issued
        }

        fn retry_not_issued(mut self) -> Self::NotIssued {
            self.not_issued.attempt += 1;
            self.not_issued
        }

        fn into_unconfirmed(self, resends: u32) -> Self::Unconfirmed {
            UnconfirmedCreate {
                retry: CreateRetry::Allowed {
                    attempt: self.not_issued.attempt,
                },
                resends,
                client_token: self.not_issued.client_token,
                client_token_created_at_unix_secs: self
                    .not_issued
                    .client_token_created_at_unix_secs,
                poll_after_secs: self.not_issued.poll_after_secs,
            }
        }
    }

    impl UnconfirmedPhase for UnconfirmedCreate {
        fn resends(&self) -> u32 {
            self.resends
        }

        fn resend(&self, resends: u32) -> Self {
            Self {
                retry: self.retry,
                resends,
                client_token: self.client_token.clone(),
                client_token_created_at_unix_secs: self.client_token_created_at_unix_secs,
                poll_after_secs: self.poll_after_secs,
            }
        }
    }

    impl NotIssuedPhase for NotIssuedRequest {
        type NotIssued = Self;
        type Unconfirmed = UnconfirmedRequest;

        fn attempt(&self) -> u32 {
            self.attempt
        }

        fn into_not_issued(self) -> Self::NotIssued {
            self
        }

        fn retry_not_issued(mut self) -> Self::NotIssued {
            self.attempt += 1;
            self
        }

        fn into_unconfirmed(self, resends: u32) -> Self::Unconfirmed {
            UnconfirmedRequest {
                attempt: self.attempt,
                resends,
                client_token: self.client_token,
            }
        }
    }

    impl UnconfirmedPhase for UnconfirmedRequest {
        fn resends(&self) -> u32 {
            self.resends
        }

        fn resend(&self, resends: u32) -> Self {
            Self {
                attempt: self.attempt,
                resends,
                client_token: self.client_token.clone(),
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn unsent_create_at(client_token_created_at_unix_secs: Option<u64>) -> UnsentCreate {
            let mut create = UnsentCreate::start();
            create.not_issued.client_token_created_at_unix_secs = client_token_created_at_unix_secs;
            create
        }

        fn in_flight_request() -> InFlightRequest {
            InFlightRequest::new(RequestToken::from("request"), 3)
        }

        fn in_flight_create() -> InFlightCreateRequest {
            InFlightCreateRequest::new(
                RequestToken::from("create"),
                CreateRetry::Allowed { attempt: 3 },
                None,
                super::super::POLL_AFTER_SECS,
            )
        }

        #[test]
        fn terminal_failure_witnesses_accept_only_failed_and_cancel_complete() {
            for status in [
                OperationStatus::Pending,
                OperationStatus::InProgress,
                OperationStatus::CancelInProgress,
                OperationStatus::Success,
            ] {
                assert!(
                    TerminallyFailedRequest::from_status(in_flight_request(), status.clone())
                        .is_none(),
                    "{} must not prove terminal request failure",
                    status.as_str()
                );
                assert!(
                    TerminallyFailedCreate::from_status(in_flight_create(), status.clone())
                        .is_none(),
                    "{} must not prove terminal create failure",
                    status.as_str()
                );
            }

            for status in [OperationStatus::Failed, OperationStatus::CancelComplete] {
                assert!(
                    TerminallyFailedRequest::from_status(in_flight_request(), status.clone())
                        .is_some(),
                    "{} must prove terminal request failure",
                    status.as_str()
                );
                assert!(
                    TerminallyFailedCreate::from_status(in_flight_create(), status.clone())
                        .is_some(),
                    "{} must prove terminal create failure",
                    status.as_str()
                );
            }
        }

        #[test]
        fn create_continuation_retains_poll_cadence_across_phases_and_serde() {
            let not_issued =
                match CcCreateToken::from(NotIssuedCreate::start()).with_poll_after_secs(37) {
                    CcCreateToken::Operation(CcCreateOperation::NotIssued(token)) => token,
                    _ => unreachable!(),
                };
            let unconfirmed =
                UnsentCreate::for_poll(not_issued, &super::super::tests::poll_attempt())
                    .into_unconfirmed(1);
            assert_eq!(
                CcCreateToken::from(unconfirmed.clone()).poll_after_secs(),
                37
            );

            let accepted = unconfirmed.to_in_flight(
                RequestToken::from("cadence-request"),
                Some("physical-id".to_string()),
            );
            let continuation = CcCreateToken::from(accepted);
            assert_eq!(continuation.poll_after_secs(), 37);

            let json = serde_json::to_string(&continuation).expect("serialize continuation");
            let decoded: CcCreateToken =
                serde_json::from_str(&json).expect("deserialize continuation");
            assert_eq!(decoded, continuation);
            assert_eq!(decoded.poll_after_secs(), 37);
        }

        #[test]
        fn unconfirmed_create_accepts_last_second_inside_resend_window() {
            let create = unsent_create_at(Some(1_000_000)).into_unconfirmed(1);
            let fresh = create
                .check_resend(1_128_699)
                .expect("the last second before 35 hours 45 minutes is safe");
            assert!(std::ptr::eq(fresh.token(), &create));
            assert_eq!(fresh.token.first_used_at_unix_secs(), 1_000_000);
        }

        #[test]
        fn unconfirmed_create_refuses_first_second_outside_resend_window() {
            let create = unsent_create_at(Some(1_000_000)).into_unconfirmed(1);
            assert!(create.check_resend(1_128_700).is_none());
        }

        #[test]
        fn unconfirmed_create_refuses_creation_time_in_the_future() {
            let create = unsent_create_at(Some(1_000_000)).into_unconfirmed(1);
            assert!(create.check_resend(999_999).is_none());
        }

        #[test]
        fn unconfirmed_create_without_creation_time_cannot_prove_freshness() {
            let json = serde_json::json!({
                "phase": "unconfirmed",
                "attempt": 0,
                "resends": 1,
                "client_token": "released-token",
                "poll_after_secs": 37,
            });
            let CcCreateToken::Operation(CcCreateOperation::Unconfirmed(create)) =
                serde_json::from_value::<CcCreateToken>(json.clone()).unwrap()
            else {
                panic!("a released unconfirmed token must remain decodable");
            };
            assert!(create.check_resend(1_000_000).is_none());
            assert_eq!(
                serde_json::to_value(CcCreateToken::from(create)).unwrap(),
                json
            );
        }

        #[test]
        fn create_round_trips_and_resends_with_original_creation_time() {
            let create = unsent_create_at(Some(1_000_000)).into_unconfirmed(1);
            let continuation = CcCreateToken::from(create.clone());
            let json = serde_json::to_string(&continuation).unwrap();
            assert_eq!(
                serde_json::from_str::<CcCreateToken>(&json).unwrap(),
                continuation
            );
            assert_eq!(
                serde_json::to_value(&continuation).unwrap()["client_token_created_at_unix_secs"],
                1_000_000
            );

            let resent = create.resend(2);
            assert_eq!(resent.client_token_created_at_unix_secs, Some(1_000_000));
            assert!(resent.check_resend(1_128_700).is_none());
        }

        #[test]
        fn not_sent_create_retry_keeps_client_token_creation_time() {
            for creation_time in [Some(1_000_000), None] {
                let create = unsent_create_at(creation_time);
                let client_token = create.not_issued.client_token().clone();
                let retry = create.retry_not_issued();
                assert_eq!(retry.client_token(), &client_token);
                assert_eq!(retry.attempt(), 1);
                assert_eq!(retry.client_token_created_at_unix_secs, creation_time);

                let resent = UnsentCreate::for_poll(retry, &super::super::tests::poll_attempt())
                    .into_unconfirmed(1);
                assert_eq!(resent.client_token_created_at_unix_secs, creation_time);
                assert_eq!(
                    resent.check_resend(1_000_000).is_some(),
                    creation_time.is_some()
                );
                assert!(resent.check_resend(2_000_000).is_none());
            }
        }

        #[test]
        fn loaded_not_issued_create_is_unconfirmed_with_original_token_time_attempt_and_cadence() {
            for creation_time in [Some(1_000_000), None] {
                let mut stored = serde_json::json!({
                    "phase": "not_issued",
                    "attempt": 3,
                    "client_token": "stored-token",
                    "poll_after_secs": 37,
                });
                if let Some(time) = creation_time {
                    stored["client_token_created_at_unix_secs"] = time.into();
                }
                let operation =
                    serde_json::from_value::<CcCreateOperation>(stored.clone()).unwrap();
                let loaded = CcLoadedCreateOperation::from(operation);
                let CcLoadedCreateOperation::Unconfirmed(ref create) = loaded else {
                    panic!("a saved not-issued create must be unconfirmed");
                };
                let create = &create.0;
                assert_eq!(create.client_token().as_str(), "stored-token");
                assert_eq!(create.client_token_created_at_unix_secs, creation_time);
                assert_eq!(create.attempt(), 3);
                assert_eq!(create.poll_after_secs, 37);
                assert_eq!(create.resends(), 1);
                stored["phase"] = "unconfirmed".into();
                stored["resends"] = 1.into();
                assert_eq!(
                    serde_json::to_value(CcCreateOperation::from(loaded)).unwrap(),
                    stored
                );
            }
        }

        #[test]
        fn decoded_create_without_client_token_mints_one_without_creation_time() {
            let stored = serde_json::json!({"phase": "not_issued", "attempt": 3});
            let operation = serde_json::from_value::<CcCreateOperation>(stored).unwrap();
            let CcLoadedCreateOperation::Unconfirmed(create) = operation.into() else {
                panic!("a saved not-issued create must be unconfirmed");
            };
            let create = create.0;
            assert!(!create.client_token().as_str().is_empty());
            assert_eq!(create.client_token_created_at_unix_secs, None);
            assert!(create.check_resend(1_000_000).is_none());
        }

        #[test]
        fn resent_loaded_create_forbids_a_new_client_token_through_every_phase() {
            // Rows of released versions, without `new_client_token_forbidden`.
            for stored in [
                serde_json::json!({"phase":"not_issued", "attempt":3, "client_token":"stored"}),
                serde_json::json!({"phase":"unconfirmed", "attempt":3, "resends":1, "client_token":"stored"}),
            ] {
                let operation = serde_json::from_value::<CcCreateOperation>(stored).unwrap();
                let CcLoadedCreateOperation::Unconfirmed(loaded) = operation.into() else {
                    panic!("a saved unaccepted create must be unconfirmed");
                };
                let kept = serde_json::to_value(CcCreateOperation::from(loaded.clone())).unwrap();
                assert_eq!(kept.get("new_client_token_forbidden"), None);

                let resent = loaded.for_resend().resend(2);
                let in_flight = resent.to_in_flight("request".into(), None);
                for operation in [
                    CcCreateOperation::from(resent),
                    CcCreateOperation::from(in_flight),
                ] {
                    let json = serde_json::to_value(&operation).unwrap();
                    assert_eq!(json["new_client_token_forbidden"], true);
                    assert_eq!(json["attempt"], 3);
                    let decoded: CcCreateOperation = serde_json::from_value(json).unwrap();
                    assert_eq!(decoded, operation);
                }
            }
        }

        #[test]
        fn only_an_allowed_create_mints_a_new_client_token_after_a_terminal_failure() {
            for (forbidden, attempt, expected) in
                [(false, 1, Some(2)), (false, 2, None), (true, 0, None)]
            {
                let request: InFlightCreateRequest = serde_json::from_value(serde_json::json!({
                    "request": "failed", "attempt": attempt,
                    "new_client_token_forbidden": forbidden,
                }))
                .unwrap();
                let failure =
                    TerminallyFailedCreate::from_status(request, OperationStatus::Failed).unwrap();
                let retry =
                    failure.retry_after_terminal_failure(2, &super::super::tests::poll_attempt());
                assert_eq!(retry.ok().map(|(create, _)| create.attempt()), expected);
            }
        }

        #[test]
        fn main_shaped_tokens_round_trip_in_every_create_phase() {
            for json in [
                serde_json::json!({"phase":"not_issued", "attempt":0, "client_token":"main", "poll_after_secs":37}),
                serde_json::json!({"phase":"unconfirmed", "attempt":0, "resends":1, "client_token":"main", "poll_after_secs":37}),
                serde_json::json!({"phase":"in_flight", "attempt":0, "request":"main", "identifier":"physical-id", "poll_after_secs":37}),
                serde_json::json!({"phase":"in_flight", "attempt":0, "request":"main", "poll_after_secs":37}),
                serde_json::json!({"phase":"read_back", "identifier":"physical-id", "resource_type":"ec2.Vpc"}),
            ] {
                let token: CcCreateToken = serde_json::from_value(json.clone()).unwrap();
                assert_eq!(serde_json::to_value(token).unwrap(), json);
            }
        }

        #[test]
        fn pre_v13_create_continuation_defaults_to_existing_poll_cadence() {
            let decoded: CcCreateToken = serde_json::from_value(serde_json::json!({
                "phase": "in_flight",
                "request": "legacy-request",
                "attempt": 1
            }))
            .expect("legacy continuation should remain decodable");

            assert_eq!(decoded.poll_after_secs(), super::super::POLL_AFTER_SECS);
        }
    }
}

pub use client_token::{
    CcCreateOperation, CcCreateToken, CcLoadedCreateOperation, CcRequestPhase, ClientToken,
    InFlightCreateRequest, InFlightRequest, LoadedUnconfirmedCreate, NotAppliedCreate,
    NotIssuedCreate, NotIssuedRequest, UnconfirmedCreate, UnconfirmedRequest,
};
use client_token::{CreateSendToken, NotIssuedPhase, TerminallyFailedRequest, UnconfirmedPhase};
pub(crate) use client_token::{FreshCreate, TerminallyFailedCreate, UnsentCreate};

/// Continuation state for a CloudControl update operation.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "phase",
    content = "continuation",
    rename_all = "snake_case",
    from = "UpdateTokenWire"
)]
pub enum CcUpdateToken {
    ReadBack(UpdateReadBackContinuation),
    #[serde(untagged)]
    Operation(CcRequestPhase),
}

// Keep the released operation tags flat and the read-back continuation envelope.
#[derive(Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
enum UpdateTokenWire {
    NotIssued(NotIssuedRequest),
    Unconfirmed(UnconfirmedRequest),
    InFlight(InFlightRequest),
    ReadBack {
        continuation: UpdateReadBackContinuation,
    },
}

impl From<UpdateTokenWire> for CcUpdateToken {
    fn from(wire: UpdateTokenWire) -> Self {
        match wire {
            UpdateTokenWire::NotIssued(request) => Self::Operation(request.into()),
            UpdateTokenWire::Unconfirmed(request) => Self::Operation(request.into()),
            UpdateTokenWire::InFlight(request) => Self::Operation(request.into()),
            UpdateTokenWire::ReadBack { continuation } => Self::ReadBack(continuation),
        }
    }
}

impl std::fmt::Debug for CcUpdateToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Operation(operation) => std::fmt::Debug::fmt(operation, f),
            Self::ReadBack(read_back) => f.debug_tuple("ReadBack").field(read_back).finish(),
        }
    }
}

impl PhasedToken for CcUpdateToken {
    type Operation = CcRequestPhase;

    fn from_operation(operation: CcRequestPhase) -> Self {
        Self::Operation(operation)
    }

    fn into_operation(self) -> Result<CcRequestPhase, Self> {
        match self {
            Self::Operation(operation) => Ok(operation),
            Self::ReadBack(_) => Err(self),
        }
    }

    fn operation(&self) -> Option<&CcRequestPhase> {
        match self {
            Self::Operation(operation) => Some(operation),
            Self::ReadBack(_) => None,
        }
    }
}

/// Continuation state for a CloudControl delete operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "phase", content = "request", rename_all = "snake_case")]
pub enum CcDeleteToken {
    DetachIgw(CcRequestPhase),
    Delete(CcRequestPhase),
}

type CcWaitStep = OperationStep<WaitOutcome, ProviderError, CcRequestPhase>;
pub(crate) type CcUpdateWaitStep = CcWaitStep;
pub(crate) type CcDeleteWaitStep = OperationStep<(), ProviderError, CcRequestPhase>;

const FIRST_POLL_AFTER_SECS: u32 = 1;
const POLL_AFTER_SECS: u32 = 5;

#[derive(Debug)]
enum RequestStatusStep {
    Pending(InFlightRequest),
    Done(WaitOutcome),
    RetryableFailure {
        failure: TerminallyFailedRequest,
        error: ProviderError,
    },
}

#[derive(Debug)]
pub(crate) enum CcCreateSend {
    Pending(CcCreatePending),
    Preserve {
        token: UnconfirmedCreate,
        error: InFlightCreate,
    },
}

#[derive(Debug)]
pub(crate) struct CcCreatePending {
    pub(crate) token: CcCreateOperation,
    pub(crate) poll_after_secs: u32,
}

#[derive(Debug)]
#[doc(hidden)]
pub struct InFlightCreate(ProviderError);

impl InFlightCreate {
    pub(crate) fn new(error: ProviderError) -> Self {
        Self(error)
    }

    pub fn into_error(self) -> ProviderError {
        self.0
    }

    pub(crate) fn map_error(self, map: impl FnOnce(ProviderError) -> ProviderError) -> Self {
        Self(map(self.0))
    }
}

#[derive(Debug)]
pub(crate) enum CcCreateStatus {
    Pending {
        token: InFlightCreateRequest,
        poll_after_secs: u32,
    },
    Success {
        token: InFlightCreateRequest,
        success: CreateSucceeded,
    },
    Failed(ClassifiedCreateFailure),
    RequestTokenNotFound {
        token: InFlightCreateRequest,
        error: DeferredCreateError,
    },
    StatusError {
        token: InFlightCreateRequest,
        error: ProviderError,
        poll_after_secs: u32,
    },
}

#[derive(Debug, Clone, Copy)]
struct RetryPolicy {
    action: &'static str,
    unknown_outcome_context: &'static str,
    max_attempts: u32,
    initial_delay_secs: u64,
    max_delay_secs: u64,
}

impl RetryPolicy {
    fn delay_secs(self, attempt: u32) -> u32 {
        let multiplier = 2_u64.saturating_pow(attempt);
        u32::try_from(
            self.initial_delay_secs
                .saturating_mul(multiplier)
                .min(self.max_delay_secs),
        )
        .expect("CloudControl retry delay constants fit in u32")
    }
}

#[derive(Debug)]
enum NotIssuedDecision<NotIssued, Unconfirmed> {
    Retry {
        pending: NotIssued,
        delay_secs: u32,
    },
    Unconfirmed {
        pending: Unconfirmed,
        delay_secs: u32,
    },
    Preserve {
        pending: Unconfirmed,
    },
    Fail {
        not_issued: NotIssued,
    },
}

#[derive(Debug)]
enum UnconfirmedDecision<Unconfirmed> {
    Resend {
        pending: Unconfirmed,
        delay_secs: u32,
    },
    Preserve,
}

#[derive(Debug)]
struct CloudControlResourceSubject {
    type_name: String,
    identifier: Option<String>,
}

impl CloudControlResourceSubject {
    fn type_only(type_name: &str) -> Self {
        Self {
            type_name: type_name.to_string(),
            identifier: None,
        }
    }

    fn identified(type_name: &str, identifier: &str) -> Self {
        Self {
            type_name: type_name.to_string(),
            identifier: Some(identifier.to_string()),
        }
    }
}

impl std::fmt::Display for CloudControlResourceSubject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "resource type {}", self.type_name)?;
        if let Some(identifier) = &self.identifier {
            write!(f, ", identifier {identifier}")?;
        }
        Ok(())
    }
}

#[derive(Debug)]
struct CloudControlRequestToken(String);

impl std::fmt::Display for CloudControlRequestToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "request token {}", self.0)
    }
}

impl AwsccProvider {
    /// Get a resource by identifier using Cloud Control API
    pub async fn cc_get_resource(
        &self,
        type_name: &str,
        identifier: &str,
    ) -> Result<Option<serde_json::Value>, ReadFailure> {
        let result = self
            .cloudcontrol_client
            .inner()
            .get_resource()
            .type_name(type_name)
            .identifier(identifier)
            .send()
            .await;

        match result {
            Ok(response) => {
                if let Some(desc) = response.resource_description()
                    && let Some(props_str) = desc.properties()
                {
                    let props = super::parse_resource_properties(props_str)?;
                    Ok(Some(props))
                } else {
                    Ok(None)
                }
            }
            Err(e) => {
                if Self::is_not_found_error(&e) {
                    Ok(None)
                } else {
                    let transience = Self::read_error_transience(&e);
                    Err(ReadFailure::new(
                        api_error_with_meta_and_subject(
                            "Failed to get resource",
                            "cloudcontrol.GetResource",
                            CloudControlResourceSubject::identified(type_name, identifier),
                            e,
                        ),
                        transience,
                    ))
                }
            }
        }
    }

    /// Read retry policy is independent of mutation resend safety. Keep the
    /// guard's typed pre-send classification and the SDK's service metadata.
    pub(crate) fn read_error_transience<E>(error: &SdkError<E, HttpResponse>) -> Transience
    where
        E: std::error::Error + ProvideErrorKind + ProvideErrorMetadata + 'static,
    {
        match SendClassification::of(error) {
            SendClassification::NotSent(transience)
            | SendClassification::MaybeSent {
                final_attempt: FinalAttempt::NotSent(transience),
            } => return transience,
            SendClassification::Rejected
            | SendClassification::MaybeSent {
                final_attempt: FinalAttempt::Sent,
            } => {}
        }
        match error {
            SdkError::ConstructionFailure(_) => Transience::Permanent,
            SdkError::TimeoutError(_) => Transience::Transient,
            SdkError::DispatchFailure(context) => {
                use aws_smithy_types::retry::ErrorKind;
                match context.as_connector_error() {
                    Some(connector)
                        if connector.is_timeout()
                            || connector.is_io()
                            || matches!(
                                connector.as_other(),
                                Some(
                                    ErrorKind::TransientError
                                        | ErrorKind::ThrottlingError
                                        | ErrorKind::ServerError
                                )
                            ) =>
                    {
                        Transience::Transient
                    }
                    Some(_) | None => Transience::Permanent,
                }
            }
            SdkError::ServiceError(service) => {
                use aws_runtime::retries::classifiers::{THROTTLING_ERRORS, TRANSIENT_ERRORS};
                use aws_smithy_types::retry::ErrorKind;
                let transient_code =
                    ProvideErrorMetadata::code(service.err()).is_some_and(|code| {
                        THROTTLING_ERRORS.contains(&code) || TRANSIENT_ERRORS.contains(&code)
                    });
                if error
                    .raw_response()
                    .is_some_and(|response| response.status().is_server_error())
                    || service.raw().status().as_u16() == 429
                    || transient_code
                    || matches!(
                        service.err().retryable_error_kind(),
                        Some(
                            ErrorKind::ThrottlingError
                                | ErrorKind::ServerError
                                | ErrorKind::TransientError
                        )
                    )
                {
                    Transience::Transient
                } else {
                    Transience::Permanent
                }
            }
            SdkError::ResponseError(_) => Transience::Permanent,
            _ => Transience::Permanent,
        }
    }

    /// Send a create that is proven not to have been issued.
    pub(crate) async fn send_not_issued_create(
        &self,
        type_name: &str,
        desired_state: serde_json::Value,
        operation_config: Option<&carina_core::schema::OperationConfig>,
        token: UnsentCreate,
    ) -> Result<CcCreateSend, NotAppliedCreate> {
        let retry_policy = Self::request_retry_policy(
            operation_config,
            "creating",
            "Failed to resend create resource; the outcome of the earlier send is unknown",
        );
        self.issue_not_issued_create(type_name, desired_state, token, retry_policy)
            .await
    }

    /// Resend a create whose previous send may have been accepted.
    pub(crate) async fn send_unconfirmed_create(
        &self,
        type_name: &str,
        desired_state: serde_json::Value,
        operation_config: Option<&carina_core::schema::OperationConfig>,
        token: FreshCreate<'_>,
    ) -> Result<CcCreatePending, InFlightCreate> {
        let retry_policy = Self::request_retry_policy(
            operation_config,
            "creating",
            "Failed to resend create resource; the outcome of the earlier send is unknown",
        );
        self.issue_unconfirmed_create(type_name, desired_state, token, retry_policy)
            .await
            .map_err(InFlightCreate::new)
    }

    // Contract checked against aws-sdk-cloudcontrol 1.103.0 on 2026-10-28 for
    // every create/update/delete ClientToken member: within the token window,
    // resending any mutation with the same ClientToken cannot apply it twice.
    // Update/delete tokens are never kept in state, so are re-sent only within
    // one operation. CreateResource API reference, read 2026-12-27:
    // https://docs.aws.amazon.com/cloudcontrolapi/latest/APIReference/API_CreateResource.html
    // "A client token is valid for 36 hours once used. After that, a resource
    // request with the same client token is treated as a new request."
    // Unconfirmed creates are checked against this window before resending.
    async fn send_create_request(
        &self,
        type_name: &str,
        desired_state: &serde_json::Value,
        client_token: CreateSendToken<'_>,
    ) -> Result<CreateResourceOutput, Box<SdkError<CreateResourceError, HttpResponse>>> {
        self.cloudcontrol_client
            .inner()
            .create_resource()
            .type_name(type_name)
            .desired_state(desired_state.to_string())
            .client_token(client_token.as_str())
            .send()
            .await
            .map_err(Box::new)
    }

    async fn issue_not_issued_create(
        &self,
        type_name: &str,
        desired_state: serde_json::Value,
        token: UnsentCreate,
        retry_policy: RetryPolicy,
    ) -> Result<CcCreateSend, NotAppliedCreate> {
        let result = self
            .send_create_request(type_name, &desired_state, token.send_token())
            .await;

        match result {
            Ok(response) => {
                let progress = response.progress_event();
                let request = progress
                    .and_then(ProgressEvent::request_token)
                    .filter(|request| !request.is_empty())
                    .map(RequestToken::from);
                let identifier = progress
                    .and_then(ProgressEvent::identifier)
                    .filter(|identifier| !identifier.is_empty())
                    .map(ToString::to_string);
                match request {
                    Some(request) => Ok(CcCreateSend::Pending(CcCreatePending {
                        token: token.into_in_flight(request, identifier).into(),
                        poll_after_secs: FIRST_POLL_AFTER_SECS,
                    })),
                    None => {
                        self.diagnostics
                            .emit(carina_plugin_sdk::ProviderEvent::diagnostic(
                                carina_plugin_sdk::EventLevel::Warn,
                                "CloudControl create requires another poll".into(),
                                &carina_core::provider_text::ProviderDiagnostic::new(
                                    CloudControlWarning::AcceptedWithoutToken {
                                        type_name: type_name.into(),
                                        resends: 1,
                                        delay_secs: FIRST_POLL_AFTER_SECS,
                                    },
                                ),
                            ));
                        Ok(CcCreateSend::Pending(CcCreatePending {
                            token: token.into_unconfirmed(1).into(),
                            poll_after_secs: FIRST_POLL_AFTER_SECS,
                        }))
                    }
                }
            }
            Err(error) => {
                match Self::not_issued_retry_decision(
                    &self.diagnostics,
                    error.as_ref(),
                    type_name,
                    token,
                    retry_policy,
                ) {
                    NotIssuedDecision::Retry {
                        pending,
                        delay_secs,
                    } => Ok(CcCreateSend::Pending(CcCreatePending {
                        token: pending.into(),
                        poll_after_secs: delay_secs,
                    })),
                    NotIssuedDecision::Unconfirmed {
                        pending,
                        delay_secs,
                    } => Ok(CcCreateSend::Pending(CcCreatePending {
                        token: pending.into(),
                        poll_after_secs: delay_secs,
                    })),
                    NotIssuedDecision::Preserve { pending } => Ok(CcCreateSend::Preserve {
                        token: pending,
                        error: InFlightCreate::new(api_error_with_meta_and_subject(
                            retry_policy.unknown_outcome_context,
                            "cloudcontrol.CreateResource",
                            CloudControlResourceSubject::type_only(type_name),
                            *error,
                        )),
                    }),
                    NotIssuedDecision::Fail { not_issued } => {
                        Err(not_issued.into_not_applied(api_error_with_meta_and_subject(
                            "Failed to create resource",
                            "cloudcontrol.CreateResource",
                            CloudControlResourceSubject::type_only(type_name),
                            *error,
                        )))
                    }
                }
            }
        }
    }

    async fn issue_unconfirmed_create(
        &self,
        type_name: &str,
        desired_state: serde_json::Value,
        token: FreshCreate<'_>,
        retry_policy: RetryPolicy,
    ) -> ProviderResult<CcCreatePending> {
        let result = self
            .send_create_request(type_name, &desired_state, token.send_token())
            .await;
        let token = token.token();

        match result {
            Ok(response) => {
                let progress = response.progress_event();
                let request = progress
                    .and_then(ProgressEvent::request_token)
                    .filter(|request| !request.is_empty())
                    .map(RequestToken::from);
                let identifier = progress
                    .and_then(ProgressEvent::identifier)
                    .filter(|identifier| !identifier.is_empty())
                    .map(ToString::to_string);
                match request {
                    Some(request) => Ok(CcCreatePending {
                        token: token.to_in_flight(request, identifier).into(),
                        poll_after_secs: FIRST_POLL_AFTER_SECS,
                    }),
                    None => {
                        let delay_secs = retry_policy.delay_secs(token.resends());
                        let resends = token.resends().saturating_add(1);
                        self.diagnostics
                            .emit(carina_plugin_sdk::ProviderEvent::diagnostic(
                                carina_plugin_sdk::EventLevel::Warn,
                                "CloudControl create requires another poll".into(),
                                &carina_core::provider_text::ProviderDiagnostic::new(
                                    CloudControlWarning::AcceptedWithoutToken {
                                        type_name: type_name.into(),
                                        resends,
                                        delay_secs,
                                    },
                                ),
                            ));
                        Ok(CcCreatePending {
                            token: token.resend(resends).into(),
                            poll_after_secs: delay_secs,
                        })
                    }
                }
            }
            Err(error) => {
                match Self::unconfirmed_retry_decision(
                    &self.diagnostics,
                    error.as_ref(),
                    type_name,
                    token,
                    retry_policy,
                ) {
                    UnconfirmedDecision::Resend {
                        pending,
                        delay_secs,
                    } => Ok(CcCreatePending {
                        token: pending.into(),
                        poll_after_secs: delay_secs,
                    }),
                    UnconfirmedDecision::Preserve => Err(api_error_with_meta_and_subject(
                        retry_policy.unknown_outcome_context,
                        "cloudcontrol.CreateResource",
                        CloudControlResourceSubject::type_only(type_name),
                        *error,
                    )),
                }
            }
        }
    }

    /// Fetch and classify one status for an accepted create request.
    pub(crate) async fn cc_create_request_status(
        &self,
        token: InFlightCreateRequest,
    ) -> CcCreateStatus {
        let request = token.request().clone();
        let recorded_identifier = token.identifier().map(ToString::to_string);

        let result = self
            .cloudcontrol_client
            .inner()
            .get_resource_request_status()
            .request_token(request.as_str())
            .send()
            .await;
        let response = match result {
            Ok(response) => response,
            Err(error) if Self::is_request_token_not_found_error(&error) => {
                return CcCreateStatus::RequestTokenNotFound {
                    token,
                    error: DeferredCreateError::new(move |conflict| {
                        api_error_with_create_ownership(
                            "Cloud Control request token is no longer known",
                            "cloudcontrol.GetResourceRequestStatus",
                            CloudControlRequestToken(request.as_str().to_string()),
                            error,
                            conflict,
                        )
                    }),
                };
            }
            Err(error) => {
                return CcCreateStatus::StatusError {
                    token,
                    error: api_error_with_meta_and_subject(
                        "Failed to get operation status",
                        "cloudcontrol.GetResourceRequestStatus",
                        CloudControlRequestToken(request.as_str().to_string()),
                        error,
                    ),
                    poll_after_secs: POLL_AFTER_SECS,
                };
            }
        };

        let Some(progress) = response.progress_event() else {
            return CcCreateStatus::Pending {
                token,
                poll_after_secs: POLL_AFTER_SECS,
            };
        };
        let identifier = progress
            .identifier()
            .filter(|identifier| !identifier.is_empty())
            .map(ToString::to_string)
            .or(recorded_identifier);
        let token = token.with_identifier(identifier.clone());
        match progress.operation_status() {
            None
            | Some(OperationStatus::Pending)
            | Some(OperationStatus::InProgress)
            | Some(OperationStatus::CancelInProgress) => CcCreateStatus::Pending {
                token,
                poll_after_secs: POLL_AFTER_SECS,
            },
            Some(OperationStatus::Success) => CcCreateStatus::Success {
                token,
                success: CreateSucceeded::from_progress(progress).expect("matched SUCCESS"),
            },
            Some(status @ (OperationStatus::Failed | OperationStatus::CancelComplete)) => {
                let failure = TerminallyFailedCreate::from_status(token, status.clone())
                    .expect("matched terminal create status constructs a failure witness");
                CcCreateStatus::Failed(ClassifiedCreateFailure::classify(
                    failure,
                    progress.error_code().cloned(),
                    progress
                        .status_message()
                        .unwrap_or("Unknown error")
                        .to_string(),
                ))
            }
            Some(future_status) => {
                self.diagnostics
                    .emit(carina_plugin_sdk::ProviderEvent::diagnostic(
                        carina_plugin_sdk::EventLevel::Warn,
                        "CloudControl create is still pending".into(),
                        &carina_core::provider_text::ProviderDiagnostic::new(
                            CloudControlWarning::UnknownStatus {
                                status: future_status.clone(),
                            },
                        ),
                    ));
                CcCreateStatus::Pending {
                    token,
                    poll_after_secs: POLL_AFTER_SECS,
                }
            }
        }
    }

    /// Issue one CloudControl update request.
    pub(crate) async fn cc_update_step(
        &self,
        type_name: &str,
        identifier: &str,
        patch_ops: Vec<serde_json::Value>,
        operation_config: Option<&carina_core::schema::OperationConfig>,
    ) -> ProviderResult<CcUpdateWaitStep> {
        if patch_ops.is_empty() {
            return Ok(OperationStep::Done(WaitOutcome::Success {
                identifier: identifier.to_string(),
            }));
        }
        self.cc_poll_update_step(
            type_name,
            identifier,
            patch_ops,
            operation_config,
            CcRequestPhase::start(),
        )
        .await
    }

    /// Perform one poll or re-issue step for a pending update.
    pub(crate) async fn cc_poll_update_step(
        &self,
        type_name: &str,
        identifier: &str,
        patch_ops: Vec<serde_json::Value>,
        operation_config: Option<&carina_core::schema::OperationConfig>,
        token: CcRequestPhase,
    ) -> ProviderResult<CcUpdateWaitStep> {
        let retry_policy = Self::request_retry_policy(
            operation_config,
            "updating",
            "Failed to resend update resource; the outcome of the earlier send is unknown",
        );
        let step = match token {
            CcRequestPhase::NotIssued(token) => {
                self.issue_not_issued_update(type_name, identifier, patch_ops, token, retry_policy)
                    .await?
            }
            CcRequestPhase::Unconfirmed(token) => {
                self.issue_unconfirmed_update(type_name, identifier, patch_ops, token, retry_policy)
                    .await?
            }
            CcRequestPhase::InFlight(token) => {
                self.poll_in_flight_phase(type_name, token, retry_policy, OperationKind::Update)
                    .await?
            }
        };
        Ok(match step {
            OperationStep::Done(outcome) => {
                OperationStep::Done(Self::outcome_with_identifier(outcome, identifier))
            }
            OperationStep::Verdict(error) => OperationStep::Verdict(error),
            OperationStep::Pending {
                pending,
                poll_after_secs,
                phase,
            } => OperationStep::Pending {
                pending,
                poll_after_secs,
                phase,
            },
        })
    }

    async fn send_update_request(
        &self,
        type_name: &str,
        identifier: &str,
        patch_ops: Vec<serde_json::Value>,
        client_token: &ClientToken,
    ) -> ProviderResult<
        Result<Option<RequestToken>, Box<SdkError<UpdateResourceError, HttpResponse>>>,
    > {
        let patch_document = serde_json::to_string(&patch_ops)
            .map_err(|e| ProviderError::internal_caused_by("Failed to build patch", e))?;

        Ok(self
            .cloudcontrol_client
            .inner()
            .update_resource()
            .type_name(type_name)
            .identifier(identifier)
            .patch_document(patch_document)
            .client_token(client_token.as_str())
            .send()
            .await
            .map(|response| {
                response
                    .progress_event()
                    .and_then(|progress| progress.request_token())
                    .map(RequestToken::from)
            })
            .map_err(Box::new))
    }

    async fn issue_not_issued_update(
        &self,
        type_name: &str,
        identifier: &str,
        patch_ops: Vec<serde_json::Value>,
        token: NotIssuedRequest,
        retry_policy: RetryPolicy,
    ) -> ProviderResult<CcUpdateWaitStep> {
        let result = self
            .send_update_request(type_name, identifier, patch_ops, token.client_token())
            .await?;
        Self::finish_not_issued(
            &self.diagnostics,
            result,
            type_name,
            token,
            retry_policy,
            "Failed to update resource",
            "cloudcontrol.UpdateResource",
            CloudControlResourceSubject::identified(type_name, identifier),
            || {
                Ok(WaitOutcome::Success {
                    identifier: identifier.to_string(),
                })
            },
        )
    }

    async fn issue_unconfirmed_update(
        &self,
        type_name: &str,
        identifier: &str,
        patch_ops: Vec<serde_json::Value>,
        token: UnconfirmedRequest,
        retry_policy: RetryPolicy,
    ) -> ProviderResult<CcUpdateWaitStep> {
        let result = self
            .send_update_request(type_name, identifier, patch_ops, token.client_token())
            .await?;
        Self::finish_unconfirmed(
            &self.diagnostics,
            result,
            type_name,
            token,
            retry_policy,
            "cloudcontrol.UpdateResource",
            CloudControlResourceSubject::identified(type_name, identifier),
            || {
                Ok(WaitOutcome::Success {
                    identifier: identifier.to_string(),
                })
            },
        )
    }

    /// Issue one CloudControl delete request.
    pub(crate) async fn cc_delete_step(
        &self,
        type_name: &str,
        identifier: &str,
        operation_config: Option<&carina_core::schema::OperationConfig>,
    ) -> ProviderResult<CcDeleteWaitStep> {
        self.cc_poll_delete_step(
            type_name,
            identifier,
            operation_config,
            CcRequestPhase::start(),
        )
        .await
    }

    /// Perform one poll or re-issue step for a pending delete.
    pub(crate) async fn cc_poll_delete_step(
        &self,
        type_name: &str,
        identifier: &str,
        operation_config: Option<&carina_core::schema::OperationConfig>,
        phase: CcRequestPhase,
    ) -> ProviderResult<CcDeleteWaitStep> {
        let retry_policy = Self::delete_retry_policy(operation_config);
        let step = match phase {
            CcRequestPhase::NotIssued(token) => {
                self.issue_not_issued_delete(type_name, identifier, token, retry_policy)
                    .await?
            }
            CcRequestPhase::Unconfirmed(token) => {
                self.issue_unconfirmed_delete(type_name, identifier, token, retry_policy)
                    .await?
            }
            CcRequestPhase::InFlight(token) => {
                self.poll_in_flight_phase(type_name, token, retry_policy, OperationKind::Delete)
                    .await?
            }
        };
        Self::finish_delete_step(type_name, step)
    }

    async fn send_delete_request(
        &self,
        type_name: &str,
        identifier: &str,
        client_token: &ClientToken,
    ) -> Result<Option<RequestToken>, Box<SdkError<DeleteResourceError, HttpResponse>>> {
        self.cloudcontrol_client
            .inner()
            .delete_resource()
            .type_name(type_name)
            .identifier(identifier)
            .client_token(client_token.as_str())
            .send()
            .await
            .map(|response| {
                response
                    .progress_event()
                    .and_then(|progress| progress.request_token())
                    .map(RequestToken::from)
            })
            .map_err(Box::new)
    }

    async fn issue_not_issued_delete(
        &self,
        type_name: &str,
        identifier: &str,
        token: NotIssuedRequest,
        retry_policy: RetryPolicy,
    ) -> ProviderResult<CcWaitStep> {
        let result = self
            .send_delete_request(type_name, identifier, token.client_token())
            .await;
        Self::finish_not_issued(
            &self.diagnostics,
            result,
            type_name,
            token,
            retry_policy,
            "Failed to delete resource",
            "cloudcontrol.DeleteResource",
            CloudControlResourceSubject::identified(type_name, identifier),
            || {
                Ok(WaitOutcome::Success {
                    identifier: identifier.to_string(),
                })
            },
        )
    }

    async fn issue_unconfirmed_delete(
        &self,
        type_name: &str,
        identifier: &str,
        token: UnconfirmedRequest,
        retry_policy: RetryPolicy,
    ) -> ProviderResult<CcWaitStep> {
        let result = self
            .send_delete_request(type_name, identifier, token.client_token())
            .await;
        Self::finish_unconfirmed(
            &self.diagnostics,
            result,
            type_name,
            token,
            retry_policy,
            "cloudcontrol.DeleteResource",
            CloudControlResourceSubject::identified(type_name, identifier),
            || {
                Ok(WaitOutcome::Success {
                    identifier: identifier.to_string(),
                })
            },
        )
    }

    async fn poll_in_flight_phase(
        &self,
        type_name: &str,
        token: InFlightRequest,
        retry_policy: RetryPolicy,
        operation: OperationKind,
    ) -> ProviderResult<CcWaitStep> {
        match self.poll_request_status(token, operation).await? {
            RequestStatusStep::Pending(token) => Ok(OperationStep::Pending {
                pending: token.into(),
                poll_after_secs: POLL_AFTER_SECS,
                phase: PendingPhase::Operation,
            }),
            RequestStatusStep::Done(outcome) => Ok(OperationStep::Done(outcome)),
            RequestStatusStep::RetryableFailure { failure, error } => {
                let attempt = failure.attempt();
                if attempt >= retry_policy.max_attempts {
                    return Err(error);
                }
                let delay_secs = retry_policy.delay_secs(attempt);
                self.diagnostics
                    .emit(carina_plugin_sdk::ProviderEvent::failure(
                    carina_plugin_sdk::EventLevel::Warn,
                    carina_core::provider_text::ProviderText::new(format!(
                        "Retryable error {} {type_name} (attempt {}/{}); retrying in {delay_secs}s",
                        retry_policy.action,
                        attempt + 1,
                        retry_policy.max_attempts
                    ))
                    .into(),
                    &error,
                ));
                Ok(OperationStep::Pending {
                    pending: failure.retry_after_terminal_failure().into(),
                    poll_after_secs: delay_secs,
                    phase: PendingPhase::Operation,
                })
            }
        }
    }

    /// Decide whether a failed mutation should retry, preserve its continuation, or fail.
    ///
    /// Before any possible send, transient failures share the bounded rejection budget.
    /// Once a send may have been accepted, resends use capped backoff without consuming
    /// that budget. A permanent final pre-send failure stops resends immediately while
    /// preserving the earlier possible send, just as drive-budget exhaustion does.
    /// Unconfirmed resends have no attempt cap: update and delete stay bounded by the
    /// host drive budget and are reconciled on the next plan.
    fn not_issued_retry_decision<E, Phase>(
        diagnostics: &carina_plugin_sdk::ProviderDiagnostics,
        error: &SdkError<E, HttpResponse>,
        type_name: &str,
        pending: Phase,
        retry_policy: RetryPolicy,
    ) -> NotIssuedDecision<Phase::NotIssued, Phase::Unconfirmed>
    where
        E: std::error::Error + ProvideErrorKind + ProvideErrorMetadata + 'static,
        Phase: NotIssuedPhase,
    {
        let attempt = pending.attempt();
        let classification = SendClassification::of(error);
        let retry = |pending: Phase| {
            if attempt >= retry_policy.max_attempts {
                return NotIssuedDecision::Fail {
                    not_issued: pending.into_not_issued(),
                };
            }
            let delay_secs = retry_policy.delay_secs(attempt);
            diagnostics.emit(carina_plugin_sdk::ProviderEvent::diagnostic(
                carina_plugin_sdk::EventLevel::Warn,
                "CloudControl request will retry".into(),
                &carina_core::provider_text::ProviderDiagnostic::new(
                    CloudControlWarning::TransportRetry {
                        type_name: type_name.into(),
                        action: retry_policy.action,
                        stage: "not issued",
                        attempt: attempt + 1,
                        limit: retry_policy.max_attempts,
                        delay_secs,
                        classification,
                        status: error.raw_response().map(|r| r.status().as_u16()),
                        code: error.code().map(str::to_owned),
                    },
                ),
            ));
            NotIssuedDecision::Retry {
                pending: pending.retry_not_issued(),
                delay_secs,
            }
        };
        match classification {
            SendClassification::NotSent(Transience::Transient) => retry(pending),
            SendClassification::NotSent(Transience::Permanent) => NotIssuedDecision::Fail {
                not_issued: pending.into_not_issued(),
            },
            SendClassification::MaybeSent {
                final_attempt: FinalAttempt::NotSent(Transience::Permanent),
            } => NotIssuedDecision::Preserve {
                pending: pending.into_unconfirmed(1),
            },
            SendClassification::MaybeSent {
                final_attempt: FinalAttempt::NotSent(Transience::Transient) | FinalAttempt::Sent,
            } => {
                let delay_secs = retry_policy.delay_secs(0);
                diagnostics.emit(carina_plugin_sdk::ProviderEvent::diagnostic(
                    carina_plugin_sdk::EventLevel::Warn,
                    "CloudControl request outcome is unknown".into(),
                    &carina_core::provider_text::ProviderDiagnostic::new(
                        CloudControlWarning::TransportRetry {
                            type_name: type_name.into(),
                            action: retry_policy.action,
                            stage: "unconfirmed",
                            attempt: 1,
                            limit: retry_policy.max_attempts,
                            delay_secs,
                            classification,
                            status: error.raw_response().map(|r| r.status().as_u16()),
                            code: error.code().map(str::to_owned),
                        },
                    ),
                ));
                NotIssuedDecision::Unconfirmed {
                    pending: pending.into_unconfirmed(1),
                    delay_secs,
                }
            }
            SendClassification::Rejected if Self::is_retryable_rejection(error) => retry(pending),
            SendClassification::Rejected => NotIssuedDecision::Fail {
                not_issued: pending.into_not_issued(),
            },
        }
    }

    fn unconfirmed_retry_decision<E, Phase>(
        diagnostics: &carina_plugin_sdk::ProviderDiagnostics,
        error: &SdkError<E, HttpResponse>,
        type_name: &str,
        pending: &Phase,
        retry_policy: RetryPolicy,
    ) -> UnconfirmedDecision<Phase>
    where
        E: std::error::Error + ProvideErrorKind + ProvideErrorMetadata + 'static,
        Phase: UnconfirmedPhase,
    {
        let classification = SendClassification::of(error);
        let resend = |failure: &'static str| {
            let delay_secs = retry_policy.delay_secs(pending.resends());
            let resends = pending.resends().saturating_add(1);
            diagnostics.emit(carina_plugin_sdk::ProviderEvent::diagnostic(
                carina_plugin_sdk::EventLevel::Warn,
                "CloudControl request will resend with the same client token".into(),
                &carina_core::provider_text::ProviderDiagnostic::new(
                    CloudControlWarning::TransportRetry {
                        type_name: type_name.into(),
                        action: retry_policy.action,
                        stage: failure,
                        attempt: resends,
                        limit: retry_policy.max_attempts,
                        delay_secs,
                        classification,
                        status: error.raw_response().map(|r| r.status().as_u16()),
                        code: error.code().map(str::to_owned),
                    },
                ),
            ));
            UnconfirmedDecision::Resend {
                pending: pending.resend(resends),
                delay_secs,
            }
        };
        match classification {
            SendClassification::NotSent(Transience::Permanent)
            | SendClassification::MaybeSent {
                final_attempt: FinalAttempt::NotSent(Transience::Permanent),
            } => UnconfirmedDecision::Preserve,
            SendClassification::NotSent(Transience::Transient) => resend("failed before sending"),
            SendClassification::MaybeSent {
                final_attempt: FinalAttempt::NotSent(Transience::Transient) | FinalAttempt::Sent,
            } => resend("may have reached AWS"),
            SendClassification::Rejected if Self::is_retryable_rejection(error) => {
                resend("was rejected")
            }
            SendClassification::Rejected => UnconfirmedDecision::Preserve,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_not_issued<E, Subject, NoRequest>(
        diagnostics: &carina_plugin_sdk::ProviderDiagnostics,
        result: Result<Option<RequestToken>, Box<SdkError<E, HttpResponse>>>,
        type_name: &str,
        token: NotIssuedRequest,
        retry_policy: RetryPolicy,
        context: &'static str,
        operation: &'static str,
        subject: Subject,
        no_request: NoRequest,
    ) -> ProviderResult<CcWaitStep>
    where
        E: std::error::Error + ProvideErrorKind + ProvideErrorMetadata + Send + Sync + 'static,
        Subject: std::fmt::Debug + std::fmt::Display + Send + Sync + 'static,
        NoRequest: FnOnce() -> ProviderResult<WaitOutcome>,
    {
        match result {
            Ok(Some(request)) => Ok(OperationStep::Pending {
                pending: token.into_in_flight(request).into(),
                poll_after_secs: FIRST_POLL_AFTER_SECS,
                phase: PendingPhase::Operation,
            }),
            Ok(None) => no_request().map(OperationStep::Done),
            Err(error) => {
                match Self::not_issued_retry_decision(
                    diagnostics,
                    error.as_ref(),
                    type_name,
                    token,
                    retry_policy,
                ) {
                    NotIssuedDecision::Retry {
                        pending,
                        delay_secs,
                    } => Ok(OperationStep::Pending {
                        pending: pending.into(),
                        poll_after_secs: delay_secs,
                        phase: PendingPhase::Operation,
                    }),
                    NotIssuedDecision::Unconfirmed {
                        pending,
                        delay_secs,
                    } => Ok(OperationStep::Pending {
                        pending: pending.into(),
                        poll_after_secs: delay_secs,
                        phase: PendingPhase::Operation,
                    }),
                    NotIssuedDecision::Preserve { .. } => Err(api_error_with_meta_and_subject(
                        retry_policy.unknown_outcome_context,
                        operation,
                        subject,
                        *error,
                    )),
                    NotIssuedDecision::Fail { .. } => Err(api_error_with_meta_and_subject(
                        context, operation, subject, *error,
                    )),
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_unconfirmed<E, Subject, NoRequest>(
        diagnostics: &carina_plugin_sdk::ProviderDiagnostics,
        result: Result<Option<RequestToken>, Box<SdkError<E, HttpResponse>>>,
        type_name: &str,
        token: UnconfirmedRequest,
        retry_policy: RetryPolicy,
        operation: &'static str,
        subject: Subject,
        no_request: NoRequest,
    ) -> ProviderResult<CcWaitStep>
    where
        E: std::error::Error + ProvideErrorKind + ProvideErrorMetadata + Send + Sync + 'static,
        Subject: std::fmt::Debug + std::fmt::Display + Send + Sync + 'static,
        NoRequest: FnOnce() -> ProviderResult<WaitOutcome>,
    {
        match result {
            Ok(Some(request)) => Ok(OperationStep::Pending {
                pending: token.into_in_flight(request).into(),
                poll_after_secs: FIRST_POLL_AFTER_SECS,
                phase: PendingPhase::Operation,
            }),
            Ok(None) => no_request().map(OperationStep::Done),
            Err(error) => {
                match Self::unconfirmed_retry_decision(
                    diagnostics,
                    error.as_ref(),
                    type_name,
                    &token,
                    retry_policy,
                ) {
                    UnconfirmedDecision::Resend {
                        pending,
                        delay_secs,
                    } => Ok(OperationStep::Pending {
                        pending: pending.into(),
                        poll_after_secs: delay_secs,
                        phase: PendingPhase::Operation,
                    }),
                    UnconfirmedDecision::Preserve => Err(api_error_with_meta_and_subject(
                        retry_policy.unknown_outcome_context,
                        operation,
                        subject,
                        *error,
                    )),
                }
            }
        }
    }

    fn finish_delete_step(type_name: &str, step: CcWaitStep) -> ProviderResult<CcDeleteWaitStep> {
        match step {
            OperationStep::Done(WaitOutcome::Success { .. }) => Ok(OperationStep::Done(())),
            OperationStep::Done(WaitOutcome::PartialOrFailed {
                status_message,
                error_code,
                ..
            }) => Err(
                CloudControlOperationFailure::for_delete(type_name, status_message)
                    .into_provider_error(OperationKind::Delete, error_code.as_ref()),
            ),
            OperationStep::Verdict(error) => Ok(OperationStep::Verdict(error)),
            OperationStep::Pending {
                pending,
                poll_after_secs,
                phase,
            } => Ok(OperationStep::Pending {
                pending,
                poll_after_secs,
                phase,
            }),
        }
    }

    fn request_retry_policy(
        operation_config: Option<&carina_core::schema::OperationConfig>,
        action: &'static str,
        unknown_outcome_context: &'static str,
    ) -> RetryPolicy {
        RetryPolicy {
            action,
            unknown_outcome_context,
            max_attempts: operation_config
                .and_then(|config| config.create_max_retries)
                .unwrap_or(CREATE_RETRY_MAX_ATTEMPTS),
            initial_delay_secs: CREATE_RETRY_INITIAL_DELAY_SECS,
            max_delay_secs: CREATE_RETRY_MAX_DELAY_SECS,
        }
    }

    fn delete_retry_policy(
        operation_config: Option<&carina_core::schema::OperationConfig>,
    ) -> RetryPolicy {
        RetryPolicy {
            action: "deleting",
            unknown_outcome_context: "Failed to resend delete resource; the outcome of the earlier send is unknown",
            max_attempts: operation_config
                .and_then(|config| config.delete_max_retries)
                .unwrap_or(DELETE_RETRY_MAX_ATTEMPTS),
            initial_delay_secs: DELETE_RETRY_INITIAL_DELAY_SECS,
            max_delay_secs: DELETE_RETRY_MAX_DELAY_SECS,
        }
    }

    /// Returns true if the SDK error represents a "not found" condition.
    ///
    /// Uses structured error metadata (`ProvideErrorMetadata::code()`) instead of
    /// fragile string matching against Debug-formatted output.
    ///
    /// Not-found error codes:
    /// - `ResourceNotFoundException`: The resource does not exist
    /// - `HandlerNotFoundException`: The resource handler was not found
    pub(crate) fn is_not_found_error<E, R>(error: &SdkError<E, R>) -> bool
    where
        E: ProvideErrorMetadata,
    {
        const NOT_FOUND_ERROR_CODES: &[&str] =
            &["ResourceNotFoundException", "HandlerNotFoundException"];

        match error {
            SdkError::ServiceError(service_error) => {
                let err = service_error.err();
                if let Some(code) = err.code() {
                    NOT_FOUND_ERROR_CODES.contains(&code)
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    fn is_request_token_not_found_error<E, R>(error: &SdkError<E, R>) -> bool
    where
        E: ProvideErrorMetadata,
    {
        matches!(
            error,
            SdkError::ServiceError(service_error)
                if service_error.err().code() == Some("RequestTokenNotFoundException")
        )
    }

    /// Returns whether CloudControl's proven rejection is worth retrying.
    ///
    /// Entries that CloudControl normally returns with a 5xx status (for
    /// example, `ServiceInternalErrorException`) are classified as
    /// `SendClassification::MaybeSent` before this proven-rejection list is consulted.
    /// Keep them here as a defensive classification for model- or
    /// transport-dependent responses that reach this function as rejections.
    fn is_retryable_rejection<E, R>(error: &SdkError<E, R>) -> bool
    where
        E: ProvideErrorMetadata,
    {
        /// Error codes from the CloudControl API that indicate retryable conditions.
        const RETRYABLE_ERROR_CODES: &[&str] = &[
            "ThrottlingException",
            "ClientTokenConflictException",
            "ServiceInternalErrorException",
            "HandlerFailureException",
            "HandlerInternalFailureException",
            "NetworkFailureException",
            "ConcurrentOperationException",
            "NotStabilizedException",
        ];

        /// Error message patterns that indicate retryable conditions regardless of error code.
        /// These are checked against the error message when the error code alone is not
        /// sufficient to determine retryability.
        const RETRYABLE_MESSAGE_PATTERNS: &[&str] = &["non-deleted VPC Attachments"];

        match error {
            SdkError::ServiceError(service_error) => {
                let err = service_error.err();
                err.code()
                    .is_some_and(|code| RETRYABLE_ERROR_CODES.contains(&code))
                    || err.message().is_some_and(|message| {
                        RETRYABLE_MESSAGE_PATTERNS
                            .iter()
                            .any(|pattern| message.contains(pattern))
                    })
            }
            _ => false,
        }
    }

    /// Returns true if a CloudControl operation status message indicates a retryable condition.
    ///
    /// When a CloudControl operation (create/delete) succeeds at the API level but the
    /// async operation fails, the error details come as a plain-text status message from
    /// `progress_event.status_message()`. These messages don't have structured error codes,
    /// so string pattern matching is the only option.
    ///
    /// **Fragility note**: These patterns depend on AWS error message wording. If AWS
    /// changes the message format, retries may silently stop working. The patterns below
    /// are based on observed CloudControl API behavior as of 2025:
    ///
    /// - `"missing a source resource"`: IPAM Pool CIDR propagation delay causes subnet
    ///   creation to fail transiently while the pool is still provisioning.
    /// - `"Throttling"` / `"Rate exceeded"` / `"RequestLimitExceeded"`: Downstream service
    ///   throttling reported through CloudControl operation status.
    /// - `"ServiceUnavailable"` / `"InternalError"`: Transient downstream service errors
    ///   reported through CloudControl operation status.
    /// - `"non-deleted VPC Attachments"`: Transit Gateway deletion fails while VPC
    ///   attachments are still being detached asynchronously (e.g., during
    ///   `create_before_destroy` replacement).
    pub(crate) fn is_retryable_status_message(status_message: &str) -> bool {
        const RETRYABLE_STATUS_PATTERNS: &[&str] = &[
            "missing a source resource",
            "non-deleted VPC Attachments",
            "Throttling",
            "Rate exceeded",
            "RequestLimitExceeded",
            "ServiceUnavailable",
            "InternalError",
        ];
        RETRYABLE_STATUS_PATTERNS
            .iter()
            .any(|pattern| status_message.contains(pattern))
    }

    /// Fetch and classify exactly one CloudControl request status.
    async fn poll_request_status(
        &self,
        token: InFlightRequest,
        operation: OperationKind,
    ) -> ProviderResult<RequestStatusStep> {
        let request = token.request().clone();
        let status = self
            .cloudcontrol_client
            .inner()
            .get_resource_request_status()
            .request_token(request.as_str())
            .send()
            .await
            .map_err(|error| {
                api_error_with_meta_and_subject(
                    "Failed to get operation status",
                    "cloudcontrol.GetResourceRequestStatus",
                    CloudControlRequestToken(request.as_str().to_string()),
                    error,
                )
            })?;

        let Some(progress) = status.progress_event() else {
            return Ok(RequestStatusStep::Pending(token));
        };
        match Self::classify_progress_event(&self.diagnostics, progress, operation) {
            Ok(Some(outcome)) => Ok(RequestStatusStep::Done(outcome)),
            Ok(None) => Ok(RequestStatusStep::Pending(token)),
            Err(error)
                if matches!(
                    progress.operation_status(),
                    Some(OperationStatus::Failed | OperationStatus::CancelComplete)
                ) && progress
                    .status_message()
                    .is_some_and(Self::is_retryable_status_message) =>
            {
                let observed_status = progress
                    .operation_status()
                    .cloned()
                    .expect("retryable terminal branch has an operation status");
                let failure = TerminallyFailedRequest::from_status(token, observed_status)
                    .expect("matched terminal request status constructs a failure witness");
                Ok(RequestStatusStep::RetryableFailure { failure, error })
            }
            Err(error) => Err(error),
        }
    }

    fn outcome_with_identifier(outcome: WaitOutcome, fallback: &str) -> WaitOutcome {
        match outcome {
            WaitOutcome::Success { identifier } if identifier.is_empty() => WaitOutcome::Success {
                identifier: fallback.to_string(),
            },
            WaitOutcome::PartialOrFailed {
                identifier,
                status_message,
                error_code,
            } if identifier.is_empty() => WaitOutcome::PartialOrFailed {
                identifier: fallback.to_string(),
                status_message,
                error_code,
            },
            other => other,
        }
    }

    pub(crate) fn classify_progress_event(
        diagnostics: &carina_plugin_sdk::ProviderDiagnostics,
        progress: &ProgressEvent,
        operation: OperationKind,
    ) -> ProviderResult<Option<WaitOutcome>> {
        match progress.operation_status() {
            None
            | Some(OperationStatus::Pending)
            | Some(OperationStatus::InProgress)
            | Some(OperationStatus::CancelInProgress) => Ok(None),
            Some(OperationStatus::Success) => Ok(Some(WaitOutcome::Success {
                identifier: progress.identifier().unwrap_or("").to_string(),
            })),
            Some(OperationStatus::Failed | OperationStatus::CancelComplete) => {
                Self::terminal_failure_outcome(progress, operation)
            }
            Some(future_status) => {
                diagnostics.emit(carina_plugin_sdk::ProviderEvent::diagnostic(
                    carina_plugin_sdk::EventLevel::Warn,
                    "CloudControl operation is still pending".into(),
                    &carina_core::provider_text::ProviderDiagnostic::new(
                        CloudControlWarning::UnknownStatus {
                            status: future_status.clone(),
                        },
                    ),
                ));
                Ok(None)
            }
        }
    }

    fn terminal_failure_outcome(
        progress: &ProgressEvent,
        operation: OperationKind,
    ) -> ProviderResult<Option<WaitOutcome>> {
        let msg = progress
            .status_message()
            .unwrap_or("Unknown error")
            .to_string();
        if let Some(identifier) = progress.identifier()
            && !identifier.is_empty()
        {
            // Preserve the existing identifier-bearing outcome and its retry
            // behavior. Delete error construction still needs the handler code.
            return Ok(Some(WaitOutcome::PartialOrFailed {
                identifier: identifier.to_string(),
                status_message: msg,
                error_code: progress.error_code().cloned(),
            }));
        }
        Err(CloudControlOperationFailure::new(msg)
            .into_provider_error(operation, progress.error_code()))
    }
}

/// Retry metadata contains no raw SDK request or signing material.
#[derive(Debug, thiserror::Error)]
enum CloudControlWarning {
    #[error(
        "CloudControl accepted create {type_name} without a request token; resending with the same client token (send {resends}) in {delay_secs}s"
    )]
    AcceptedWithoutToken {
        type_name: String,
        resends: u32,
        delay_secs: u32,
    },
    #[error(
        "CloudControl returned unknown operation status {status}; preserving the request as pending"
    )]
    UnknownStatus { status: OperationStatus },
    #[error(
        "Retrying {action} {type_name} ({stage}, attempt {attempt}/{limit}) in {delay_secs}s; send classification {classification:?}, HTTP {status:?}, service code {code:?}"
    )]
    TransportRetry {
        type_name: String,
        action: &'static str,
        stage: &'static str,
        attempt: u32,
        limit: u32,
        delay_secs: u32,
        classification: SendClassification,
        status: Option<u16>,
        code: Option<String>,
    },
}
#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn poll_attempt() -> carina_core::provider::PollAttempt {
        use carina_core::provider::{PendingToken, Poll, Sent};
        use carina_core::resource::ResourceId;

        let attempt = carina_core::test_utils::provider_text::create_attempt_for_test(
            ResourceId::with_provider_identity("awscc", "ec2.Vpc", "pending", None),
        );
        let pending = attempt.pending(
            PendingToken::new("test-create"),
            Sent::AllRequestAttributes,
            5,
        );
        let Poll::Unissued(attempt) = pending.into_poll() else {
            panic!("an identifier-less create must yield an unissued poll");
        };
        attempt
    }

    #[test]
    fn read_error_classifier_distinguishes_transient_from_permanent_transport() {
        use aws_smithy_runtime_api::client::result::ConnectorError;
        use carina_aws_types::sdk::cloudcontrol::operation::get_resource::GetResourceError;
        let error =
            |connector| SdkError::<GetResourceError, HttpResponse>::dispatch_failure(connector);
        for (connector, expected) in [
            (
                ConnectorError::io(std::io::Error::other("network interrupted").into()),
                Transience::Transient,
            ),
            (
                ConnectorError::timeout(std::io::Error::other("transport timed out").into()),
                Transience::Transient,
            ),
            (
                ConnectorError::user(
                    std::io::Error::other("invalid connector configuration").into(),
                ),
                Transience::Permanent,
            ),
        ] {
            assert_eq!(
                AwsccProvider::read_error_transience(&error(connector)),
                expected
            );
        }
    }

    mod pre_transmit_retry {
        use super::*;
        use aws_smithy_runtime_api::client::interceptors::Intercept;
        use aws_smithy_runtime_api::client::interceptors::context::{Input, InterceptorContext};
        use aws_smithy_runtime_api::client::orchestrator::{
            HttpRequest, Metadata, OrchestratorError,
        };
        use aws_smithy_runtime_api::client::result::ConnectorError;
        use aws_smithy_runtime_api::client::retries::RequestAttempts;
        use aws_smithy_runtime_api::client::runtime_components::RuntimeComponentsBuilder;
        use aws_smithy_types::config_bag::ConfigBag;
        use carina_aws_types::{FinalAttempt, ResendGuard, Transience};

        // Exercise the guard's real annotation: an unannotated TimeoutError would
        // still classify as MaybeSent and would not reproduce the regression.
        fn before_transmit_error(
            transience: Transience,
            prior_maybe_sent: bool,
        ) -> SdkError<CreateResourceError, HttpResponse> {
            let guard = ResendGuard::new(
                crate::resend_safety::cloudcontrol_idempotency,
                crate::test_support::diagnostics(),
            );
            let runtime = RuntimeComponentsBuilder::for_tests().build().unwrap();
            let mut cfg = ConfigBag::base();
            cfg.interceptor_state()
                .store_put(Metadata::new("CreateResource", "CloudControl"));

            for attempt in 1..=if prior_maybe_sent { 2 } else { 1 } {
                cfg.interceptor_state()
                    .store_put::<RequestAttempts>(attempt.into());
                let mut context = InterceptorContext::new(Input::doesnt_matter());
                context.enter_serialization_phase();
                let _ = context.take_input();
                context.set_request(HttpRequest::empty());
                context.enter_before_transmit_phase();
                guard
                    .read_before_attempt(&(&context).into(), &runtime, &mut cfg)
                    .unwrap();

                let failure = if prior_maybe_sent && attempt == 1 {
                    guard
                        .read_before_transmit(&(&context).into(), &runtime, &mut cfg)
                        .unwrap();
                    OrchestratorError::connector(ConnectorError::timeout(
                        std::io::Error::other("post-send timeout").into(),
                    ))
                } else {
                    match transience {
                        Transience::Transient => OrchestratorError::timeout(
                            std::io::Error::other("attempt timed out before transmit").into(),
                        ),
                        Transience::Permanent => OrchestratorError::other(std::io::Error::other(
                            "credentials not loaded before transmit",
                        )),
                    }
                };
                context.set_output_or_error(Err(failure));
                guard
                    .read_after_attempt(&(&context).into(), &runtime, &mut cfg)
                    .unwrap();
                if prior_maybe_sent && attempt == 1 {
                    continue;
                }
                guard
                    .modify_before_completion(&mut (&mut context).into(), &runtime, &mut cfg)
                    .unwrap();
                let error = context.finalize().unwrap_err().map_service_error(|_| {
                    unreachable!("pre-transmit failures do not contain service errors")
                });
                let expected = SendClassification::NotSent(transience);
                assert_eq!(
                    SendClassification::of(&error),
                    if prior_maybe_sent {
                        expected.with_prior_maybe_sent()
                    } else {
                        expected
                    }
                );
                if transience == Transience::Transient {
                    assert!(matches!(error, SdkError::TimeoutError(_)), "{error:?}");
                }
                return error;
            }
            unreachable!("the final attempt returns its error")
        }

        fn policy() -> RetryPolicy {
            RetryPolicy {
                max_attempts: 1,
                ..AwsccProvider::request_retry_policy(None, "creating", "unknown create outcome")
            }
        }

        #[test]
        fn not_issued_create_before_transmit_timeout_retries_same_client_token() {
            let error = before_transmit_error(Transience::Transient, false);
            let pending = UnsentCreate::start();
            let client_token = pending.send_token().as_str().to_string();
            let NotIssuedDecision::Retry {
                pending,
                delay_secs,
            } = AwsccProvider::not_issued_retry_decision(
                &crate::test_support::diagnostics(),
                &error,
                "AWS::Test::Resource",
                pending,
                policy(),
            )
            else {
                panic!("a transient pre-transmit timeout must schedule a bounded retry");
            };
            assert_eq!(
                serde_json::to_value(&pending).unwrap()["client_token"],
                client_token
            );
            assert_eq!(pending.attempt(), 1);
            assert_eq!(delay_secs, policy().delay_secs(0));

            assert!(
                matches!(
                    AwsccProvider::not_issued_retry_decision(
                        &crate::test_support::diagnostics(),
                        &error,
                        "AWS::Test::Resource",
                        UnsentCreate::for_poll(pending, &poll_attempt()),
                        policy()
                    ),
                    NotIssuedDecision::Fail { .. }
                ),
                "pre-transmit timeouts must respect the existing retry budget"
            );
        }

        #[test]
        fn unconfirmed_create_before_transmit_timeout_retries_same_client_token() {
            for prior_maybe_sent in [false, true] {
                let error = before_transmit_error(Transience::Transient, prior_maybe_sent);
                let pending = UnsentCreate::start().into_unconfirmed(2);
                let UnconfirmedDecision::Resend {
                    pending: retry,
                    delay_secs,
                } = AwsccProvider::unconfirmed_retry_decision(
                    &crate::test_support::diagnostics(),
                    &error,
                    "AWS::Test::Resource",
                    &pending,
                    policy(),
                )
                else {
                    panic!("a transient pre-transmit timeout must resend the unconfirmed create");
                };
                assert_eq!(
                    serde_json::to_value(&retry).unwrap()["client_token"],
                    serde_json::to_value(&pending).unwrap()["client_token"]
                );
                assert_eq!(retry.attempt(), pending.attempt());
                assert_eq!(retry.resends(), 3);
                assert_eq!(delay_secs, policy().delay_secs(2));
            }
        }

        #[test]
        fn not_issued_create_maybe_sent_then_before_transmit_timeout_keeps_client_token() {
            let error = before_transmit_error(Transience::Transient, true);
            assert_eq!(
                SendClassification::of(&error),
                SendClassification::MaybeSent {
                    final_attempt: FinalAttempt::NotSent(Transience::Transient),
                }
            );
            let pending = UnsentCreate::start();
            let client_token = pending.send_token().as_str().to_string();
            let NotIssuedDecision::Unconfirmed { pending, .. } =
                AwsccProvider::not_issued_retry_decision(
                    &crate::test_support::diagnostics(),
                    &error,
                    "AWS::Test::Resource",
                    pending,
                    policy(),
                )
            else {
                panic!("an earlier send must remain unconfirmed after a pre-transmit timeout");
            };
            assert_eq!(
                serde_json::to_value(&pending).unwrap()["client_token"],
                client_token
            );
            assert_eq!(pending.attempt(), 0);
            assert_eq!(pending.resends(), 1);
        }

        #[test]
        fn not_issued_create_permanent_pre_transmit_failure_fails() {
            let error = before_transmit_error(Transience::Permanent, false);
            let pending = UnsentCreate::start().into_not_issued();
            let NotIssuedDecision::Fail { not_issued } = AwsccProvider::not_issued_retry_decision(
                &crate::test_support::diagnostics(),
                &error,
                "AWS::Test::Resource",
                UnsentCreate::for_poll(pending.clone(), &poll_attempt()),
                policy(),
            ) else {
                panic!("a permanent failure before any possible send must fail");
            };
            assert!(not_issued == pending);
        }

        #[test]
        fn not_issued_create_maybe_sent_then_permanent_pre_transmit_failure_preserves_client_token()
        {
            let error = before_transmit_error(Transience::Permanent, true);
            let pending = UnsentCreate::start();
            let client_token = pending.send_token().as_str().to_string();
            let NotIssuedDecision::Preserve { pending } = AwsccProvider::not_issued_retry_decision(
                &crate::test_support::diagnostics(),
                &error,
                "AWS::Test::Resource",
                pending,
                policy(),
            ) else {
                panic!("an earlier possible send must be preserved after a permanent failure");
            };
            assert_eq!(
                serde_json::to_value(&pending).unwrap()["client_token"],
                client_token
            );
            assert_eq!(pending.attempt(), 0);
            assert_eq!(pending.resends(), 1);
        }

        #[test]
        fn unconfirmed_create_permanent_pre_transmit_failure_preserves() {
            for prior_maybe_sent in [false, true] {
                let error = before_transmit_error(Transience::Permanent, prior_maybe_sent);
                let pending = UnsentCreate::start().into_unconfirmed(1);
                assert!(matches!(
                    AwsccProvider::unconfirmed_retry_decision(
                        &crate::test_support::diagnostics(),
                        &error,
                        "AWS::Test::Resource",
                        &pending,
                        policy()
                    ),
                    UnconfirmedDecision::Preserve
                ));
            }
        }
    }

    // =========================================================================
    // is_retryable_status_message tests
    // =========================================================================

    #[test]
    fn test_is_retryable_status_message_ipam_source_resource() {
        assert!(AwsccProvider::is_retryable_status_message(
            "Operation failed: IpamPool 'ipam-pool-xxx' is missing a source resource"
        ));
    }

    #[test]
    fn test_is_retryable_status_message_throttling() {
        assert!(AwsccProvider::is_retryable_status_message(
            "Throttling: Rate exceeded"
        ));
    }

    #[test]
    fn test_is_retryable_status_message_request_limit() {
        assert!(AwsccProvider::is_retryable_status_message(
            "RequestLimitExceeded: too many requests"
        ));
    }

    #[test]
    fn test_is_retryable_status_message_service_unavailable() {
        assert!(AwsccProvider::is_retryable_status_message(
            "ServiceUnavailable: try again later"
        ));
    }

    #[test]
    fn test_is_retryable_status_message_internal_error() {
        assert!(AwsccProvider::is_retryable_status_message(
            "InternalError: something went wrong"
        ));
    }

    #[test]
    fn test_is_retryable_status_message_non_deleted_vpc_attachments() {
        assert!(AwsccProvider::is_retryable_status_message(
            "tgw-0abc123def456 has non-deleted VPC Attachments: tgw-attach-0abc123def456"
        ));
    }

    #[test]
    fn test_is_not_retryable_status_message() {
        assert!(!AwsccProvider::is_retryable_status_message(
            "InvalidParameterValue: invalid CIDR"
        ));
        assert!(!AwsccProvider::is_retryable_status_message(
            "ResourceNotFoundException: not found"
        ));
        assert!(!AwsccProvider::is_retryable_status_message(
            "AccessDeniedException: not authorized"
        ));
    }

    fn error_meta(code: &str) -> aws_smithy_types::error::ErrorMetadata {
        aws_smithy_types::error::ErrorMetadata::builder()
            .code(code)
            .build()
    }

    fn progress(
        status: OperationStatus,
        identifier: Option<&str>,
        message: Option<&str>,
    ) -> ProgressEvent {
        let mut builder = ProgressEvent::builder().operation_status(status);
        if let Some(identifier) = identifier {
            builder = builder.identifier(identifier);
        }
        if let Some(message) = message {
            builder = builder.status_message(message);
        }
        builder.build()
    }

    #[test]
    fn typed_retryability_progress_throttling_uses_code_or_status_message() {
        for (code, message) in [
            (
                Some(HandlerErrorCode::Throttling),
                "downstream rejected request",
            ),
            (None, "Throttling"),
            (None, "Rate exceeded"),
            (None, "RequestLimitExceeded"),
        ] {
            let event = ProgressEvent::builder()
                .operation_status(OperationStatus::Failed)
                .set_error_code(code)
                .status_message(message)
                .build();
            let error = AwsccProvider::classify_progress_event(
                &crate::test_support::diagnostics(),
                &event,
                OperationKind::Update,
            )
            .expect_err("terminal progress without an identifier")
            .into_host_for_test();
            assert!(error.is_transient(), "{message}");
            assert!(!error.is_delete_dependency());
        }
    }

    #[test]
    fn classify_failed_progress_with_identifier_as_partial_or_failed() {
        let progress = progress(
            OperationStatus::Failed,
            Some("arn:aws:test:resource/created"),
            Some("post-create read denied"),
        );

        let outcome = AwsccProvider::classify_progress_event(
            &crate::test_support::diagnostics(),
            &progress,
            OperationKind::Update,
        )
        .expect("classification should not fail")
        .expect("terminal failed progress must produce an outcome");

        assert_eq!(
            outcome,
            WaitOutcome::PartialOrFailed {
                identifier: "arn:aws:test:resource/created".to_string(),
                status_message: "post-create read denied".to_string(),
                error_code: None,
            }
        );
    }

    #[test]
    fn classify_failed_progress_without_identifier_as_error() {
        let progress = progress(
            OperationStatus::Failed,
            None,
            Some("handler failed before identifier"),
        );

        let err = AwsccProvider::classify_progress_event(
            &crate::test_support::diagnostics(),
            &progress,
            OperationKind::Update,
        )
        .expect_err("failed progress without identifier must remain an error");

        assert_eq!(
            err.clone()
                .into_host_for_test()
                .detail()
                .context()
                .to_string(),
            "Operation failed"
        );
        assert_eq!(
            err.clone().into_host_for_test().to_string(),
            "Operation failed: handler failed before identifier"
        );
    }

    #[test]
    fn classify_failed_progress_with_empty_identifier_as_error() {
        let progress = progress(
            OperationStatus::Failed,
            Some(""),
            Some("handler failed before useful identifier"),
        );

        let err = AwsccProvider::classify_progress_event(
            &crate::test_support::diagnostics(),
            &progress,
            OperationKind::Update,
        )
        .expect_err("empty identifier must not be treated as partial success");

        assert_eq!(
            err.clone()
                .into_host_for_test()
                .detail()
                .context()
                .to_string(),
            "Operation failed"
        );
        assert_eq!(
            err.clone().into_host_for_test().to_string(),
            "Operation failed: handler failed before useful identifier"
        );
    }

    #[test]
    fn classify_cancel_complete_with_identifier_as_partial_or_failed() {
        let progress = progress(
            OperationStatus::CancelComplete,
            Some("created-before-cancel"),
            Some("operation cancelled after identifier"),
        );

        let outcome = AwsccProvider::classify_progress_event(
            &crate::test_support::diagnostics(),
            &progress,
            OperationKind::Update,
        )
        .expect("classification should not fail")
        .expect("terminal cancelled progress must produce an outcome");

        assert_eq!(
            outcome,
            WaitOutcome::PartialOrFailed {
                identifier: "created-before-cancel".to_string(),
                status_message: "operation cancelled after identifier".to_string(),
                error_code: None,
            }
        );
    }

    #[test]
    fn classify_cancel_complete_without_identifier_as_error() {
        let progress = progress(
            OperationStatus::CancelComplete,
            None,
            Some("operation cancelled before identifier"),
        );

        let err = AwsccProvider::classify_progress_event(
            &crate::test_support::diagnostics(),
            &progress,
            OperationKind::Update,
        )
        .expect_err("cancel without identifier must remain an error");

        assert_eq!(
            err.clone()
                .into_host_for_test()
                .detail()
                .context()
                .to_string(),
            "Operation failed"
        );
        assert_eq!(
            err.clone().into_host_for_test().to_string(),
            "Operation failed: operation cancelled before identifier"
        );
    }

    // =========================================================================
    // is_not_found_error tests
    // =========================================================================

    #[test]
    fn test_is_not_found_error_resource_not_found() {
        use aws_smithy_runtime_api::client::result::SdkError;
        use carina_aws_types::sdk::cloudcontrol::operation::get_resource::GetResourceError;
        use carina_aws_types::sdk::cloudcontrol::types::error::ResourceNotFoundException;

        let err = GetResourceError::ResourceNotFoundException(
            ResourceNotFoundException::builder()
                .message("Resource not found")
                .meta(error_meta("ResourceNotFoundException"))
                .build(),
        );
        let sdk_err = SdkError::service_error(err, http::Response::new(""));
        assert!(AwsccProvider::is_not_found_error(&sdk_err));
    }

    #[test]
    fn test_is_not_found_error_handler_not_found_code() {
        use aws_smithy_runtime_api::client::result::SdkError;
        use carina_aws_types::sdk::cloudcontrol::operation::get_resource::GetResourceError;

        let err = GetResourceError::generic(
            aws_smithy_types::error::ErrorMetadata::builder()
                .code("HandlerNotFoundException")
                .message("Handler not found")
                .build(),
        );
        let sdk_err = SdkError::service_error(err, http::Response::new(""));
        assert!(AwsccProvider::is_not_found_error(&sdk_err));
    }

    #[test]
    fn test_is_not_found_error_false_for_throttling() {
        use aws_smithy_runtime_api::client::result::SdkError;
        use carina_aws_types::sdk::cloudcontrol::operation::get_resource::GetResourceError;
        use carina_aws_types::sdk::cloudcontrol::types::error::ThrottlingException;

        let err = GetResourceError::ThrottlingException(
            ThrottlingException::builder()
                .message("Rate exceeded")
                .meta(error_meta("ThrottlingException"))
                .build(),
        );
        let sdk_err = SdkError::service_error(err, http::Response::new(""));
        assert!(!AwsccProvider::is_not_found_error(&sdk_err));
    }

    #[test]
    fn test_is_not_found_error_false_for_timeout() {
        use aws_smithy_runtime_api::client::result::SdkError;
        use carina_aws_types::sdk::cloudcontrol::operation::get_resource::GetResourceError;

        let sdk_err: SdkError<GetResourceError, http::Response<&str>> =
            SdkError::timeout_error("connection timed out");
        assert!(!AwsccProvider::is_not_found_error(&sdk_err));
    }
}
