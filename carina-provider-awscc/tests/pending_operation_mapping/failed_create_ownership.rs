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
    let resource = Resource::with_provider("awscc", "iam.Role", "ownership", None)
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
                        token.into_operation().expect("operation token"),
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

async fn role_provider_with_script(
    entries: impl IntoIterator<Item = (&'static str, Vec<Reply>)>,
) -> (AwsccProvider, Arc<ScriptedCloudControl>) {
    let mut entries: Vec<_> = entries.into_iter().collect();
    let reads = entries
        .iter_mut()
        .find(|(action, _)| *action == "GetResource")
        .unwrap();
    reads.1.insert(0, not_found());
    let (provider, service) = provider_with_script(entries).await;
    (provider, service)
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
            reads + creates,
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

    fn observation(&mut self, result: &StepResult, expected: ReadResult, case: &str) {
        let Err(TestCreateVerdict::IdentifierReported {
            identifier,
            observation,
            ..
        }) = result
        else {
            self.0.push(format!(
                "{case}: expected IdentifierReported with {expected:?}, got {result:?}"
            ));
            return;
        };
        self.equal(identifier.as_str(), ROLE_NAME, case, "reported identifier");
        let matches = match (expected, observation.as_ref()) {
            (ReadResult::Found, Observation::Read(ReadOutcome::Found { state })) => {
                self.equal(
                    state.identifier().as_str(),
                    ROLE_NAME,
                    case,
                    "observed identifier",
                );
                self.equal(
                    state.attributes().get("role_name"),
                    Some(&string(ROLE_NAME).to_snapshot()),
                    case,
                    "observed role_name",
                );
                true
            }
            (ReadResult::NotFound, Observation::Read(ReadOutcome::NotFound { .. })) => true,
            (ReadResult::Error, Observation::ReadFailed(error)) => {
                self.equal(
                    error
                        .clone()
                        .into_host_for_test()
                        .to_string()
                        .contains("injected ownership read failure"),
                    true,
                    case,
                    "read failure retained",
                );
                true
            }
            _ => false,
        };
        self.equal(matches, true, case, &format!("{expected:?} observation"));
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

async fn resend_after_failure(
    seam: Seam,
    provider: &AwsccProvider,
    service: &ScriptedCloudControl,
    resource: &ProviderReadyResource,
    token: CcCreateToken,
    checks: &mut Checks,
    case: &str,
) -> CcCreateToken {
    let attempt = token.attempt();
    let creates = service.calls("CreateResource");
    let (scheduled, delay) =
        expect_create_pending(seam.step(provider, resource, token).await.unwrap_or_else(
            |result| panic!("{case}: retryable failure must schedule resend: {result:?}"),
        ));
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
        seam.step(provider, resource, scheduled)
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
                let (provider, service) = role_provider_with_script([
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
        let (provider, service) = role_provider_with_script([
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
    }
    checks.finish();
}

async fn refused_with_identifier_and_not_found(seam: Seam) {
    let resource = role_resource().await;
    let mut checks = Checks::default();
    for code in REFUSED_CODES {
        for source in IDENTIFIER_SOURCES {
            let case = format!("code={code} case={seam:?}/{source:?}/not-found");
            let (provider, service) = role_provider_with_script([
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
        let (provider, service) = role_provider_with_script([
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
        checks.calls(&service, 1, 1, &case);
        checks.observation(&result, ReadResult::Found, &case);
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
                let (provider, service) = role_provider_with_script([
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
                checks.observation(&result, read, &case);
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
        let (provider, service) = role_provider_with_script([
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
        checks.calls(&service, 1, 1, &case);
        checks.observation(&result, ReadResult::Found, &case);
    }
    checks.finish();
}

async fn uncertain_without_identifier_retries_with_budget(seam: Seam) {
    let resource = role_resource().await;
    let mut checks = Checks::default();
    for code in UNCERTAIN_CODES.into_iter().chain(REFUSED_CODES.map(Some)) {
        let case = format!(
            "code={} case={seam:?}/no-identifier/retryable/budget-remains",
            code.unwrap_or("<none>")
        );
        let (provider, service) = role_provider_with_script([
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
        let token = resend_after_failure(
            seam,
            &provider,
            &service,
            &resource,
            token,
            &mut checks,
            &case,
        )
        .await;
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
        let (provider, service) = role_provider_with_script([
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
            token = resend_after_failure(
                seam,
                &provider,
                &service,
                &resource,
                token,
                &mut checks,
                &case,
            )
            .await;
        }
        checks.equal(token.attempt(), RETRIES, &case, "exhausted attempt");
        let result = seam.step(&provider, &resource, token).await;
        checks.calls(&service, RETRIES as usize + 1, 1, &case);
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
    let mut checks = Checks::default();
    for message in [TERMINAL_MESSAGE, RETRYABLE_MESSAGE] {
        let case = format!("code=<none> case={seam:?}/CANCEL_COMPLETE/no-identifier/{message}");
        let (provider, service) = role_provider_with_script([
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
            ("GetResource", vec![ReadResult::Found.reply()]),
        ])
        .await;
        let token = start_create(&provider, &resource).await;
        let result = seam.step(&provider, &resource, token).await;
        checks.calls(&service, 1, 1, &case);
        checks.observation(&result, ReadResult::Found, &case);
    }
    checks.finish();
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
                let (provider, service) = role_provider_with_script([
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
                        seam,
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

async fn already_exists_after_resend_discards_original_w2(seam: Seam) {
    let resource = role_resource().await;
    let (provider, service) = provider_with_script([
        ("GetResource", vec![not_found()]),
        (
            "CreateResource",
            vec![
                mutation_reply_without_identifier("first"),
                mutation_reply_without_identifier("second"),
            ],
        ),
        (
            "GetResourceRequestStatus",
            retry_then_already_exists_statuses(1, Some(ROLE_NAME)),
        ),
    ])
    .await;
    let token = start_create(&provider, &resource).await;
    assert_eq!(
        serde_json::to_value(&token).unwrap()["read_absent"]["identifier"],
        ROLE_NAME
    );
    let mut checks = Checks::default();
    let case = format!("{seam:?}/named-role/pre-read-absent/resend/AlreadyExists");
    let resent = resend_after_failure(
        seam,
        &provider,
        &service,
        &resource,
        token,
        &mut checks,
        &case,
    )
    .await;
    assert_eq!(
        serde_json::to_value(&resent).unwrap()["read_absent"]["identifier"],
        ROLE_NAME
    );
    let result = seam.step(&provider, &resource, resent).await;
    checks.no_resource(&result, &case);
    checks.failure_details(&result, Some("AlreadyExists"), TERMINAL_MESSAGE, &case);
    checks.calls(&service, 2, 0, &case);
    checks.finish();
    assert_eq!(
        service.actions(),
        [
            "GetResource",
            "CreateResource",
            "GetResourceRequestStatus",
            "GetResource",
            "CreateResource",
            "GetResourceRequestStatus"
        ]
    );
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
        let (provider, service) = role_provider_with_script([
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
            token = resend_after_failure(
                seam,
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
    poll_refused_with_identifier_and_not_found_is_no_resource,
    resume_refused_with_identifier_and_not_found_is_no_resource,
    refused_with_identifier_and_not_found
);
both_seams!(
    poll_refused_without_identifier_recovers_found_w2,
    resume_refused_without_identifier_recovers_found_w2,
    refused_without_identifier
);
both_seams!(
    poll_uncertain_with_identifier_retains_observation,
    resume_uncertain_with_identifier_retains_observation,
    uncertain_with_identifier
);
both_seams!(
    poll_uncertain_without_identifier_non_retryable_recovers_found_w2,
    resume_uncertain_without_identifier_non_retryable_recovers_found_w2,
    uncertain_without_identifier_non_retryable
);
both_seams!(
    poll_uncertain_without_identifier_retries_with_budget,
    resume_uncertain_without_identifier_retries_with_budget,
    uncertain_without_identifier_retries_with_budget
);
both_seams!(
    poll_uncertain_without_identifier_exhausted_is_no_resource,
    resume_uncertain_without_identifier_exhausted_is_no_resource,
    uncertain_without_identifier_exhausted
);
both_seams!(
    poll_cancel_complete_without_identifier_recovers_found_w2,
    resume_cancel_complete_without_identifier_recovers_found_w2,
    cancel_complete_without_identifier
);
both_seams!(
    poll_already_exists_after_resend_with_identifier_is_no_resource,
    resume_already_exists_after_resend_with_identifier_is_no_resource,
    already_exists_after_resend_with_identifier
);
both_seams!(
    poll_already_exists_after_resend_discards_original_w2,
    resume_already_exists_after_resend_discards_original_w2,
    already_exists_after_resend_discards_original_w2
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

    fn pre_read(self) -> bool {
        matches!(self, Self::Role | Self::RolePolicy)
    }

    fn w1(self) -> bool {
        matches!(self, Self::Vpc | Self::GeneratedRoleName)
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

fn assert_verdict(result: &StepResult, records: bool, read: ReadResult, identifier: &str) {
    if records {
        let Err(TestCreateVerdict::IdentifierReported {
            identifier: actual,
            observation,
            error,
        }) = result
        else {
            panic!("expected recorded failure: {result:?}");
        };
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
    } else {
        assert!(
            matches!(
                result,
                Err(TestCreateVerdict::NotCreated(_) | TestCreateVerdict::NoResource(_))
            ),
            "{result:?}"
        );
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
            assert!(!error.is_transient(), "{error}");
            assert_eq!(error.retryability(), Retryability::Unclassified);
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
        for pre_read in [ReadResult::NotFound, ReadResult::Found, ReadResult::Error] {
            for source in IDENTIFIER_SOURCES {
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
                        let mut reads = vec![];
                        if fixture.pre_read() {
                            reads.push(fixture.read(pre_read));
                        }
                        reads.push(fixture.read(read));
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
                            ("GetResource", reads),
                        ])
                        .await;
                        let token = start_create(&provider, &resource).await;
                        let result = seam.step(&provider, &resource, token).await;
                        let evidence = fixture.w1()
                            || (fixture.pre_read() && matches!(pre_read, ReadResult::NotFound));
                        let records = class != 'A'
                            && evidence
                            && (class == 'C' || !matches!(read, ReadResult::NotFound));
                        assert_verdict(&result, records, read, identifier);
                        if !records {
                            assert_no_resource_source(&result, source);
                        }
                        let error = terminal_error(&result);
                        assert_eq!(
                            error
                                .clone()
                                .into_host_for_test()
                                .detail()
                                .code()
                                .map(|v| v.to_string()),
                            code.map(str::to_string),
                            "{fixture:?}/{source:?}/{status}/{code:?}/{read:?}"
                        );
                        assert!(
                            error
                                .clone()
                                .into_host_for_test()
                                .to_string()
                                .contains(&format!(
                                    "Cloud Control create ended with {status}: {TERMINAL_MESSAGE}"
                                ))
                        );
                        if class == 'A' {
                            assert_already_exists(error, identifier);
                        } else if !evidence {
                            assert_unowned_read_failure(error, identifier, read);
                        }
                        assert_eq!(service.calls("CreateResource"), 1);
                        assert_eq!(
                            service.calls("GetResource"),
                            usize::from(fixture.pre_read()) + usize::from(class != 'A'),
                            "{fixture:?}/{source:?}/{status}/{code:?}"
                        );
                        if fixture.pre_read() {
                            assert_eq!(&service.actions()[..2], ["GetResource", "CreateResource"]);
                            let body: JsonValue =
                                serde_json::from_str(&service.bodies("GetResource")[0]).unwrap();
                            assert_eq!(body["Identifier"], identifier);
                        } else {
                            assert_eq!(service.actions()[0], "CreateResource");
                        }
                    }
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
        for pre_read in [ReadResult::Found, ReadResult::Error] {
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
                (
                    "GetResource",
                    vec![pre_read.reply(), ReadResult::Found.reply()],
                ),
            ])
            .await;
            let token = start_create(&provider, &resource).await;
            let result = seam.step(&provider, &resource, token).await;
            assert_no_resource_source(&result, source);
            let error = terminal_error(&result);
            assert_conflict(error, ROLE_NAME);
            let error = error.clone().into_host_for_test();
            assert!(!error.is_transient(), "{error}");
            assert_eq!(error.retryability(), Retryability::Unclassified);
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
            assert_eq!(service.calls("GetResource"), 2);
        }
    }
}

both_seams!(
    poll_unowned_throttled_create_is_not_retryable,
    resume_unowned_throttled_create_is_not_retryable,
    unowned_throttled_create_preserves_remediation_without_host_retry
);

#[tokio::test(start_paused = true)]
async fn w2_survives_restart_and_legacy_tokens_have_no_witness() {
    let resource = role_resource().await;
    let (provider, service) = provider_with_script([
        ("GetResource", vec![not_found()]),
        (
            "CreateResource",
            vec![mutation_reply_without_identifier("restart")],
        ),
    ])
    .await;
    let token = start_create(&provider, &resource).await;
    assert_eq!(service.actions(), ["GetResource", "CreateResource"]);
    let saved = serde_json::to_value(token).unwrap();
    assert_eq!(saved["read_absent"]["identifier"], ROLE_NAME);
    for legacy in [false, true] {
        let mut json = saved.clone();
        if legacy {
            json.as_object_mut().unwrap().remove("read_absent");
        }
        let token: CcCreateToken = serde_json::from_value(json).unwrap();
        let (provider, service) = provider_with_script([
            (
                "GetResourceRequestStatus",
                vec![status_reply_with_error_code(
                    "FAILED",
                    Some(ROLE_NAME),
                    Some("NotStabilized"),
                    Some(TERMINAL_MESSAGE),
                )],
            ),
            ("GetResource", vec![ReadResult::Found.reply()]),
        ])
        .await;
        let result = Seam::Resume.step(&provider, &resource, token).await;
        assert_verdict(&result, !legacy, ReadResult::Found, ROLE_NAME);
        if legacy {
            assert_conflict(terminal_error(&result), ROLE_NAME);
        }
        assert_eq!(
            service.actions(),
            ["GetResourceRequestStatus", "GetResource"]
        );
    }
}

async fn mismatched_w2_identifier(seam: Seam) {
    let resource = role_resource().await;
    for source in IDENTIFIER_SOURCES {
        let (provider, service) = provider_with_script([
            (
                "CreateResource",
                vec![match source {
                    IdentifierSource::FailedEvent => mutation_reply_without_identifier("mismatch"),
                    IdentifierSource::EarlierProgress => mutation_reply("mismatch", "another-role"),
                }],
            ),
            (
                "GetResource",
                vec![
                    not_found(),
                    get_resource_reply(
                        ROLE_TYPE,
                        "another-role",
                        json!({"RoleName": "another-role", "Arn": "arn:aws:iam::123456789012:role/another-role"}),
                    ),
                ],
            ),
            (
                "GetResourceRequestStatus",
                vec![status_reply_with_error_code(
                    "FAILED",
                    matches!(source, IdentifierSource::FailedEvent).then_some("another-role"),
                    Some("NotStabilized"),
                    Some(TERMINAL_MESSAGE),
                )],
            ),
        ])
        .await;
        let token = start_create(&provider, &resource).await;
        let result = seam.step(&provider, &resource, token).await;
        assert_verdict(&result, false, ReadResult::Found, "another-role");
        assert_conflict(terminal_error(&result), "another-role");
        assert_eq!(service.calls("GetResource"), 2);
    }
}
both_seams!(
    poll_mismatched_w2_identifier,
    resume_mismatched_w2_identifier,
    mismatched_w2_identifier
);

async fn expired_token_ownership_table(seam: Seam) {
    for fixture in [
        Fixture::Vpc,
        Fixture::Role,
        Fixture::RolePolicy,
        Fixture::Topic,
    ] {
        let resource = fixture.resource().await;
        for pre in [ReadResult::NotFound, ReadResult::Found, ReadResult::Error] {
            for read in [ReadResult::Found, ReadResult::NotFound, ReadResult::Error] {
                let mut reads = vec![];
                if fixture.pre_read() {
                    reads.push(fixture.read(pre));
                }
                reads.push(fixture.read(read));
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
                    ("GetResource", reads),
                ])
                .await;
                let token = start_create(&provider, &resource).await;
                let result = seam.step(&provider, &resource, token).await;
                let evidence =
                    fixture.w1() || (fixture.pre_read() && matches!(pre, ReadResult::NotFound));
                match read {
                    ReadResult::Error => {
                        expect_create_pending(result.expect("read error remains pending"));
                    }
                    ReadResult::NotFound => {
                        assert_verdict(&result, false, read, fixture.identifier())
                    }
                    ReadResult::Found if !evidence => {
                        assert_verdict(&result, false, read, fixture.identifier());
                        let text = terminal_error(&result)
                            .clone()
                            .into_host_for_test()
                            .to_string();
                        assert!(
                            text.contains("not recorded in state")
                                && text.contains(fixture.identifier()),
                            "{text}"
                        );
                    }
                    ReadResult::Found => assert!(
                        matches!(
                            result,
                            Ok(TestCreateStep::Succeeded { .. } | TestCreateStep::Completed { .. })
                        ),
                        "{result:?}"
                    ),
                }
                assert_eq!(
                    service.calls("GetResource"),
                    usize::from(fixture.pre_read()) + 1
                );
            }
        }
    }
}
both_seams!(
    poll_expired_token_ownership_table,
    resume_expired_token_ownership_table,
    expired_token_ownership_table
);

async fn fresh_token_gets_its_own_pre_read_and_never_inherits_w2(seam: Seam) {
    let resource = role_resource().await;
    for (first, second, code, stop_before_send, records) in [
        (
            ReadResult::NotFound,
            ReadResult::NotFound,
            "NotStabilized",
            false,
            true,
        ),
        (
            ReadResult::NotFound,
            ReadResult::Found,
            "NotStabilized",
            true,
            true,
        ),
        (
            ReadResult::Found,
            ReadResult::Found,
            "AlreadyExists",
            false,
            false,
        ),
        (
            ReadResult::NotFound,
            ReadResult::Error,
            "NotStabilized",
            false,
            false,
        ),
        (
            ReadResult::Found,
            ReadResult::NotFound,
            "NotStabilized",
            false,
            true,
        ),
        (
            ReadResult::Error,
            ReadResult::Found,
            "AlreadyExists",
            false,
            false,
        ),
    ] {
        let (provider, service) = provider_with_script([
            (
                "CreateResource",
                vec![
                    mutation_reply_without_identifier("first"),
                    mutation_reply_without_identifier("second"),
                ],
            ),
            (
                "GetResourceRequestStatus",
                vec![
                    status_reply_with_error_code(
                        "FAILED",
                        None,
                        Some("Throttling"),
                        Some(RETRYABLE_MESSAGE),
                    ),
                    status_reply_with_error_code(
                        "FAILED",
                        Some(ROLE_NAME),
                        Some(code),
                        Some(TERMINAL_MESSAGE),
                    ),
                ],
            ),
            (
                "GetResource",
                vec![first.reply(), second.reply(), ReadResult::Found.reply()],
            ),
        ])
        .await;
        let token = start_create(&provider, &resource).await;
        let first_json = serde_json::to_value(&token).unwrap();
        let (scheduled, _) =
            expect_create_pending(seam.step(&provider, &resource, token).await.unwrap());
        assert_eq!(service.calls("CreateResource"), 1);
        assert_eq!(service.calls("GetResource"), 1);
        let saved = serde_json::to_value(&scheduled).unwrap();
        assert!(saved.get("read_absent").is_none());
        assert_eq!(
            saved.get("prior_send").is_some(),
            first == ReadResult::NotFound
        );
        assert_ne!(saved["client_token"], first_json["sent_client_token"]);
        // Persisting a never-sent retry cannot persist usable W2. On a later
        // apply, only the fresh pre-read immediately below can mint its W2.
        let scheduled: CcCreateToken = serde_json::from_value(saved).unwrap();
        let result = seam.step(&provider, &resource, scheduled).await;
        if stop_before_send {
            assert_verdict(&result, true, ReadResult::Found, ROLE_NAME);
            let error = terminal_error(&result).clone().into_host_for_test();
            let text = error.to_string();
            for phrase in [
                "earlier attempt of this create failed",
                "resource now exists",
                "absent before that attempt",
                RETRYABLE_MESSAGE,
            ] {
                assert!(text.contains(phrase), "{text}");
            }
            assert!(!error.is_transient());
            assert_eq!(service.calls("CreateResource"), 1);
            assert_eq!(service.calls("GetResource"), 2);
            assert_eq!(service.calls("GetResourceRequestStatus"), 1);
            assert_eq!(
                service.actions(),
                [
                    "GetResource",
                    "CreateResource",
                    "GetResourceRequestStatus",
                    "GetResource"
                ]
            );
            continue;
        }
        let (accepted, _) = expect_create_pending(result.unwrap());
        assert_eq!(service.calls("CreateResource"), 2);
        assert_eq!(service.calls("GetResource"), 2);
        let client_tokens = request_client_tokens(&service, "CreateResource");
        assert_ne!(client_tokens[0], client_tokens[1]);
        let sent = serde_json::to_value(&accepted).unwrap();
        if second == ReadResult::NotFound {
            assert_eq!(sent["read_absent"]["identifier"], ROLE_NAME);
            assert_eq!(sent["read_absent"]["client_token"], client_tokens[1]);
            assert_eq!(sent["sent_client_token"], client_tokens[1]);
        } else {
            assert!(sent.get("read_absent").is_none());
        }
        assert!(sent.get("prior_send").is_none());
        let result = seam.step(&provider, &resource, accepted).await;
        assert_verdict(&result, records, ReadResult::Found, ROLE_NAME);
        let error = terminal_error(&result).clone().into_host_for_test();
        assert!(error.to_string().contains(TERMINAL_MESSAGE));
        assert_eq!(error.detail().code().unwrap().to_string(), code);
        if !records && code != "AlreadyExists" {
            assert_conflict(terminal_error(&result), ROLE_NAME);
            assert!(!error.is_transient());
        }
        assert_eq!(service.calls("CreateResource"), 2);
        assert_eq!(
            service.calls("GetResource"),
            if code == "AlreadyExists" { 2 } else { 3 }
        );
        assert_eq!(service.calls("GetResourceRequestStatus"), 2);
        assert_eq!(
            &service.actions()[..5],
            [
                "GetResource",
                "CreateResource",
                "GetResourceRequestStatus",
                "GetResource",
                "CreateResource"
            ]
        );
    }
}
both_seams!(
    poll_fresh_token_gets_its_own_w2,
    resume_fresh_token_gets_its_own_w2,
    fresh_token_gets_its_own_pre_read_and_never_inherits_w2
);

async fn retry_pre_read_errors_discard_prior_w2_for_the_new_send(seam: Seam) {
    let resource = role_resource().await;
    for pre in [
        throttled(),
        Reply::Json(json!({})),
        Reply::Json(json!({"ResourceDescription": {"Properties": "invalid-json"}})),
        Reply::Json(json!({"ResourceDescription": {"Properties": "[]"}})),
    ] {
        let (provider, service) = provider_with_script([
            (
                "CreateResource",
                vec![
                    mutation_reply_without_identifier("first"),
                    mutation_reply_without_identifier("second"),
                ],
            ),
            (
                "GetResource",
                vec![not_found(), pre, ReadResult::Found.reply()],
            ),
            (
                "GetResourceRequestStatus",
                vec![
                    status_reply_with_error_code(
                        "FAILED",
                        None,
                        Some("Throttling"),
                        Some(RETRYABLE_MESSAGE),
                    ),
                    status_reply_with_error_code(
                        "FAILED",
                        Some(ROLE_NAME),
                        Some("NotStabilized"),
                        Some(TERMINAL_MESSAGE),
                    ),
                ],
            ),
        ])
        .await;
        let token = start_create(&provider, &resource).await;
        let (scheduled, _) =
            expect_create_pending(seam.step(&provider, &resource, token).await.unwrap());
        let scheduled = serde_json::from_value(serde_json::to_value(scheduled).unwrap()).unwrap();
        let (accepted, _) =
            expect_create_pending(seam.step(&provider, &resource, scheduled).await.unwrap());
        assert!(
            serde_json::to_value(&accepted)
                .unwrap()
                .get("read_absent")
                .is_none()
        );
        let result = seam.step(&provider, &resource, accepted).await;
        assert_verdict(&result, false, ReadResult::Found, ROLE_NAME);
        assert_conflict(terminal_error(&result), ROLE_NAME);
        assert!(
            terminal_error(&result)
                .clone()
                .into_host_for_test()
                .to_string()
                .contains(TERMINAL_MESSAGE)
        );
        assert_eq!(service.calls("CreateResource"), 2);
        assert_eq!(
            service.calls("GetResource"),
            3,
            "each pre-read is exactly one SDK send"
        );
        assert_eq!(service.calls("GetResourceRequestStatus"), 2);
    }
}
both_seams!(
    poll_retry_pre_read_error_drops_prior_w2,
    resume_retry_pre_read_error_drops_prior_w2,
    retry_pre_read_errors_discard_prior_w2_for_the_new_send
);

async fn serialized_cross_token_witness_is_not_ownership_evidence(seam: Seam) {
    let resource = role_resource().await;
    let (provider, service) = provider_with_script([
        (
            "CreateResource",
            vec![mutation_reply_without_identifier("cross-token")],
        ),
        ("GetResource", vec![not_found(), ReadResult::Found.reply()]),
        (
            "GetResourceRequestStatus",
            vec![status_reply_with_error_code(
                "FAILED",
                Some(ROLE_NAME),
                Some("NotStabilized"),
                Some(TERMINAL_MESSAGE),
            )],
        ),
    ])
    .await;
    let token = start_create(&provider, &resource).await;
    let mut json = serde_json::to_value(token).unwrap();
    // Fields and constructors are private, so Rust callers cannot attach one
    // token's witness to another. Deliberately forge that pairing at the only
    // remaining boundary: token deserialization. The token check rejects it.
    json["sent_client_token"] = json!("another-client-token");
    let token = serde_json::from_value(json).unwrap();
    let result = seam.step(&provider, &resource, token).await;
    assert_verdict(&result, false, ReadResult::Found, ROLE_NAME);
    assert_conflict(terminal_error(&result), ROLE_NAME);
    assert!(
        terminal_error(&result)
            .clone()
            .into_host_for_test()
            .to_string()
            .contains(TERMINAL_MESSAGE)
    );
    assert_eq!(service.calls("CreateResource"), 1);
    assert_eq!(service.calls("GetResource"), 2);
    assert_eq!(service.calls("GetResourceRequestStatus"), 1);
}
both_seams!(
    poll_rejects_cross_token_witness,
    resume_rejects_cross_token_witness,
    serialized_cross_token_witness_is_not_ownership_evidence
);

async fn terminal_without_identifier_recovers_only_found_w2_resources(seam: Seam) {
    let resource = role_resource().await;
    for (status, code) in [
        ("FAILED", "NotStabilized"),
        ("CANCEL_COMPLETE", "NotStabilized"),
        ("FAILED", "AlreadyExists"),
        ("CANCEL_COMPLETE", "AlreadyExists"),
    ] {
        for witnessed in [false, true] {
            for read in [ReadResult::Found, ReadResult::NotFound, ReadResult::Error] {
                for (attempt, message) in [(0, TERMINAL_MESSAGE), (12, RETRYABLE_MESSAGE)] {
                    let (provider, service) = provider_with_script([
                        (
                            "CreateResource",
                            vec![mutation_reply_without_identifier("missing-id")],
                        ),
                        (
                            "GetResource",
                            vec![
                                if witnessed {
                                    not_found()
                                } else {
                                    ReadResult::Found.reply()
                                },
                                read.reply(),
                            ],
                        ),
                        (
                            "GetResourceRequestStatus",
                            vec![status_reply_with_error_code(
                                status,
                                None,
                                Some(code),
                                Some(message),
                            )],
                        ),
                    ])
                    .await;
                    let token = start_create(&provider, &resource).await;
                    let mut json = serde_json::to_value(token).unwrap();
                    json["attempt"] = json!(attempt);
                    let result = seam
                        .step(&provider, &resource, serde_json::from_value(json).unwrap())
                        .await;
                    let recover = witnessed && code != "AlreadyExists";
                    assert_verdict(
                        &result,
                        recover && read == ReadResult::Found,
                        read,
                        ROLE_NAME,
                    );
                    let error = terminal_error(&result).clone().into_host_for_test();
                    assert!(error.to_string().contains(message));
                    assert_eq!(error.detail().code().unwrap().to_string(), code);
                    if code == "AlreadyExists" && witnessed {
                        assert_already_exists(terminal_error(&result), ROLE_NAME);
                    }
                    assert_eq!(service.calls("CreateResource"), 1);
                    assert_eq!(service.calls("GetResource"), 1 + usize::from(recover));
                    assert_eq!(service.calls("GetResourceRequestStatus"), 1);
                }
            }
        }
    }
}
both_seams!(
    poll_missing_identifier_uses_only_its_own_w2,
    resume_missing_identifier_uses_only_its_own_w2,
    terminal_without_identifier_recovers_only_found_w2_resources
);

async fn missing_identifier_recovery_read_is_one_send_on_errors(seam: Seam) {
    let resource = role_resource().await;
    for read in [
        throttled(),
        Reply::Json(json!({})),
        Reply::Json(json!({
            "ResourceDescription": {"Properties": "invalid-json"},
        })),
    ] {
        let (provider, service) = provider_with_script([
            (
                "CreateResource",
                vec![mutation_reply_without_identifier("failed-without-id")],
            ),
            ("GetResource", vec![not_found(), read]),
            (
                "GetResourceRequestStatus",
                vec![status_reply_with_error_code(
                    "FAILED",
                    None,
                    Some("NotStabilized"),
                    Some(TERMINAL_MESSAGE),
                )],
            ),
        ])
        .await;
        let token = start_create(&provider, &resource).await;
        let result = seam.step(&provider, &resource, token).await;
        assert_verdict(&result, false, ReadResult::Error, ROLE_NAME);
        assert!(
            terminal_error(&result)
                .clone()
                .into_host_for_test()
                .to_string()
                .contains(TERMINAL_MESSAGE)
        );
        assert_eq!(service.calls("CreateResource"), 1);
        assert_eq!(service.calls("GetResource"), 2);
        assert_eq!(service.calls("GetResourceRequestStatus"), 1);
    }
}
both_seams!(
    poll_missing_identifier_recovery_read_is_one_send,
    resume_missing_identifier_recovery_read_is_one_send,
    missing_identifier_recovery_read_is_one_send_on_errors
);

#[tokio::test(start_paused = true)]
async fn issued_send_failure_requires_ownership_evidence() {
    for fixture in [Fixture::Vpc, Fixture::Role, Fixture::Topic] {
        let resource = fixture.resource().await;
        for witnessed in [false, true] {
            for read in [ReadResult::Found, ReadResult::NotFound, ReadResult::Error] {
                let (provider, service) = provider_with_script([
                    ("CreateResource", vec![invalid_request()]),
                    ("GetResource", {
                        let mut reads = vec![];
                        if fixture.pre_read() {
                            reads.push(fixture.read(if witnessed {
                                ReadResult::NotFound
                            } else {
                                ReadResult::Found
                            }));
                        }
                        reads.push(fixture.read(read));
                        reads
                    }),
                ])
                .await;
                let json =
                    json!({"phase":"not_issued", "attempt":1, "client_token":TEST_CLIENT_TOKEN});
                let result = provider
                    .poll_create_step(
                        resource.as_resource(),
                        CcCreatePoll::<TestCreateAttempt, TestIssuedCreate>::Issued(
                            TestIssuedCreate {
                                identifier: common::applied_identifier(fixture.identifier()),
                            },
                            create_token(json),
                        ),
                        PollRequest {
                            finality: PollFinality::Continue,
                        },
                    )
                    .await;
                assert_verdict(
                    &result,
                    fixture.w1() || (fixture.pre_read() && witnessed),
                    read,
                    fixture.identifier(),
                );
                if !fixture.w1() && !(fixture.pre_read() && witnessed) {
                    assert_unowned_read_failure(
                        terminal_error(&result),
                        fixture.identifier(),
                        read,
                    );
                }
                assert_eq!(service.calls("CreateResource"), 1);
                assert_eq!(
                    service.calls("GetResource"),
                    usize::from(fixture.pre_read()) + 1
                );
            }
        }
    }
}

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
    assert_verdict(&result, false, ReadResult::NotFound, ROLE_NAME);
    assert_eq!(
        service.actions(),
        [
            "GetResource",
            "CreateResource",
            "CreateResource",
            "CreateResource",
            "GetResource",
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

async fn unconfirmed_create_retains_w2_across_restart(seam: Seam) {
    let resource = role_resource().await;
    let (provider, service) = provider_with_script([
        ("GetResource", vec![not_found()]),
        (
            "CreateResource",
            vec![mutation_reply_without_request_token(None)],
        ),
    ])
    .await;
    let token = start_create(&provider, &resource).await;
    assert!(matches!(
        &token,
        CcCreateToken::Operation(CcCreateOperation::Unconfirmed(_))
    ));
    assert_eq!(service.actions(), ["GetResource", "CreateResource"]);
    assert_eq!(service.calls("CreateResource"), 1);
    assert_eq!(service.calls("GetResource"), 1);
    let first_client_token = request_client_tokens(&service, "CreateResource")[0].clone();
    let saved = serde_json::to_value(token).unwrap();
    assert_eq!(saved["read_absent"]["client_token"], first_client_token);
    let token = serde_json::from_value(saved).unwrap();
    let (provider, service) = provider_with_script([
        (
            "CreateResource",
            vec![mutation_reply("accepted", ROLE_NAME)],
        ),
        ("GetResource", vec![ReadResult::Found.reply()]),
        (
            "GetResourceRequestStatus",
            vec![status_reply_with_error_code(
                "FAILED",
                None,
                Some("NotStabilized"),
                Some(TERMINAL_MESSAGE),
            )],
        ),
    ])
    .await;
    let (accepted, _) =
        expect_create_pending(seam.step(&provider, &resource, token).await.unwrap());
    let saved = serde_json::to_value(&accepted).unwrap();
    assert_eq!(saved["read_absent"]["client_token"], first_client_token);
    assert_eq!(saved["sent_client_token"], first_client_token);
    assert_eq!(
        request_client_tokens(&service, "CreateResource"),
        [first_client_token]
    );
    assert_eq!(
        service.calls("GetResource"),
        0,
        "same-token resend has no pre-read"
    );
    let result = seam.step(&provider, &resource, accepted).await;
    assert_verdict(&result, true, ReadResult::Found, ROLE_NAME);
    assert!(
        terminal_error(&result)
            .clone()
            .into_host_for_test()
            .to_string()
            .contains(TERMINAL_MESSAGE)
    );
    assert_eq!(service.calls("CreateResource"), 1);
    assert_eq!(service.calls("GetResource"), 1);
    assert_eq!(
        service.actions(),
        ["CreateResource", "GetResourceRequestStatus", "GetResource"]
    );
}
both_seams!(
    poll_unconfirmed_restart_preserves_w2,
    resume_unconfirmed_restart_preserves_w2,
    unconfirmed_create_retains_w2_across_restart
);

async fn only_explicit_absence_mints_w2_and_pre_read_is_one_send(seam: Seam) {
    let resource = role_resource().await;
    for pre in [
        Reply::Json(json!({})),
        throttled(),
        Reply::Error {
            status: 400,
            code: "HandlerNotFoundException",
            message: "handler unavailable",
        },
    ] {
        let (provider, service) = provider_with_script([
            ("GetResource", vec![pre, ReadResult::Found.reply()]),
            (
                "CreateResource",
                vec![mutation_reply_without_identifier("single-pre-read")],
            ),
            (
                "GetResourceRequestStatus",
                vec![status_reply_with_error_code(
                    "FAILED",
                    Some(ROLE_NAME),
                    Some("NotStabilized"),
                    Some(TERMINAL_MESSAGE),
                )],
            ),
        ])
        .await;
        let token = start_create(&provider, &resource).await;
        let result = seam.step(&provider, &resource, token).await;
        assert_verdict(&result, false, ReadResult::Found, ROLE_NAME);
        assert_conflict(terminal_error(&result), ROLE_NAME);
        assert_eq!(
            service.actions(),
            [
                "GetResource",
                "CreateResource",
                "GetResourceRequestStatus",
                "GetResource"
            ]
        );
    }
}
both_seams!(
    poll_pre_read_requires_explicit_absence_and_one_send,
    resume_pre_read_requires_explicit_absence_and_one_send,
    only_explicit_absence_mints_w2_and_pre_read_is_one_send
);

async fn already_exists_after_resend_ownership_table(seam: Seam) {
    for fixture in [Fixture::Vpc, Fixture::Role, Fixture::Topic] {
        let resource = fixture.resource().await;
        for pre in [ReadResult::NotFound, ReadResult::Found, ReadResult::Error] {
            for source in IDENTIFIER_SOURCES {
                for read in [ReadResult::Found, ReadResult::NotFound, ReadResult::Error] {
                    let mut reads = vec![];
                    if fixture.pre_read() {
                        reads.push(fixture.read(pre));
                        reads.push(fixture.read(ReadResult::NotFound));
                    }
                    reads.push(fixture.read(read));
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
                                matches!(source, IdentifierSource::FailedEvent)
                                    .then_some(identifier),
                            ),
                        ),
                        ("GetResource", reads),
                    ])
                    .await;
                    let token = start_create(&provider, &resource).await;
                    let (scheduled, _) = expect_create_pending(
                        seam.step(&provider, &resource, token).await.unwrap(),
                    );
                    let (accepted, _) = expect_create_pending(
                        seam.step(&provider, &resource, scheduled).await.unwrap(),
                    );
                    let result = seam.step(&provider, &resource, accepted).await;
                    assert_verdict(&result, false, read, identifier);
                    assert_no_resource_source(&result, source);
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
                    assert_eq!(
                        service.calls("GetResource"),
                        2 * usize::from(fixture.pre_read())
                    );
                }
            }
        }
    }
}
both_seams!(
    poll_already_exists_after_resend_table,
    resume_already_exists_after_resend_table,
    already_exists_after_resend_ownership_table
);
