//! Ownership verdicts for terminal create failures (issue #630).

use super::*;
use carina_core::provider::ProviderReadyResource;

const ROLE_TYPE: &str = "AWS::IAM::Role";
const ROLE_NAME: &str = "failed-create-ownership-role";
const ROLE_ARN: &str = "arn:aws:iam::123456789012:role/failed-create-ownership-role";
const TERMINAL_MESSAGE: &str = "the handler rejected the named role";
const RETRYABLE_MESSAGE: &str = "Throttling while creating the named role";
const REFUSED_CODES: [&str; 8] = [
    "InvalidRequest",
    "NotFound",
    "AccessDenied",
    "InvalidCredentials",
    "ServiceLimitExceeded",
    "ResourceConflict",
    "NotUpdatable",
    "UnauthorizedTaggingOperation",
];
const UNCERTAIN_CODES: [Option<&str>; 9] = [
    Some("NotStabilized"),
    Some("ServiceInternalError"),
    Some("InternalFailure"),
    Some("ServiceTimeout"),
    Some("NetworkFailure"),
    Some("Throttling"),
    Some("GeneralServiceException"),
    Some("BrandNewHandlerCode"),
    None,
];

async fn role_resource() -> ProviderReadyResource {
    role_resource_with_name(true).await
}

async fn role_resource_with_name(named: bool) -> ProviderReadyResource {
    role_resource_at("ownership", named).await
}

async fn role_resource_at(binding: &'static str, named: bool) -> ProviderReadyResource {
    let statement = Value::Concrete(ConcreteValue::Map(IndexMap::from([
        (
            "effect".into(),
            Value::Concrete(ConcreteValue::enum_identifier("allow")),
        ),
        ("action".into(), string("sts:AssumeRole")),
        (
            "principal".into(),
            Value::Concrete(ConcreteValue::Map(IndexMap::from([(
                "service".into(),
                string("ec2.amazonaws.com"),
            )]))),
        ),
    ])));
    let policy = Value::Concrete(ConcreteValue::Map(IndexMap::from([
        (
            "version".into(),
            Value::Concrete(ConcreteValue::enum_identifier("2012_10_17")),
        ),
        (
            "statement".into(),
            Value::Concrete(ConcreteValue::List(vec![statement])),
        ),
    ])));
    let resource = Resource::with_provider("awscc", "iam.Role", binding, None)
        .with_attribute("assume_role_policy_document", policy);
    let resource = if named {
        resource.with_attribute("role_name", string(ROLE_NAME))
    } else {
        resource
    };
    common::normalize_resource(resource).await
}

#[derive(Clone, Copy, Debug)]
enum Seam {
    Poll,
    Resume,
}

impl Seam {
    async fn step(
        self,
        provider: &AwsccProvider,
        resource: &ProviderReadyResource,
        token: CcCreateToken,
    ) -> Result<TestCreateStep, TestCreateVerdict> {
        match self {
            Self::Poll => poll_test_create(provider, resource.as_resource(), token).await,
            Self::Resume => {
                let resume = match token.identifier() {
                    Some(identifier) => CcCreateResume::Issued(
                        TestIssuedCreate {
                            identifier: common::applied_identifier(identifier),
                        },
                        token,
                    ),
                    None => CcCreateResume::Unissued(
                        TestCreateAttempt,
                        token.into_operation().expect("operation token").into(),
                    ),
                };
                provider
                    .resume_create_step(
                        resource.as_resource(),
                        resume,
                        PollRequest {
                            finality: PollFinality::Continue,
                        },
                    )
                    .await
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum IdentifierSource {
    FailedEvent,
    EarlierProgress,
}

const IDENTIFIER_SOURCES: [IdentifierSource; 2] = [
    IdentifierSource::FailedEvent,
    IdentifierSource::EarlierProgress,
];

impl IdentifierSource {
    fn create_reply(self, request: &str) -> Reply {
        match self {
            Self::FailedEvent => mutation_reply_without_identifier(request),
            Self::EarlierProgress => mutation_reply(request, ROLE_NAME),
        }
    }

    fn event_identifier(self) -> Option<&'static str> {
        match self {
            Self::FailedEvent => Some(ROLE_NAME),
            Self::EarlierProgress => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReadResult {
    Found,
    NotFound,
    Error,
}

impl ReadResult {
    fn reply(self) -> Reply {
        match self {
            Self::Found => get_resource_reply(
                ROLE_TYPE,
                ROLE_NAME,
                json!({"RoleName": ROLE_NAME, "Arn": ROLE_ARN, "RoleId": "AROATESTOWNERSHIP"}),
            ),
            Self::NotFound => not_found(),
            Self::Error => Reply::Error {
                status: 403,
                code: "AccessDeniedException",
                message: "injected ownership read failure",
            },
        }
    }
}

type StepResult = Result<TestCreateStep, TestCreateVerdict>;

// Collect mismatches so every code and identifier source runs even on the
// unfixed provider. Each diagnostic includes the handler code and full case.
#[derive(Default)]
struct Checks(Vec<String>);

impl Checks {
    fn equal<T: PartialEq + std::fmt::Debug>(
        &mut self,
        actual: T,
        expected: T,
        case: &str,
        field: &str,
    ) {
        if actual != expected {
            self.0.push(format!(
                "{case}: {field}: expected {expected:?}, got {actual:?}"
            ));
        }
    }

    fn calls(&mut self, service: &ScriptedCloudControl, creates: usize, reads: usize, case: &str) {
        self.equal(
            service.calls("CreateResource"),
            creates,
            case,
            "CreateResource calls",
        );
        self.equal(
            service.calls("GetResource"),
            reads,
            case,
            "GetResource calls",
        );
    }

    fn no_resource(&mut self, result: &StepResult, case: &str) {
        let verdict = match result {
            Err(TestCreateVerdict::NotCreated(_) | TestCreateVerdict::NoResource(_)) => return,
            Err(TestCreateVerdict::InFlight { .. }) => "InFlight",
            Err(TestCreateVerdict::IdentifierReported { .. }) => "IdentifierReported",
            Ok(_) => "a successful/pending step",
        };
        self.0.push(format!(
            "{case}: expected a no-resource verdict without a preserved token, got {verdict}"
        ));
    }

    fn failure_details(
        &mut self,
        result: &StepResult,
        code: Option<&str>,
        message: &str,
        case: &str,
    ) {
        let error = match result {
            Err(TestCreateVerdict::NotCreated(error) | TestCreateVerdict::NoResource(error))
            | Err(TestCreateVerdict::InFlight { error, .. })
            | Err(TestCreateVerdict::IdentifierReported { error, .. }) => error,
            Ok(_) => {
                self.0
                    .push(format!("{case}: terminal failure lost its error"));
                return;
            }
        };
        let error = error.as_ref().clone().into_host_for_test();
        self.equal(
            error.detail().code().map(|code| code.to_string()),
            code.map(ToString::to_string),
            case,
            "handler error code",
        );
        self.equal(
            error.to_string().contains(message),
            true,
            case,
            "status message retained",
        );
    }

    fn finish(self) {
        assert!(self.0.is_empty(), "{}", self.0.join("\n"));
    }
}

async fn start_create(provider: &AwsccProvider, resource: &ProviderReadyResource) -> CcCreateToken {
    let (token, _) = expect_create_pending(
        provider
            .create_step(resource.as_resource(), TestCreateAttempt)
            .await
            .expect("scripted create must be accepted"),
    );
    // The provider stores attempts zero-based: 0 is the first physical create.
    assert_eq!(token.attempt(), 0);
    token
}

// Only the apply that recorded a create may send it again with a new ClientToken,
// so the resend always goes through poll; callers choose the seam of the last step.
async fn resend_after_failure(
    provider: &AwsccProvider,
    service: &ScriptedCloudControl,
    resource: &ProviderReadyResource,
    token: CcCreateToken,
    checks: &mut Checks,
    case: &str,
) -> CcCreateToken {
    let attempt = token.attempt();
    let creates = service.calls("CreateResource");
    let (scheduled, delay) = expect_create_pending(
        Seam::Poll
            .step(provider, resource, token)
            .await
            .unwrap_or_else(|result| {
                panic!("{case}: retryable failure must schedule resend: {result:?}")
            }),
    );
    checks.equal(
        matches!(
            &scheduled,
            CcCreateToken::Operation(CcCreateOperation::NotIssued(_))
        ),
        true,
        case,
        "resend scheduled after terminal failure",
    );
    checks.equal(scheduled.attempt(), attempt + 1, case, "scheduled attempt");
    checks.equal(
        delay,
        10_u32.saturating_mul(2_u32.pow(attempt)).min(120),
        case,
        "retry backoff",
    );
    checks.calls(service, creates, 0, case);
    let (resent, delay) = expect_create_pending(
        Seam::Poll
            .step(provider, resource, scheduled)
            .await
            .unwrap_or_else(|result| {
                panic!("{case}: scripted resend must be accepted: {result:?}")
            }),
    );
    checks.equal(delay, 1, case, "accepted resend poll cadence");
    checks.equal(resent.attempt(), attempt + 1, case, "resent attempt");
    checks.equal(
        matches!(
            &resent,
            CcCreateToken::Operation(CcCreateOperation::InFlight(_))
        ),
        true,
        case,
        "accepted resend is in flight",
    );
    checks.calls(service, creates + 1, 0, case);
    let client_tokens = request_client_tokens(service, "CreateResource");
    checks.equal(
        client_tokens[creates - 1] != client_tokens[creates],
        true,
        case,
        "terminal failure rotates client token",
    );
    resent
}

async fn already_exists_first_attempt_with_identifier(seam: Seam) {
    let resource = role_resource().await;
    let mut checks = Checks::default();
    for source in IDENTIFIER_SOURCES {
        // Supply a reply even though no read is allowed, so today's unexpected
        // GetResource becomes an assertion failure rather than a harness panic.
        for read in [ReadResult::Found, ReadResult::NotFound, ReadResult::Error] {
            for message in [TERMINAL_MESSAGE, RETRYABLE_MESSAGE] {
                let case = format!(
                    "code=AlreadyExists case={seam:?}/{source:?}/{read:?}/first-attempt/{message}"
                );
                let (provider, service) = provider_with_script([
                    ("CreateResource", vec![source.create_reply("first-create")]),
                    (
                        "GetResourceRequestStatus",
                        vec![status_reply_with_error_code(
                            "FAILED",
                            source.event_identifier(),
                            Some("AlreadyExists"),
                            Some(message),
                        )],
                    ),
                    ("GetResource", vec![read.reply()]),
                ])
                .await;
                let token = start_create(&provider, &resource).await;
                let result = seam.step(&provider, &resource, token).await;
                checks.calls(&service, 1, 0, &case);
                checks.no_resource(&result, &case);
                checks.failure_details(&result, Some("AlreadyExists"), message, &case);
                assert_already_exists(terminal_error(&result), ROLE_NAME);
            }
        }
    }
    checks.finish();
}

async fn already_exists_first_attempt_without_identifier(seam: Seam) {
    let resource = role_resource().await;
    let mut checks = Checks::default();
    for message in [TERMINAL_MESSAGE, RETRYABLE_MESSAGE] {
        let case =
            format!("code=AlreadyExists case={seam:?}/no-identifier/first-attempt/{message}");
        let (provider, service) = provider_with_script([
            (
                "CreateResource",
                vec![mutation_reply_without_identifier("first-create")],
            ),
            (
                "GetResourceRequestStatus",
                vec![status_reply_with_error_code(
                    "FAILED",
                    None,
                    Some("AlreadyExists"),
                    Some(message),
                )],
            ),
            ("GetResource", vec![ReadResult::Found.reply()]),
        ])
        .await;
        let token = start_create(&provider, &resource).await;
        let result = seam.step(&provider, &resource, token).await;
        checks.calls(&service, 1, 0, &case);
        checks.no_resource(&result, &case);
        checks.failure_details(&result, Some("AlreadyExists"), message, &case);
        assert_plain_create_failure(
            terminal_error(&result),
            message,
            if message == RETRYABLE_MESSAGE {
                Retryability::Transient
            } else {
                Retryability::Unclassified
            },
        );
    }
    checks.finish();
}

async fn subnet_cidr_conflict_without_identifier(seam: Seam) {
    const CIDR_MESSAGE: &str = "The CIDR '10.0.1.0/25' conflicts with another subnet";
    let resource = common::normalize_resource(
        Resource::with_provider("awscc", "ec2.Subnet", "ownership", None)
            .with_attribute("vpc_id", string(VPC_ID))
            .with_attribute("cidr_block", string("10.0.1.0/25")),
    )
    .await;
    let (provider, service) = provider_with_script([
        (
            "CreateResource",
            vec![mutation_reply_without_identifier("subnet-create")],
        ),
        (
            "GetResourceRequestStatus",
            vec![status_reply_with_error_code(
                "FAILED",
                None,
                Some("AlreadyExists"),
                Some(CIDR_MESSAGE),
            )],
        ),
        ("GetResource", vec![not_found()]),
    ])
    .await;
    let token = start_create(&provider, &resource).await;
    assert!(token.identifier().is_none());
    let result = seam.step(&provider, &resource, token).await;
    let case = format!("{seam:?}/subnet-cidr-conflict/no-identifier");
    let mut checks = Checks::default();
    checks.no_resource(&result, &case);
    checks.calls(&service, 1, 0, &case);
    checks.equal(
        service.calls("GetResourceRequestStatus"),
        1,
        &case,
        "status polls",
    );
    checks.failure_details(&result, Some("AlreadyExists"), CIDR_MESSAGE, &case);
    assert_plain_create_failure(
        terminal_error(&result),
        CIDR_MESSAGE,
        Retryability::Unclassified,
    );
    checks.finish();
}

async fn refused_with_identifier_and_not_found(seam: Seam) {
    let resource = role_resource().await;
    let mut checks = Checks::default();
    for code in REFUSED_CODES {
        for source in IDENTIFIER_SOURCES {
            let case = format!("code={code} case={seam:?}/{source:?}/not-found");
            let (provider, service) = provider_with_script([
                (
                    "CreateResource",
                    vec![source.create_reply("refused-create")],
                ),
                (
                    "GetResourceRequestStatus",
                    vec![status_reply_with_error_code(
                        "FAILED",
                        source.event_identifier(),
                        Some(code),
                        Some(TERMINAL_MESSAGE),
                    )],
                ),
                ("GetResource", vec![not_found()]),
            ])
            .await;
            let token = start_create(&provider, &resource).await;
            let result = seam.step(&provider, &resource, token).await;
            checks.calls(&service, 1, 1, &case);
            checks.no_resource(&result, &case);
        }
    }
    checks.finish();
}

async fn refused_without_identifier(seam: Seam) {
    let resource = role_resource().await;
    let mut checks = Checks::default();
    for code in REFUSED_CODES {
        let case = format!("code={code} case={seam:?}/no-identifier/non-retryable");
        let (provider, service) = provider_with_script([
            (
                "CreateResource",
                vec![mutation_reply_without_identifier("refused-create")],
            ),
            (
                "GetResourceRequestStatus",
                vec![status_reply_with_error_code(
                    "FAILED",
                    None,
                    Some(code),
                    Some(TERMINAL_MESSAGE),
                )],
            ),
            ("GetResource", vec![ReadResult::Found.reply()]),
        ])
        .await;
        let token = start_create(&provider, &resource).await;
        let result = seam.step(&provider, &resource, token).await;
        checks.calls(&service, 1, 0, &case);
        checks.no_resource(&result, &case);
    }
    checks.finish();
}

async fn uncertain_with_identifier(seam: Seam) {
    let resource = role_resource().await;
    let mut checks = Checks::default();
    let cases = UNCERTAIN_CODES
        .into_iter()
        .map(|code| ("FAILED", code))
        .chain([("CANCEL_COMPLETE", None)]);
    for (status, code) in cases {
        for source in IDENTIFIER_SOURCES {
            for read in [ReadResult::Found, ReadResult::NotFound, ReadResult::Error] {
                let case = format!(
                    "code={} case={seam:?}/{status}/{source:?}/{read:?}",
                    code.unwrap_or("<none>")
                );
                let (provider, service) = provider_with_script([
                    (
                        "CreateResource",
                        vec![source.create_reply("uncertain-create")],
                    ),
                    (
                        "GetResourceRequestStatus",
                        vec![status_reply_with_error_code(
                            status,
                            source.event_identifier(),
                            code,
                            Some(TERMINAL_MESSAGE),
                        )],
                    ),
                    ("GetResource", vec![read.reply()]),
                ])
                .await;
                let token = start_create(&provider, &resource).await;
                let result = seam.step(&provider, &resource, token).await;
                checks.calls(&service, 1, 1, &case);
                checks.no_resource(&result, &case);
                assert_unowned_read_failure(terminal_error(&result), ROLE_NAME, read);
                checks.failure_details(&result, code, TERMINAL_MESSAGE, &case);
            }
        }
    }
    checks.finish();
}

async fn uncertain_without_identifier_non_retryable(seam: Seam) {
    let resource = role_resource().await;
    let mut checks = Checks::default();
    for code in UNCERTAIN_CODES.into_iter().chain(REFUSED_CODES.map(Some)) {
        let case = format!(
            "code={} case={seam:?}/no-identifier/non-retryable",
            code.unwrap_or("<none>")
        );
        let (provider, service) = provider_with_script([
            (
                "CreateResource",
                vec![mutation_reply_without_identifier("uncertain-create")],
            ),
            (
                "GetResourceRequestStatus",
                vec![status_reply_with_error_code(
                    "FAILED",
                    None,
                    code,
                    Some(TERMINAL_MESSAGE),
                )],
            ),
            ("GetResource", vec![ReadResult::Found.reply()]),
        ])
        .await;
        let token = start_create(&provider, &resource).await;
        let result = seam.step(&provider, &resource, token).await;
        checks.calls(&service, 1, 0, &case);
        checks.no_resource(&result, &case);
    }
    checks.finish();
}

#[tokio::test(start_paused = true)]
async fn poll_uncertain_without_identifier_retries_with_budget() {
    let resource = role_resource().await;
    let mut checks = Checks::default();
    for code in UNCERTAIN_CODES.into_iter().chain(REFUSED_CODES.map(Some)) {
        let case = format!(
            "code={} case=Poll/no-identifier/retryable/budget-remains",
            code.unwrap_or("<none>")
        );
        let (provider, service) = provider_with_script([
            (
                "CreateResource",
                vec![
                    mutation_reply_without_identifier("uncertain-first"),
                    mutation_reply_without_identifier("uncertain-resent"),
                ],
            ),
            (
                "GetResourceRequestStatus",
                vec![status_reply_with_error_code(
                    "FAILED",
                    None,
                    code,
                    Some(RETRYABLE_MESSAGE),
                )],
            ),
            ("GetResource", vec![not_found()]),
        ])
        .await;
        let token = start_create(&provider, &resource).await;
        let token =
            resend_after_failure(&provider, &service, &resource, token, &mut checks, &case).await;
        checks.calls(&service, 2, 0, &case);
        checks.equal(
            service.calls("GetResourceRequestStatus"),
            1,
            &case,
            "status polls",
        );
        checks.equal(token.identifier(), None, &case, "resent identifier");
        checks.equal(
            matches!(token, CcCreateToken::Operation(CcCreateOperation::InFlight(ref request))
                if request.request() == &RequestToken::from("uncertain-resent")),
            true,
            &case,
            "resent request token",
        );
    }
    checks.finish();
}

#[tokio::test(start_paused = true)]
async fn resume_uncertain_without_identifier_does_not_retry_with_budget() {
    let resource = role_resource().await;
    let mut checks = Checks::default();
    for code in UNCERTAIN_CODES.into_iter().chain(REFUSED_CODES.map(Some)) {
        let case = format!(
            "code={} case=Resume/no-identifier/retryable/budget-remains",
            code.unwrap_or("<none>")
        );
        let (provider, service) = provider_with_script([
            (
                "CreateResource",
                vec![mutation_reply_without_identifier("uncertain-first")],
            ),
            (
                "GetResourceRequestStatus",
                vec![status_reply_with_error_code(
                    "FAILED",
                    None,
                    code,
                    Some(RETRYABLE_MESSAGE),
                )],
            ),
        ])
        .await;
        let token = start_create(&provider, &resource).await;
        let result = Seam::Resume.step(&provider, &resource, token).await;
        checks.calls(&service, 1, 0, &case);
        checks.equal(
            matches!(result, Err(TestCreateVerdict::NotCreated(_))),
            true,
            &case,
            "not created",
        );
        checks.failure_details(&result, code, RETRYABLE_MESSAGE, &case);
    }
    checks.finish();
}

async fn uncertain_without_identifier_exhausted(seam: Seam) {
    let resource = role_resource().await;
    let mut checks = Checks::default();
    // IAM Role uses the default budget: twelve retries after terminal failures.
    const RETRIES: u32 = 12;
    for code in UNCERTAIN_CODES.into_iter().chain(REFUSED_CODES.map(Some)) {
        let case = format!(
            "code={} case={seam:?}/no-identifier/retryable/budget-exhausted",
            code.unwrap_or("<none>")
        );
        let creates = (0..=RETRIES)
            .map(|attempt| {
                mutation_reply_without_identifier(&format!("exhausted-create-{attempt}"))
            })
            .collect();
        let (provider, service) = provider_with_script([
            ("CreateResource", creates),
            (
                "GetResourceRequestStatus",
                vec![status_reply_with_error_code(
                    "FAILED",
                    None,
                    code,
                    Some(RETRYABLE_MESSAGE),
                )],
            ),
            ("GetResource", vec![not_found()]),
        ])
        .await;
        let mut token = start_create(&provider, &resource).await;
        for _ in 0..RETRIES {
            token = resend_after_failure(&provider, &service, &resource, token, &mut checks, &case)
                .await;
        }
        checks.equal(token.attempt(), RETRIES, &case, "exhausted attempt");
        let result = seam.step(&provider, &resource, token).await;
        checks.calls(&service, RETRIES as usize + 1, 0, &case);
        checks.equal(
            service.calls("GetResourceRequestStatus"),
            RETRIES as usize + 1,
            &case,
            "status polls",
        );
        checks.no_resource(&result, &case);
        checks.failure_details(&result, code, RETRYABLE_MESSAGE, &case);
    }
    checks.finish();
}

async fn cancel_complete_without_identifier(seam: Seam) {
    let resource = role_resource().await;
    for message in [TERMINAL_MESSAGE, RETRYABLE_MESSAGE] {
        let (provider, service) = provider_with_script([
            (
                "CreateResource",
                vec![mutation_reply_without_identifier("cancelled-create")],
            ),
            (
                "GetResourceRequestStatus",
                vec![status_reply_with_error_code(
                    "CANCEL_COMPLETE",
                    None,
                    None,
                    Some(message),
                )],
            ),
        ])
        .await;
        let token = start_create(&provider, &resource).await;
        let result = seam.step(&provider, &resource, token).await;
        assert!(
            matches!(result, Err(TestCreateVerdict::NotCreated(_))),
            "{result:?}"
        );
        assert_eq!(service.calls("GetResource"), 0);
        assert_eq!(service.calls("CreateResource"), 1);
    }
}

fn retry_then_already_exists_statuses(resends: usize, identifier: Option<&str>) -> Vec<Reply> {
    let mut replies = vec![
        status_reply_with_error_code(
            "FAILED",
            None,
            Some("Throttling"),
            Some(RETRYABLE_MESSAGE),
        );
        resends
    ];
    replies.push(status_reply_with_error_code(
        "FAILED",
        identifier,
        Some("AlreadyExists"),
        Some(TERMINAL_MESSAGE),
    ));
    replies
}

async fn already_exists_after_resend_with_identifier(seam: Seam) {
    let resource = role_resource().await;
    let mut checks = Checks::default();
    for resends in [1, 2] {
        for source in IDENTIFIER_SOURCES {
            for read in [ReadResult::Found, ReadResult::NotFound, ReadResult::Error] {
                let case = format!(
                    "code=AlreadyExists case={seam:?}/{source:?}/{read:?}/after-{resends}-resends"
                );
                let mut creates = (0..resends)
                    .map(|attempt| {
                        mutation_reply_without_identifier(&format!("retry-create-{attempt}"))
                    })
                    .collect::<Vec<_>>();
                creates.push(source.create_reply("already-exists-create"));
                let (provider, service) = provider_with_script([
                    ("CreateResource", creates),
                    (
                        "GetResourceRequestStatus",
                        retry_then_already_exists_statuses(resends, source.event_identifier()),
                    ),
                    (
                        "GetResource",
                        (0..resends)
                            .map(|_| not_found())
                            .chain([read.reply()])
                            .collect(),
                    ),
                ])
                .await;
                let mut token = start_create(&provider, &resource).await;
                for _ in 0..resends {
                    token = resend_after_failure(
                        &provider,
                        &service,
                        &resource,
                        token,
                        &mut checks,
                        &case,
                    )
                    .await;
                }
                let result = seam.step(&provider, &resource, token).await;
                checks.calls(&service, resends + 1, 0, &case);
                checks.equal(
                    service.calls("GetResourceRequestStatus"),
                    resends + 1,
                    &case,
                    "status polls",
                );
                checks.no_resource(&result, &case);
                checks.failure_details(&result, Some("AlreadyExists"), TERMINAL_MESSAGE, &case);
            }
        }
    }
    checks.finish();
}

async fn already_exists_after_resend_without_identifier(seam: Seam) {
    let resource = role_resource().await;
    let mut checks = Checks::default();
    for resends in [1, 2] {
        let case =
            format!("code=AlreadyExists case={seam:?}/no-identifier/after-{resends}-resends");
        let creates = (0..=resends)
            .map(|attempt| mutation_reply_without_identifier(&format!("retry-create-{attempt}")))
            .collect();
        let (provider, service) = provider_with_script([
            ("CreateResource", creates),
            (
                "GetResourceRequestStatus",
                retry_then_already_exists_statuses(resends, None),
            ),
            ("GetResource", vec![not_found()]),
        ])
        .await;
        let mut token = start_create(&provider, &resource).await;
        for _ in 0..resends {
            token = resend_after_failure(&provider, &service, &resource, token, &mut checks, &case)
                .await;
        }
        let result = seam.step(&provider, &resource, token).await;
        checks.calls(&service, resends + 1, 0, &case);
        checks.equal(
            service.calls("GetResourceRequestStatus"),
            resends + 1,
            &case,
            "status polls",
        );
        checks.no_resource(&result, &case);
        checks.failure_details(&result, Some("AlreadyExists"), TERMINAL_MESSAGE, &case);
        assert_plain_create_failure(
            terminal_error(&result),
            TERMINAL_MESSAGE,
            Retryability::Unclassified,
        );
    }
    checks.finish();
}

macro_rules! both_seams {
    ($poll:ident, $resume:ident, $scenario:ident) => {
        #[tokio::test(start_paused = true)]
        async fn $poll() {
            $scenario(Seam::Poll).await;
        }

        #[tokio::test(start_paused = true)]
        async fn $resume() {
            $scenario(Seam::Resume).await;
        }
    };
}

both_seams!(
    poll_already_exists_first_attempt_with_identifier_is_no_resource,
    resume_already_exists_first_attempt_with_identifier_is_no_resource,
    already_exists_first_attempt_with_identifier
);
both_seams!(
    poll_already_exists_first_attempt_without_identifier_is_no_resource,
    resume_already_exists_first_attempt_without_identifier_is_no_resource,
    already_exists_first_attempt_without_identifier
);
both_seams!(
    poll_subnet_cidr_conflict_without_identifier_is_plain_failure,
    resume_subnet_cidr_conflict_without_identifier_is_plain_failure,
    subnet_cidr_conflict_without_identifier
);
both_seams!(
    poll_refused_with_identifier_and_not_found_is_no_resource,
    resume_refused_with_identifier_and_not_found_is_no_resource,
    refused_with_identifier_and_not_found
);
both_seams!(
    poll_refused_without_identifier_is_no_resource,
    resume_refused_without_identifier_is_no_resource,
    refused_without_identifier
);
both_seams!(
    poll_uncertain_with_identifier_without_evidence_is_no_resource,
    resume_uncertain_with_identifier_without_evidence_is_no_resource,
    uncertain_with_identifier
);
both_seams!(
    poll_uncertain_without_identifier_non_retryable_is_no_resource,
    resume_uncertain_without_identifier_non_retryable_is_no_resource,
    uncertain_without_identifier_non_retryable
);
both_seams!(
    poll_uncertain_without_identifier_exhausted_is_no_resource,
    resume_uncertain_without_identifier_exhausted_is_no_resource,
    uncertain_without_identifier_exhausted
);
both_seams!(
    poll_cancel_complete_without_identifier_is_not_created_without_reissue,
    resume_cancel_complete_without_identifier_is_not_created_without_reissue,
    cancel_complete_without_identifier
);
both_seams!(
    poll_already_exists_after_resend_with_identifier_is_no_resource,
    resume_already_exists_after_resend_with_identifier_is_no_resource,
    already_exists_after_resend_with_identifier
);
both_seams!(
    poll_already_exists_after_resend_without_identifier_is_no_resource,
    resume_already_exists_after_resend_without_identifier_is_no_resource,
    already_exists_after_resend_without_identifier
);

#[derive(Clone, Copy, Debug)]
enum Fixture {
    Vpc,
    Role,
    GeneratedRoleName,
    RolePolicy,
    Topic,
}

impl Fixture {
    async fn resource(self) -> ProviderReadyResource {
        match self {
            Self::Vpc => common::normalize_resource(vpc_resource()).await,
            Self::Role => role_resource().await,
            Self::GeneratedRoleName => role_resource_with_name(false).await,
            Self::RolePolicy => {
                common::normalize_resource(
                    Resource::with_provider("awscc", "iam.RolePolicy", "ownership", None)
                        .with_attribute("role_name", string(ROLE_NAME))
                        .with_attribute("policy_name", string("ownership-policy")),
                )
                .await
            }
            Self::Topic => {
                common::normalize_resource(
                    Resource::with_provider("awscc", "sns.Topic", "ownership", None)
                        .with_attribute("topic_name", string("ownership-topic")),
                )
                .await
            }
        }
    }

    fn identifier(self) -> &'static str {
        match self {
            Self::Vpc => VPC_ID,
            Self::Role | Self::GeneratedRoleName => ROLE_NAME,
            Self::RolePolicy => "ownership-policy|failed-create-ownership-role",
            Self::Topic => "arn:aws:sns:ap-northeast-1:123456789012:ownership-topic",
        }
    }

    fn w1(self) -> bool {
        matches!(self, Self::Vpc)
    }

    fn read(self, result: ReadResult) -> Reply {
        if !matches!(result, ReadResult::Found) {
            return result.reply();
        }
        let (name, props) = match self {
            Self::Vpc => (VPC_TYPE, vpc_properties()),
            Self::Role | Self::GeneratedRoleName => {
                (ROLE_TYPE, json!({"RoleName": ROLE_NAME, "Arn": ROLE_ARN}))
            }
            Self::RolePolicy => (
                "AWS::IAM::RolePolicy",
                json!({"PolicyName": "ownership-policy", "RoleName": ROLE_NAME}),
            ),
            Self::Topic => (
                "AWS::SNS::Topic",
                json!({"TopicArn": self.identifier(), "TopicName": "ownership-topic"}),
            ),
        };
        get_resource_reply(name, self.identifier(), props)
    }
}

fn terminal_error(result: &StepResult) -> &ProviderError {
    match result {
        Err(TestCreateVerdict::NotCreated(error) | TestCreateVerdict::NoResource(error))
        | Err(TestCreateVerdict::IdentifierReported { error, .. }) => error,
        other => panic!("expected terminal verdict without a token: {other:?}"),
    }
}

fn assert_plain_create_failure(error: &ProviderError, message: &str, retryability: Retryability) {
    let error = error.clone().into_host_for_test();
    let text = error.to_string();
    assert!(
        text.contains(&format!(
            "Cloud Control create ended with FAILED: {message}"
        )),
        "{text}"
    );
    assert!(!text.contains("import"), "{text}");
    assert!(
        !text.contains("already exists and was not created"),
        "{text}"
    );
    assert!(error.detail().cause().is_none(), "{text}");
    assert_eq!(error.retryability(), retryability, "{text}");
    assert_eq!(
        error.is_transient(),
        retryability == Retryability::Transient,
        "{text}"
    );
}

#[derive(Clone, Copy, Debug)]
enum ExpectedVerdict {
    IdentifierReported,
    NotCreated,
    NoResource,
}

fn assert_verdict(
    result: &StepResult,
    expected: ExpectedVerdict,
    read: ReadResult,
    identifier: &str,
) {
    match (expected, result) {
        (
            ExpectedVerdict::IdentifierReported,
            Err(TestCreateVerdict::IdentifierReported {
                identifier: actual,
                observation,
                error,
            }),
        ) => {
            assert_eq!(actual.as_str(), identifier);
            assert_eq!(error.retryability(), Retryability::Unclassified);
            assert!(matches!(
                (read, observation.as_ref()),
                (
                    ReadResult::Found,
                    Observation::Read(ReadOutcome::Found { .. })
                ) | (
                    ReadResult::NotFound,
                    Observation::Read(ReadOutcome::NotFound { .. })
                ) | (ReadResult::Error, Observation::ReadFailed(_))
            ));
        }
        (ExpectedVerdict::NotCreated, Err(TestCreateVerdict::NotCreated(_)))
        | (ExpectedVerdict::NoResource, Err(TestCreateVerdict::NoResource(_))) => {}
        _ => panic!("expected {expected:?}: {result:?}"),
    }
}

fn assert_no_resource_source(result: &StepResult, source: IdentifierSource) {
    assert!(
        matches!(
            (source, result),
            (
                IdentifierSource::FailedEvent,
                Err(TestCreateVerdict::NotCreated(_))
            ) | (
                IdentifierSource::EarlierProgress,
                Err(TestCreateVerdict::NoResource(_))
            )
        ),
        "{source:?}: {result:?}"
    );
}

fn assert_conflict(error: &ProviderError, identifier: &str) {
    assert_ownership_remediation(
        error,
        &format!(
            "a resource with identifier `{identifier}` exists, but this create has no evidence of having created it, so it was not recorded in state\n  remediation: remove the conflicting resource, or import it"
        ),
    );
}

fn assert_unknown_existence(error: &ProviderError, identifier: &str) {
    assert_ownership_remediation(
        error,
        &format!(
            "the failed create reported identifier `{identifier}`, but its existence could not be checked and this create has no evidence of having created it, so it was not recorded in state\n  remediation: if it exists, remove the conflicting resource, or import it"
        ),
    );
}

fn assert_already_exists(error: &ProviderError, identifier: &str) {
    assert_ownership_remediation(
        error,
        &format!(
            "a resource with identifier `{identifier}` already exists and was not created by this request, so it was not recorded in state\n  remediation: remove the conflicting resource, or import it"
        ),
    );
}

fn assert_ownership_remediation(error: &ProviderError, expected: &str) {
    let error = error.clone().into_host_for_test();
    let text = error.to_string();
    assert!(text.contains(expected), "{text}");
    assert!(!error.is_transient(), "{text}");
    assert_eq!(error.retryability(), Retryability::Unclassified);
    assert_eq!(
        error
            .detail()
            .operation
            .as_ref()
            .map(ToString::to_string)
            .as_deref(),
        Some("cloudcontrol.CreateResource")
    );
}

fn assert_unowned_read_failure(error: &ProviderError, identifier: &str, read: ReadResult) {
    match read {
        ReadResult::Found => assert_conflict(error, identifier),
        ReadResult::Error => assert_unknown_existence(error, identifier),
        ReadResult::NotFound => {
            let error = error.clone().into_host_for_test();
            assert!(!error.to_string().contains("remediation:"), "{error}");
        }
    }
}

async fn ownership_decision_table(seam: Seam) {
    for fixture in [
        Fixture::Vpc,
        Fixture::Role,
        Fixture::GeneratedRoleName,
        Fixture::RolePolicy,
        Fixture::Topic,
    ] {
        let resource = fixture.resource().await;
        for (source, unrecorded) in [
            (IdentifierSource::FailedEvent, ExpectedVerdict::NotCreated),
            (
                IdentifierSource::EarlierProgress,
                ExpectedVerdict::NoResource,
            ),
        ] {
            let cases = [("FAILED", Some("AlreadyExists"), 'A')]
                .into_iter()
                .chain(REFUSED_CODES.map(|code| ("FAILED", Some(code), 'B')))
                .chain(UNCERTAIN_CODES.map(|code| ("FAILED", code, 'C')))
                .chain([
                    ("CANCEL_COMPLETE", Some("AlreadyExists"), 'A'),
                    ("CANCEL_COMPLETE", Some("Throttling"), 'C'),
                ]);
            for (status, code, class) in cases {
                for read in [ReadResult::Found, ReadResult::NotFound, ReadResult::Error] {
                    let identifier = fixture.identifier();
                    let (provider, service) = provider_with_script([
                        (
                            "CreateResource",
                            vec![match source {
                                IdentifierSource::FailedEvent => {
                                    mutation_reply_without_identifier("matrix")
                                }
                                IdentifierSource::EarlierProgress => {
                                    mutation_reply("matrix", identifier)
                                }
                            }],
                        ),
                        (
                            "GetResourceRequestStatus",
                            vec![status_reply_with_error_code(
                                status,
                                matches!(source, IdentifierSource::FailedEvent)
                                    .then_some(identifier),
                                code,
                                Some(TERMINAL_MESSAGE),
                            )],
                        ),
                        ("GetResource", vec![fixture.read(read)]),
                    ])
                    .await;
                    let token = start_create(&provider, &resource).await;
                    let result = seam.step(&provider, &resource, token).await;
                    let records = class != 'A'
                        && fixture.w1()
                        && (class == 'C' || !matches!(read, ReadResult::NotFound));
                    let expected = if records {
                        ExpectedVerdict::IdentifierReported
                    } else {
                        unrecorded
                    };
                    assert_verdict(&result, expected, read, identifier);
                    let error = terminal_error(&result);
                    let bound = error.clone().into_host_for_test();
                    assert_eq!(
                        bound.detail().code().map(|v| v.to_string()),
                        code.map(str::to_string),
                        "{fixture:?}/{source:?}/{status}/{code:?}/{read:?}"
                    );
                    assert!(bound.to_string().contains(&format!(
                        "Cloud Control create ended with {status}: {TERMINAL_MESSAGE}"
                    )));
                    if class == 'A' {
                        assert_already_exists(error, identifier);
                    } else if !fixture.w1() {
                        assert_unowned_read_failure(error, identifier, read);
                    }
                    assert_eq!(service.calls("CreateResource"), 1);
                    assert_eq!(service.calls("GetResource"), usize::from(class != 'A'));
                    assert_eq!(service.actions()[0], "CreateResource");
                }
            }
        }
    }
}

both_seams!(
    poll_ownership_decision_table,
    resume_ownership_decision_table,
    ownership_decision_table
);

async fn unowned_throttled_create_preserves_remediation_without_host_retry(seam: Seam) {
    let resource = role_resource().await;
    for source in IDENTIFIER_SOURCES {
        for read in [ReadResult::Found, ReadResult::NotFound, ReadResult::Error] {
            let (provider, service) = provider_with_script([
                (
                    "CreateResource",
                    vec![source.create_reply("unowned-throttled")],
                ),
                (
                    "GetResourceRequestStatus",
                    vec![status_reply_with_error_code(
                        "FAILED",
                        source.event_identifier(),
                        Some("Throttling"),
                        Some("Rate exceeded"),
                    )],
                ),
                ("GetResource", vec![read.reply()]),
            ])
            .await;
            let token = start_create(&provider, &resource).await;
            let result = seam.step(&provider, &resource, token).await;
            assert_no_resource_source(&result, source);
            let error = terminal_error(&result);
            assert_unowned_read_failure(error, ROLE_NAME, read);
            let error = error.clone().into_host_for_test();
            assert_eq!(
                error.is_transient(),
                read == ReadResult::NotFound,
                "{error}"
            );
            assert_eq!(
                error
                    .detail()
                    .code()
                    .map(|code| code.to_string())
                    .as_deref(),
                Some("Throttling")
            );
            assert!(error.to_string().contains("Rate exceeded"));
            assert_eq!(service.calls("CreateResource"), 1);
            assert_eq!(service.calls("GetResource"), 1);
        }
    }
}

both_seams!(
    poll_unowned_throttled_create_is_transient_only_when_not_found,
    resume_unowned_throttled_create_is_transient_only_when_not_found,
    unowned_throttled_create_preserves_remediation_without_host_retry
);

async fn expired_token_ownership_table(seam: Seam) {
    for fixture in [
        Fixture::Vpc,
        Fixture::Role,
        Fixture::GeneratedRoleName,
        Fixture::RolePolicy,
        Fixture::Topic,
    ] {
        let resource = fixture.resource().await;
        for read in [ReadResult::Found, ReadResult::NotFound, ReadResult::Error] {
            let (provider, service) = provider_with_script([
                (
                    "CreateResource",
                    vec![mutation_reply("expired", fixture.identifier())],
                ),
                (
                    "GetResourceRequestStatus",
                    vec![Reply::Error {
                        status: 400,
                        code: "RequestTokenNotFoundException",
                        message: "request token expired",
                    }],
                ),
                ("GetResource", vec![fixture.read(read)]),
            ])
            .await;
            let token = start_create(&provider, &resource).await;
            let result = seam.step(&provider, &resource, token).await;
            match read {
                ReadResult::Error => {
                    expect_create_pending(result.expect("read error remains pending"));
                }
                ReadResult::NotFound => assert_verdict(
                    &result,
                    ExpectedVerdict::NoResource,
                    read,
                    fixture.identifier(),
                ),
                ReadResult::Found if !fixture.w1() => {
                    assert_verdict(
                        &result,
                        ExpectedVerdict::NoResource,
                        read,
                        fixture.identifier(),
                    );
                    let error = terminal_error(&result).clone().into_host_for_test();
                    let text = error.to_string();
                    assert!(text.contains(&format!("identifier `{}` exists, but this create has no evidence of having created it", fixture.identifier())), "{text}");
                    assert!(
                        text.contains("remove the conflicting resource, or import it"),
                        "{text}"
                    );
                    assert!(!error.is_transient(), "{text}");
                }
                ReadResult::Found => assert!(
                    matches!(
                        result,
                        Ok(TestCreateStep::Succeeded { .. } | TestCreateStep::Completed { .. })
                    ),
                    "{result:?}"
                ),
            }
            assert_eq!(service.calls("GetResource"), 1);
        }
    }
}
both_seams!(
    poll_expired_token_ownership_table,
    resume_expired_token_ownership_table,
    expired_token_ownership_table
);

async fn issued_send_failure_requires_ownership_evidence(seam: Seam) {
    for (fixture, expected) in [
        (Fixture::Vpc, ExpectedVerdict::IdentifierReported),
        (Fixture::Role, ExpectedVerdict::NoResource),
        (Fixture::GeneratedRoleName, ExpectedVerdict::NoResource),
        (Fixture::Topic, ExpectedVerdict::NoResource),
    ] {
        let resource = fixture.resource().await;
        for read in [ReadResult::Found, ReadResult::NotFound, ReadResult::Error] {
            let (provider, service) = provider_with_script([
                ("CreateResource", vec![invalid_request()]),
                ("GetResource", vec![fixture.read(read)]),
            ])
            .await;
            let token = create_token(json!({"phase":"unconfirmed", "attempt":1,
                "resends":1, "client_token":TEST_CLIENT_TOKEN,
                "client_token_created_at_unix_secs": unix_time_secs()}));
            let issued = TestIssuedCreate {
                identifier: common::applied_identifier(fixture.identifier()),
            };
            let request = PollRequest {
                finality: PollFinality::Continue,
            };
            let result = match seam {
                Seam::Poll => {
                    provider
                        .poll_create_step(
                            resource.as_resource(),
                            CcCreatePoll::<TestCreateAttempt, TestIssuedCreate>::Issued(
                                issued, token,
                            ),
                            request,
                        )
                        .await
                }
                Seam::Resume => {
                    let step = provider
                        .resume_create_step(
                            resource.as_resource(),
                            CcCreateResume::<TestCreateAttempt, TestIssuedCreate>::Issued(
                                issued,
                                token.clone(),
                            ),
                            request,
                        )
                        .await
                        .expect("an issued unconfirmed resume must only re-pend");
                    let TestCreateStep::Pending {
                        token: next_token,
                        issued: Some(identifier),
                        ..
                    } = step
                    else {
                        panic!("an issued unconfirmed resume must remain pending: {step:?}");
                    };
                    assert_eq!(next_token, token);
                    assert_eq!(identifier.as_str(), fixture.identifier());
                    assert_eq!(service.calls("CreateResource"), 0);
                    assert_eq!(service.calls("GetResource"), 0);
                    assert!(service.actions().is_empty());
                    provider
                        .poll_create_step(
                            resource.as_resource(),
                            CcCreatePoll::<TestCreateAttempt, TestIssuedCreate>::Issued(
                                TestIssuedCreate { identifier },
                                next_token,
                            ),
                            PollRequest {
                                finality: PollFinality::Continue,
                            },
                        )
                        .await
                }
            };
            assert_verdict(&result, expected, read, fixture.identifier());
            if !fixture.w1() {
                assert_unowned_read_failure(terminal_error(&result), fixture.identifier(), read);
            }
            assert_eq!(service.calls("CreateResource"), 1);
            assert_eq!(service.calls("GetResource"), 1);
        }
    }
}
both_seams!(
    poll_issued_send_failure_requires_ownership_evidence,
    resume_then_poll_issued_send_failure_requires_ownership_evidence,
    issued_send_failure_requires_ownership_evidence
);

async fn pre_send_retry_does_not_turn_first_already_exists_into_uncertain(seam: Seam) {
    let resource = role_resource().await;
    let (provider, service) = provider_with_script([
        (
            "CreateResource",
            vec![
                throttled(),
                throttled(),
                throttled(),
                mutation_reply("accepted", ROLE_NAME),
            ],
        ),
        ("GetResource", vec![not_found()]),
        (
            "GetResourceRequestStatus",
            vec![status_reply_with_error_code(
                "FAILED",
                Some(ROLE_NAME),
                Some("AlreadyExists"),
                Some(RETRYABLE_MESSAGE),
            )],
        ),
    ])
    .await;
    let (token, _) = expect_create_pending(
        provider
            .create_step(resource.as_resource(), TestCreateAttempt)
            .await
            .unwrap(),
    );
    let (accepted, _) =
        expect_create_pending(seam.step(&provider, &resource, token).await.unwrap());
    assert_eq!(accepted.attempt(), 1);
    let result = seam.step(&provider, &resource, accepted).await;
    assert_verdict(
        &result,
        ExpectedVerdict::NoResource,
        ReadResult::NotFound,
        ROLE_NAME,
    );
    assert_eq!(
        service.actions(),
        [
            "CreateResource",
            "CreateResource",
            "CreateResource",
            "CreateResource",
            "GetResourceRequestStatus"
        ]
    );
}
both_seams!(
    poll_pre_send_retry_is_still_first_create,
    resume_pre_send_retry_is_still_first_create,
    pre_send_retry_does_not_turn_first_already_exists_into_uncertain
);

async fn already_exists_after_resend_ownership_table(seam: Seam) {
    for fixture in [Fixture::Vpc, Fixture::Role, Fixture::Topic] {
        let resource = fixture.resource().await;
        for (source, expected) in [
            (IdentifierSource::FailedEvent, ExpectedVerdict::NotCreated),
            (
                IdentifierSource::EarlierProgress,
                ExpectedVerdict::NoResource,
            ),
        ] {
            let identifier = fixture.identifier();
            let (provider, service) = provider_with_script([
                (
                    "CreateResource",
                    vec![
                        mutation_reply_without_identifier("first"),
                        match source {
                            IdentifierSource::FailedEvent => {
                                mutation_reply_without_identifier("second")
                            }
                            IdentifierSource::EarlierProgress => {
                                mutation_reply("second", identifier)
                            }
                        },
                    ],
                ),
                (
                    "GetResourceRequestStatus",
                    retry_then_already_exists_statuses(
                        1,
                        matches!(source, IdentifierSource::FailedEvent).then_some(identifier),
                    ),
                ),
                ("GetResource", vec![fixture.read(ReadResult::Found)]),
            ])
            .await;
            let token = start_create(&provider, &resource).await;
            let (scheduled, _) =
                expect_create_pending(Seam::Poll.step(&provider, &resource, token).await.unwrap());
            let (accepted, _) = expect_create_pending(
                Seam::Poll
                    .step(&provider, &resource, scheduled)
                    .await
                    .unwrap(),
            );
            let result = seam.step(&provider, &resource, accepted).await;
            assert_verdict(&result, expected, ReadResult::Found, identifier);
            assert_already_exists(terminal_error(&result), identifier);
            assert_eq!(
                terminal_error(&result)
                    .clone()
                    .into_host_for_test()
                    .detail()
                    .code()
                    .unwrap()
                    .to_string(),
                "AlreadyExists"
            );
            assert_eq!(service.calls("CreateResource"), 2);
            assert_eq!(service.calls("GetResource"), 0);
        }
    }
}
both_seams!(
    poll_already_exists_after_resend_table,
    resume_already_exists_after_resend_table,
    already_exists_after_resend_ownership_table
);

async fn two_bindings_with_same_role_name_do_not_adopt_the_first_role(seam: Seam) {
    let first = role_resource_at("first", true).await;
    let second = role_resource_at("second", true).await;
    assert_ne!(first.as_resource().id, second.as_resource().id);
    let (provider, service) = provider_with_script([
        (
            "CreateResource",
            vec![
                mutation_reply("first", ROLE_NAME),
                mutation_reply("second", ROLE_NAME),
            ],
        ),
        (
            "GetResourceRequestStatus",
            vec![
                status_reply("SUCCESS", Some(ROLE_NAME), None),
                status_reply_with_error_code(
                    "FAILED",
                    Some(ROLE_NAME),
                    Some("AlreadyExists"),
                    Some(TERMINAL_MESSAGE),
                ),
            ],
        ),
        // This resource remains readable, but that cannot authorize the second binding.
        ("GetResource", vec![ReadResult::Found.reply()]),
    ])
    .await;
    let token = start_create(&provider, &first).await;
    let result = seam.step(&provider, &first, token).await;
    assert!(
        matches!(
            result,
            Ok(TestCreateStep::Succeeded { .. } | TestCreateStep::Completed { .. })
        ),
        "{result:?}"
    );
    let token = start_create(&provider, &second).await;
    let result = seam.step(&provider, &second, token).await;
    assert_no_resource_source(&result, IdentifierSource::EarlierProgress);
    assert_already_exists(terminal_error(&result), ROLE_NAME);
    assert_eq!(service.calls("CreateResource"), 2);
    assert_eq!(service.calls("GetResource"), 1);
    let requests = service.bodies("CreateResource");
    for request in requests {
        let request: JsonValue = serde_json::from_str(&request).unwrap();
        let desired: JsonValue =
            serde_json::from_str(request["DesiredState"].as_str().unwrap()).unwrap();
        assert_eq!(desired["RoleName"], ROLE_NAME);
    }
}
both_seams!(
    poll_two_bindings_with_same_role_name_do_not_adopt,
    resume_two_bindings_with_same_role_name_do_not_adopt,
    two_bindings_with_same_role_name_do_not_adopt_the_first_role
);

async fn already_exists_never_adopts_a_readable_foreign_bucket(seam: Seam) {
    let resource = common::normalize_resource(
        Resource::with_provider("awscc", "s3.Bucket", "foreign", None)
            .with_attribute("bucket_name", string("foreign-owned-bucket")),
    )
    .await;
    let (provider, service) = provider_with_script([
        ("CreateResource", vec![mutation_reply("foreign", "foreign-owned-bucket")]),
        ("GetResourceRequestStatus", vec![status_reply_with_error_code(
            "FAILED", Some("foreign-owned-bucket"), Some("AlreadyExists"),
            Some("The bucket already exists in another account"),
        )]),
        ("GetResource", vec![get_resource_reply("AWS::S3::Bucket", "foreign-owned-bucket",
            json!({"BucketName":"foreign-owned-bucket", "Arn":"arn:aws:s3:::foreign-owned-bucket"}))]),
    ]).await;
    let token = start_create(&provider, &resource).await;
    let result = seam.step(&provider, &resource, token).await;
    assert_no_resource_source(&result, IdentifierSource::EarlierProgress);
    assert_already_exists(terminal_error(&result), "foreign-owned-bucket");
    assert_eq!(service.calls("GetResource"), 0);
    assert_eq!(service.calls("CreateResource"), 1);
}
both_seams!(
    poll_already_exists_never_adopts_a_foreign_bucket,
    resume_already_exists_never_adopts_a_foreign_bucket,
    already_exists_never_adopts_a_readable_foreign_bucket
);

async fn issued_handle_with_not_issued_token_has_no_recording_path(seam: Seam) {
    let resource = Fixture::Vpc.resource().await;
    let (provider, service) = provider_with_script([]).await;
    let token =
        create_token(json!({"phase":"not_issued", "attempt":1, "client_token":TEST_CLIENT_TOKEN}));
    let issued = TestIssuedCreate {
        identifier: common::applied_identifier(VPC_ID),
    };
    let request = PollRequest {
        finality: PollFinality::Continue,
    };
    let result = match seam {
        Seam::Poll => {
            provider
                .poll_create_step(
                    resource.as_resource(),
                    CcCreatePoll::<TestCreateAttempt, TestIssuedCreate>::Issued(issued, token),
                    request,
                )
                .await
        }
        Seam::Resume => {
            provider
                .resume_create_step(
                    resource.as_resource(),
                    CcCreateResume::<TestCreateAttempt, TestIssuedCreate>::Issued(issued, token),
                    request,
                )
                .await
        }
    };
    assert!(
        matches!(result, Err(TestCreateVerdict::NoResource(_))),
        "{result:?}"
    );
    assert!(service.actions().is_empty());
}
both_seams!(
    poll_issued_handle_with_not_issued_token_cannot_record,
    resume_issued_handle_with_not_issued_token_cannot_record,
    issued_handle_with_not_issued_token_has_no_recording_path
);

async fn expired_token_without_identifier_preserves_pending_token(seam: Seam) {
    for fixture in [Fixture::Vpc, Fixture::Role] {
        let resource = fixture.resource().await;
        let (provider, service) = provider_with_script([
            (
                "CreateResource",
                vec![mutation_reply_without_identifier("expired")],
            ),
            (
                "GetResourceRequestStatus",
                vec![Reply::Error {
                    status: 400,
                    code: "RequestTokenNotFoundException",
                    message: "request token expired",
                }],
            ),
        ])
        .await;
        let token = start_create(&provider, &resource).await;
        let result = seam.step(&provider, &resource, token.clone()).await;
        match (seam, result) {
            (
                Seam::Poll,
                Ok(TestCreateStep::Pending {
                    token: next_token,
                    issued: None,
                    poll_after_secs,
                }),
            ) => {
                assert_eq!(next_token, token.with_poll_after_secs(5));
                assert_eq!(poll_after_secs, 5);
            }
            (
                Seam::Resume,
                Err(TestCreateVerdict::InFlight {
                    token: next_token,
                    identifier: None,
                    ..
                }),
            ) => {
                assert_eq!(next_token, token);
            }
            (_, result) => {
                panic!("expired token without an identifier must stay pending: {result:?}")
            }
        }
        assert_eq!(service.calls("GetResource"), 0);
    }
}
both_seams!(
    poll_expired_token_without_identifier_preserves_pending_token,
    resume_expired_token_without_identifier_preserves_pending_token,
    expired_token_without_identifier_preserves_pending_token
);
