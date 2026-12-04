//! listener schema definition for AWS Cloud Control
//!
//! Auto-generated from CloudFormation schema: AWS::ElasticLoadBalancingV2::Listener
//!
//! DO NOT EDIT MANUALLY - regenerate with carina-codegen

use crate::schemas::config::AwsccSchemaConfig;
use carina_core::schema::{
    AttributeSchema, AttributeType, FieldGroup, ResourceSchema, StructField,
};

const VALID_ACTION_TYPE: &[&str] = &[
    "forward",
    "authenticate-oidc",
    "authenticate-cognito",
    "redirect",
    "fixed-response",
    "jwt-validation",
];

const VALID_ALPN_POLICY: &[&str] = &[
    "HTTP1Only",
    "HTTP2Only",
    "HTTP2Optional",
    "HTTP2Preferred",
    "None",
];

const VALID_AUTHENTICATE_COGNITO_CONFIG_ON_UNAUTHENTICATED_REQUEST: &[&str] =
    &["deny", "allow", "authenticate"];

const VALID_AUTHENTICATE_OIDC_CONFIG_ON_UNAUTHENTICATED_REQUEST: &[&str] =
    &["deny", "allow", "authenticate"];

const VALID_FIXED_RESPONSE_CONFIG_CONTENT_TYPE: &[&str] = &[
    "text/plain",
    "text/css",
    "text/html",
    "application/javascript",
    "application/json",
];

const VALID_JWT_VALIDATION_ACTION_ADDITIONAL_CLAIM_FORMAT: &[&str] =
    &["single-string", "string-array", "space-separated-values"];

const VALID_MUTUAL_AUTHENTICATION_ADVERTISE_TRUST_STORE_CA_NAMES: &[&str] = &["on", "off"];

const VALID_MUTUAL_AUTHENTICATION_MODE: &[&str] = &["off", "passthrough", "verify"];

const VALID_PROTOCOL: &[&str] = &[
    "HTTP", "HTTPS", "TCP", "TLS", "UDP", "TCP_UDP", "QUIC", "TCP_QUIC",
];

const VALID_REDIRECT_CONFIG_STATUS_CODE: &[&str] = &["HTTP_301", "HTTP_302"];

/// Returns the schema config for elasticloadbalancingv2_listener (AWS::ElasticLoadBalancingV2::Listener)
#[rustfmt::skip]
pub fn elasticloadbalancingv2_listener_config() -> AwsccSchemaConfig {
    let mut schema = ResourceSchema::new("elasticloadbalancingv2.Listener")
        .with_description("Specifies a listener for an Application Load Balancer, Network Load Balancer, or Gateway Load Balancer.");
    #[inline(never)]
    fn build_alpn_policy_attribute() -> AttributeSchema {
        AttributeSchema::optional("alpn_policy", AttributeType::refined_list(AttributeType::enum_(crate::schemas::namespace::awscc_identity("AlpnPolicy", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["HTTP1Only".to_string(), "HTTP2Only".to_string(), "HTTP2Optional".to_string(), "HTTP2Preferred".to_string(), "None".to_string()]), vec![("HTTP1Only".to_string(), "http1_only".to_string()), ("HTTP2Only".to_string(), "http2_only".to_string()), ("HTTP2Optional".to_string(), "http2_optional".to_string()), ("HTTP2Preferred".to_string(), "http2_preferred".to_string()), ("None".to_string(), "none".to_string())], None, None), true, Some((None, Some(1))), carina_core::schema::ListElements::AllowDuplicates))
                .with_description("[TLS listener] The name of the Application-Layer Protocol Negotiation (ALPN) policy.")
                .with_provider_name("AlpnPolicy")
            .build()
    }
    schema = schema.attribute(build_alpn_policy_attribute());
    #[inline(never)]
    fn build_certificates_attribute() -> AttributeSchema {
        AttributeSchema::optional("certificates", AttributeType::refined_list(AttributeType::struct_("Certificate".to_string(), vec![StructField::optional("certificate_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The Amazon Resource Name (ARN) of the certificate.").with_provider_name("CertificateArn").build()]), true, Some((None, Some(1))), carina_core::schema::ListElements::Unique))
                .with_description("The default SSL server certificate for a secure listener. You must provide exactly one certificate if the listener protocol is HTTPS or TLS. For an HTTPS listener, update requires some interruptions. For a TLS listener, update requires no interruption. To create a certificate list for a secure listener, use [AWS::ElasticLoadBalancingV2::ListenerCertificate](https://docs.aws.amazon.com/AWSCloudFormation/latest/UserGuide/aws-resource-elasticloadbalancingv2-listenercertificate.html).")
                .with_provider_name("Certificates")
                .with_block_name("certificate")
            .build()
    }
    schema = schema.attribute(build_certificates_attribute());
    #[inline(never)]
    fn build_default_actions_attribute() -> AttributeSchema {
        AttributeSchema::required("default_actions", AttributeType::refined_list(AttributeType::struct_("Action".to_string(), vec![StructField::optional("authenticate_cognito_config", AttributeType::struct_("AuthenticateCognitoConfig".to_string(), vec![StructField::optional("authentication_request_extra_params", AttributeType::map(AttributeType::string())).with_description("The query parameters (up to 10) to include in the redirect request to the authorization endpoint.").with_provider_name("AuthenticationRequestExtraParams").build(),
                    StructField::optional("on_unauthenticated_request", AttributeType::enum_(crate::schemas::namespace::awscc_identity("OnUnauthenticatedRequest", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.Action.AuthenticateCognitoConfig").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["deny".to_string(), "allow".to_string(), "authenticate".to_string()]), vec![("deny".to_string(), "deny".to_string()), ("allow".to_string(), "allow".to_string()), ("authenticate".to_string(), "authenticate".to_string())], None, None)).with_description("The behavior if the user is not authenticated. The following are possible values: + deny```` - Return an HTTP 401 Unauthorized error. + allow```` - Allow the request to be forwarded to the target. + authenticate```` - Redirect the request to the IdP authorization endpoint. This is the default value.").with_provider_name("OnUnauthenticatedRequest").build(),
                    StructField::optional("scope", AttributeType::string()).with_description("The set of user claims to be requested from the IdP. The default is ``openid``. To verify which scope values your IdP supports and how to separate multiple values, see the documentation for your IdP.").with_provider_name("Scope").build(),
                    StructField::optional("session_cookie_name", AttributeType::string()).with_description("The name of the cookie used to maintain session information. The default is AWSELBAuthSessionCookie.").with_provider_name("SessionCookieName").build(),
                    StructField::optional("session_timeout", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[1-9][0-9]*\\z", carina_core::schema::PatternMatch::Full)), None, None)).with_description("The maximum duration of the authentication session, in seconds. The default is 604800 seconds (7 days).").with_provider_name("SessionTimeout").build(),
                    StructField::required("user_pool_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The Amazon Resource Name (ARN) of the Amazon Cognito user pool.").with_provider_name("UserPoolArn").build(),
                    StructField::required("user_pool_client_id", AttributeType::string()).with_description("The ID of the Amazon Cognito user pool client.").with_provider_name("UserPoolClientId").build(),
                    StructField::required("user_pool_domain", AttributeType::string()).with_description("The domain prefix or fully-qualified domain name of the Amazon Cognito user pool.").with_provider_name("UserPoolDomain").build()])).with_description("[HTTPS listeners] Information for using Amazon Cognito to authenticate users. Specify only when ``Type`` is ``authenticate-cognito``.").with_provider_name("AuthenticateCognitoConfig").build(),
                    StructField::optional("authenticate_oidc_config", AttributeType::struct_with_field_groups("AuthenticateOidcConfig".to_string(), vec![StructField::optional("authentication_request_extra_params", AttributeType::map(AttributeType::string())).with_description("The query parameters (up to 10) to include in the redirect request to the authorization endpoint.").with_provider_name("AuthenticationRequestExtraParams").build(),
                    StructField::required("authorization_endpoint", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::HttpsUrl.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The authorization endpoint of the IdP. This must be a full URL, including the HTTPS protocol, the domain, and the path.").with_provider_name("AuthorizationEndpoint").build(),
                    StructField::required("client_id", AttributeType::string()).with_description("The OAuth 2.0 client identifier.").with_provider_name("ClientId").build(),
                    StructField::optional("client_secret", AttributeType::string()).write_only().with_description("The OAuth 2.0 client secret. This parameter is required if you are creating a rule. If you are modifying a rule, you can omit this parameter if you set ``UseExistingClientSecret`` to true.").with_provider_name("ClientSecret").build(),
                    StructField::required("issuer", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::HttpsUrl.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The OIDC issuer identifier of the IdP. This must be a full URL, including the HTTPS protocol, the domain, and the path.").with_provider_name("Issuer").build(),
                    StructField::optional("on_unauthenticated_request", AttributeType::enum_(crate::schemas::namespace::awscc_identity("OnUnauthenticatedRequest", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.Action.AuthenticateOidcConfig").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["deny".to_string(), "allow".to_string(), "authenticate".to_string()]), vec![("deny".to_string(), "deny".to_string()), ("allow".to_string(), "allow".to_string()), ("authenticate".to_string(), "authenticate".to_string())], None, None)).with_description("The behavior if the user is not authenticated. The following are possible values: + deny```` - Return an HTTP 401 Unauthorized error. + allow```` - Allow the request to be forwarded to the target. + authenticate```` - Redirect the request to the IdP authorization endpoint. This is the default value.").with_provider_name("OnUnauthenticatedRequest").build(),
                    StructField::optional("scope", AttributeType::string()).with_description("The set of user claims to be requested from the IdP. The default is ``openid``. To verify which scope values your IdP supports and how to separate multiple values, see the documentation for your IdP.").with_provider_name("Scope").build(),
                    StructField::optional("session_cookie_name", AttributeType::string()).with_description("The name of the cookie used to maintain session information. The default is AWSELBAuthSessionCookie.").with_provider_name("SessionCookieName").build(),
                    StructField::optional("session_timeout", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[1-9][0-9]*\\z", carina_core::schema::PatternMatch::Full)), None, None)).with_description("The maximum duration of the authentication session, in seconds. The default is 604800 seconds (7 days).").with_provider_name("SessionTimeout").build(),
                    StructField::required("token_endpoint", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::HttpsUrl.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The token endpoint of the IdP. This must be a full URL, including the HTTPS protocol, the domain, and the path.").with_provider_name("TokenEndpoint").build(),
                    StructField::optional("use_existing_client_secret", AttributeType::bool()).with_description("Indicates whether to use the existing client secret when modifying a rule. If you are creating a rule, you can omit this parameter or set it to false.").with_provider_name("UseExistingClientSecret").build(),
                    StructField::required("user_info_endpoint", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::HttpsUrl.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The user info endpoint of the IdP. This must be a full URL, including the HTTPS protocol, the domain, and the path.").with_provider_name("UserInfoEndpoint").build()], vec![FieldGroup::at_least_one(["client_secret", "use_existing_client_secret"]).expect("generated at-least-one field group must be valid")])).with_description("[HTTPS listeners] Information about an identity provider that is compliant with OpenID Connect (OIDC). Specify only when ``Type`` is ``authenticate-oidc``.").with_provider_name("AuthenticateOidcConfig").build(),
                    StructField::optional("fixed_response_config", AttributeType::struct_("FixedResponseConfig".to_string(), vec![StructField::optional("content_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("ContentType", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.Action.FixedResponseConfig").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["text/plain".to_string(), "text/css".to_string(), "text/html".to_string(), "application/javascript".to_string(), "application/json".to_string()]), vec![("text/plain".to_string(), "text_plain".to_string()), ("text/css".to_string(), "text_css".to_string()), ("text/html".to_string(), "text_html".to_string()), ("application/javascript".to_string(), "application_javascript".to_string()), ("application/json".to_string(), "application_json".to_string())], None, None)).with_description("The content type. Valid Values: text/plain | text/css | text/html | application/javascript | application/json").with_provider_name("ContentType").build(),
                    StructField::optional("message_body", AttributeType::string()).with_description("The message.").with_provider_name("MessageBody").build(),
                    StructField::required("status_code", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::HttpResponseStatusCode.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The HTTP response code (2XX, 4XX, or 5XX).").with_provider_name("StatusCode").build()])).with_description("[Application Load Balancer] Information for creating an action that returns a custom HTTP response. Specify only when ``Type`` is ``fixed-response``.").with_provider_name("FixedResponseConfig").build(),
                    StructField::optional("forward_config", AttributeType::struct_("ForwardConfig".to_string(), vec![StructField::optional("target_group_stickiness_config", AttributeType::struct_("TargetGroupStickinessConfig".to_string(), vec![StructField::optional("duration_seconds", AttributeType::refined_int(None, Some((Some(1), Some(604800))))).with_description("[Application Load Balancers] The time period, in seconds, during which requests from a client should be routed to the same target group. The range is 1-604800 seconds (7 days). You must specify this value when enabling target group stickiness.").with_provider_name("DurationSeconds").build(),
                    StructField::optional("enabled", AttributeType::bool()).with_description("Indicates whether target group stickiness is enabled.").with_provider_name("Enabled").build()])).with_description("Information about the target group stickiness for a rule.").with_provider_name("TargetGroupStickinessConfig").build(),
                    StructField::optional("target_groups", AttributeType::refined_list(AttributeType::struct_("TargetGroupTuple".to_string(), vec![StructField::optional("target_group_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The Amazon Resource Name (ARN) of the target group.").with_provider_name("TargetGroupArn").build(),
                    StructField::optional("weight", AttributeType::refined_int(None, Some((Some(0), Some(999))))).with_description("The weight. The range is 0 to 999.").with_provider_name("Weight").build()]), true, Some((None, Some(5))), carina_core::schema::ListElements::Unique)).with_description("Information about how traffic will be distributed between multiple target groups in a forward rule.").with_provider_name("TargetGroups").with_block_name("target_group").build()])).with_description("Information for creating an action that distributes requests among multiple target groups. Specify only when ``Type`` is ``forward``. If you specify both ``ForwardConfig`` and ``TargetGroupArn``, you can specify only one target group using ``ForwardConfig`` and it must be the same target group specified in ``TargetGroupArn``.").with_provider_name("ForwardConfig").with_block_name("forward_config").build(),
                    StructField::optional("jwt_validation_config", AttributeType::struct_("JwtValidationConfig".to_string(), vec![StructField::optional("additional_claims", AttributeType::refined_list(AttributeType::struct_("JwtValidationActionAdditionalClaim".to_string(), vec![StructField::required("format", AttributeType::enum_(crate::schemas::namespace::awscc_identity("Format", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.Action.JwtValidationConfig.JwtValidationActionAdditionalClaim").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["single-string".to_string(), "string-array".to_string(), "space-separated-values".to_string()]), vec![("single-string".to_string(), "single_string".to_string()), ("string-array".to_string(), "string_array".to_string()), ("space-separated-values".to_string(), "space_separated_values".to_string())], None, None)).with_description("The format of the claim value.").with_provider_name("Format").build(),
                    StructField::required("name", AttributeType::string()).with_description("The name of the claim. You can't specify ``exp``, ``iss``, ``nbf``, or ``iat`` because we validate them by default.").with_provider_name("Name").build(),
                    StructField::required("values", AttributeType::refined_list(AttributeType::refined_string(None, None, Some((None, Some(256))), None), true, Some((None, Some(10))), carina_core::schema::ListElements::Unique)).with_description("The claim value. The maximum size of the list is 10. Each value can be up to 256 characters in length. If the format is ``space-separated-values``, the values can't include spaces.").with_provider_name("Values").build()]), true, Some((None, Some(10))), carina_core::schema::ListElements::Unique)).with_description("").with_provider_name("AdditionalClaims").with_block_name("additional_claim").build(),
                    StructField::required("issuer", AttributeType::refined_string(None, None, Some((None, Some(256))), None)).with_description("").with_provider_name("Issuer").build(),
                    StructField::required("jwks_endpoint", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::HttpsUrl.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("").with_provider_name("JwksEndpoint").build()])).with_description("[HTTPS listeners] Information for validating JWT access tokens in client requests. Specify only when ``Type`` is ``jwt-validation``.").with_provider_name("JwtValidationConfig").with_block_name("jwt_validation_config").build(),
                    StructField::optional("order", AttributeType::refined_int(None, Some((Some(1), Some(50000))))).with_description("The order for the action. This value is required for rules with multiple actions. The action with the lowest value for order is performed first.").with_provider_name("Order").build(),
                    StructField::optional("redirect_config", AttributeType::struct_("RedirectConfig".to_string(), vec![StructField::optional("host", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::RedirectHost.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The hostname. This component is not percent-encoded. The hostname can contain #{host}.").with_provider_name("Host").build(),
                    StructField::optional("path", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::RedirectPath.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The absolute path, starting with the leading \"/\". This component is not percent-encoded. The path can contain #{host}, #{path}, and #{port}.").with_provider_name("Path").build(),
                    StructField::optional("port", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::RedirectPort.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The port. You can specify a value from 1 to 65535 or #{port}.").with_provider_name("Port").build(),
                    StructField::optional("protocol", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::RedirectProtocol.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The protocol. You can specify HTTP, HTTPS, or #{protocol}. You can redirect HTTP to HTTP, HTTP to HTTPS, and HTTPS to HTTPS. You can't redirect HTTPS to HTTP.").with_provider_name("Protocol").build(),
                    StructField::optional("query", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::RedirectQuery.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The query parameters, URL-encoded when necessary, but not percent-encoded. Do not include the leading \"?\", as it is automatically added. You can specify any of the reserved keywords.").with_provider_name("Query").build(),
                    StructField::required("status_code", AttributeType::enum_(crate::schemas::namespace::awscc_identity("StatusCode", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.Action.RedirectConfig").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["HTTP_301".to_string(), "HTTP_302".to_string()]), vec![("HTTP_301".to_string(), "http_301".to_string()), ("HTTP_302".to_string(), "http_302".to_string())], None, None)).with_description("The HTTP redirect code. The redirect is either permanent (HTTP 301) or temporary (HTTP 302).").with_provider_name("StatusCode").build()])).with_description("[Application Load Balancer] Information for creating a redirect action. Specify only when ``Type`` is ``redirect``.").with_provider_name("RedirectConfig").build(),
                    StructField::optional("target_group_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The Amazon Resource Name (ARN) of the target group. Specify only when ``Type`` is ``forward`` and you want to route to a single target group. To route to multiple target groups, you must use ``ForwardConfig`` instead.").with_provider_name("TargetGroupArn").build(),
                    StructField::required("type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("Type", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.Action").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["forward".to_string(), "authenticate-oidc".to_string(), "authenticate-cognito".to_string(), "redirect".to_string(), "fixed-response".to_string(), "jwt-validation".to_string()]), vec![("forward".to_string(), "forward".to_string()), ("authenticate-oidc".to_string(), "authenticate_oidc".to_string()), ("authenticate-cognito".to_string(), "authenticate_cognito".to_string()), ("redirect".to_string(), "redirect".to_string()), ("fixed-response".to_string(), "fixed_response".to_string()), ("jwt-validation".to_string(), "jwt_validation".to_string())], None, None)).with_description("The type of action.").with_provider_name("Type").build()]), true, None, carina_core::schema::ListElements::Unique))
                .with_description("The actions for the default rule. You cannot define a condition for a default rule. To create additional rules for an Application Load Balancer, use [AWS::ElasticLoadBalancingV2::ListenerRule](https://docs.aws.amazon.com/AWSCloudFormation/latest/UserGuide/aws-resource-elasticloadbalancingv2-listenerrule.html).")
                .with_provider_name("DefaultActions")
                .with_block_name("default_action")
            .build()
    }
    schema = schema.attribute(build_default_actions_attribute());
    #[inline(never)]
    fn build_listener_arn_attribute() -> AttributeSchema {
        AttributeSchema::provider_populated("listener_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)))
                .with_description(" (read-only)")
                .with_provider_name("ListenerArn")
            .build()
    }
    schema = schema.attribute(build_listener_arn_attribute());
    #[inline(never)]
    fn build_listener_attributes_attribute() -> AttributeSchema {
        AttributeSchema::optional("listener_attributes", AttributeType::refined_list(AttributeType::struct_("ListenerAttribute".to_string(), vec![StructField::optional("key", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[a-zA-Z0-9._]+\\z", carina_core::schema::PatternMatch::Full)), Some((None, Some(256))), None)).with_description("The name of the attribute. The following attribute is supported by Network Load Balancers, and Gateway Load Balancers. + ``tcp.idle_timeout.seconds`` - The tcp idle timeout value, in seconds. The valid range is 60-6000 seconds. The default is 350 seconds. The following attributes are only supported by Application Load Balancers. + ``routing.http.request.x_amzn_mtls_clientcert_serial_number.header_name`` - Enables you to modify the header name of the *X-Amzn-Mtls-Clientcert-Serial-Number* HTTP request header. + ``routing.http.request.x_amzn_mtls_clientcert_issuer.header_name`` - Enables you to modify the header name of the *X-Amzn-Mtls-Clientcert-Issuer* HTTP request header. + ``routing.http.request.x_amzn_mtls_clientcert_subject.header_name`` - Enables you to modify the header name of the *X-Amzn-Mtls-Clientcert-Subject* HTTP request header. + ``routing.http.request.x_amzn_mtls_clientcert_validity.header_name`` - Enables you to modify the header name of the *X-Amzn-Mtls-Clientcert-Validity* HTTP request header. + ``routing.http.request.x_amzn_mtls_clientcert_leaf.header_name`` - Enables you to modify the header name of the *X-Amzn-Mtls-Clientcert-Leaf* HTTP request header. + ``routing.http.request.x_amzn_mtls_clientcert.header_name`` - Enables you to modify the header name of the *X-Amzn-Mtls-Clientcert* HTTP request header. + ``routing.http.request.x_amzn_tls_version.header_name`` - Enables you to modify the header name of the *X-Amzn-Tls-Version* HTTP request header. + ``routing.http.request.x_amzn_tls_cipher_suite.header_name`` - Enables you to modify the header name of the *X-Amzn-Tls-Cipher-Suite* HTTP request header. + ``routing.http.response.server.enabled`` - Enables you to allow or remove the HTTP response server header. + ``routing.http.response.strict_transport_security.header_value`` - Informs browsers that the site should only be accessed using HTTPS, and that any future attempts to access it using HTTP should automatically be converted to HTTPS. + ``routing.http.response.access_control_allow_origin.header_value`` - Specifies which origins are allowed to access the server. + ``routing.http.response.access_control_allow_methods.header_value`` - Returns which HTTP methods are allowed when accessing the server from a different origin. + ``routing.http.response.access_control_allow_headers.header_value`` - Specifies which headers can be used during the request. + ``routing.http.response.access_control_allow_credentials.header_value`` - Indicates whether the browser should include credentials such as cookies or authentication when making requests. + ``routing.http.response.access_control_expose_headers.header_value`` - Returns which headers the browser can expose to the requesting client. + ``routing.http.response.access_control_max_age.header_value`` - Specifies how long the results of a preflight request can be cached, in seconds. + ``routing.http.response.content_security_policy.header_value`` - Specifies restrictions enforced by the browser to help minimize the risk of certain types of security threats. + ``routing.http.response.x_content_type_options.header_value`` - Indicates whether the MIME types advertised in the *Content-Type* headers should be followed and not be changed. + ``routing.http.response.x_frame_options.header_value`` - Indicates whether the browser is allowed to render a page in a *frame*, *iframe*, *embed* or *object*.").with_provider_name("Key").build(),
                    StructField::optional("value", AttributeType::string()).with_description("The value of the attribute.").with_provider_name("Value").build()]), false, None, carina_core::schema::ListElements::Unique))
                .with_description("The listener attributes. Attributes that you do not modify retain their current values.")
                .with_provider_name("ListenerAttributes")
                .with_block_name("listener_attribute")
            .build()
    }
    schema = schema.attribute(build_listener_attributes_attribute());
    #[inline(never)]
    fn build_load_balancer_arn_attribute() -> AttributeSchema {
        AttributeSchema::required("load_balancer_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None)))
                .create_only()
                .with_description("The Amazon Resource Name (ARN) of the load balancer.")
                .with_provider_name("LoadBalancerArn")
            .build()
    }
    schema = schema.attribute(build_load_balancer_arn_attribute());
    #[inline(never)]
    fn build_mutual_authentication_attribute() -> AttributeSchema {
        AttributeSchema::optional("mutual_authentication", AttributeType::struct_("MutualAuthentication".to_string(), vec![StructField::optional("advertise_trust_store_ca_names", AttributeType::enum_(crate::schemas::namespace::awscc_identity("AdvertiseTrustStoreCaNames", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.MutualAuthentication").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["on".to_string(), "off".to_string()]), vec![("on".to_string(), "on".to_string()), ("off".to_string(), "off".to_string())], None, None)).with_description("Indicates whether trust store CA certificate names are advertised.").with_provider_name("AdvertiseTrustStoreCaNames").build(),
                    StructField::optional("ignore_client_certificate_expiry", AttributeType::bool()).with_description("Indicates whether expired client certificates are ignored.").with_provider_name("IgnoreClientCertificateExpiry").build(),
                    StructField::optional("mode", AttributeType::enum_(crate::schemas::namespace::awscc_identity("Mode", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.MutualAuthentication").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["off".to_string(), "passthrough".to_string(), "verify".to_string()]), vec![("off".to_string(), "off".to_string()), ("passthrough".to_string(), "passthrough".to_string()), ("verify".to_string(), "verify".to_string())], None, None)).with_description("The client certificate handling method. Options are ``off``, ``passthrough`` or ``verify``. The default value on initial resource creation is ``off``. After mutual authentication is turned on, you must explicitly set the ``Mode`` to ``off`` to turn it off; removing the property from your template will not turn it off.").with_provider_name("Mode").build(),
                    StructField::optional("trust_store_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The Amazon Resource Name (ARN) of the trust store.").with_provider_name("TrustStoreArn").build()]))
                .with_description("The mutual authentication configuration information.")
                .with_provider_name("MutualAuthentication")
            .build()
    }
    schema = schema.attribute(build_mutual_authentication_attribute());
    #[inline(never)]
    fn build_port_attribute() -> AttributeSchema {
        AttributeSchema::optional("port", AttributeType::refined_int(None, Some((Some(1), Some(65535)))))
                .with_description("The port on which the load balancer is listening. You can't specify a port for a Gateway Load Balancer.")
                .with_provider_name("Port")
            .build()
    }
    schema = schema.attribute(build_port_attribute());
    #[inline(never)]
    fn build_protocol_attribute() -> AttributeSchema {
        AttributeSchema::optional("protocol", AttributeType::enum_(crate::schemas::namespace::awscc_identity("Protocol", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["HTTP".to_string(), "HTTPS".to_string(), "TCP".to_string(), "TLS".to_string(), "UDP".to_string(), "TCP_UDP".to_string(), "QUIC".to_string(), "TCP_QUIC".to_string()]), vec![("HTTP".to_string(), "http".to_string()), ("HTTPS".to_string(), "https".to_string()), ("TCP".to_string(), "tcp".to_string()), ("TLS".to_string(), "tls".to_string()), ("UDP".to_string(), "udp".to_string()), ("TCP_UDP".to_string(), "tcp_udp".to_string()), ("QUIC".to_string(), "quic".to_string()), ("TCP_QUIC".to_string(), "tcp_quic".to_string())], None, None))
                .with_description("The protocol for connections from clients to the load balancer. For Application Load Balancers, the supported protocols are HTTP and HTTPS. For Network Load Balancers, the supported protocols are TCP, TLS, UDP, TCP_UDP, QUIC, and TCP_QUIC. You can’t specify the UDP, TCP_UDP, QUIC, or TCP_QUIC protocol if dual-stack mode is enabled. You can't specify a protocol for a Gateway Load Balancer.")
                .with_provider_name("Protocol")
            .build()
    }
    schema = schema.attribute(build_protocol_attribute());
    #[inline(never)]
    fn build_ssl_policy_attribute() -> AttributeSchema {
        AttributeSchema::optional("ssl_policy", AttributeType::string())
                .with_description("[HTTPS and TLS listeners] The security policy that defines which protocols and ciphers are supported. For more information, see [Security policies](https://docs.aws.amazon.com/elasticloadbalancing/latest/application/describe-ssl-policies.html) in the *Application Load Balancers Guide* and [Security policies](https://docs.aws.amazon.com/elasticloadbalancing/latest/network/describe-ssl-policies.html) in the *Network Load Balancers Guide*. [HTTPS listeners] Updating the security policy can result in interruptions if the load balancer is handling a high volume of traffic. To decrease the possibility of an interruption if your load balancer is handling a high volume of traffic, create an additional load balancer or request an LCU reservation.")
                .with_provider_name("SslPolicy")
            .build()
    }
    schema = schema.attribute(build_ssl_policy_attribute());
    schema = schema
        .with_conflicting_replacement();
    #[inline(never)]
    fn build_schema_def_0() -> AttributeType { AttributeType::struct_("AuthenticateCognitoConfig".to_string(), vec![StructField::optional("authentication_request_extra_params", AttributeType::map(AttributeType::string())).with_description("The query parameters (up to 10) to include in the redirect request to the authorization endpoint.").with_provider_name("AuthenticationRequestExtraParams").build(),
                    StructField::optional("on_unauthenticated_request", AttributeType::enum_(crate::schemas::namespace::awscc_identity("OnUnauthenticatedRequest", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.Action.AuthenticateCognitoConfig").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["deny".to_string(), "allow".to_string(), "authenticate".to_string()]), vec![("deny".to_string(), "deny".to_string()), ("allow".to_string(), "allow".to_string()), ("authenticate".to_string(), "authenticate".to_string())], None, None)).with_description("The behavior if the user is not authenticated. The following are possible values: + deny```` - Return an HTTP 401 Unauthorized error. + allow```` - Allow the request to be forwarded to the target. + authenticate```` - Redirect the request to the IdP authorization endpoint. This is the default value.").with_provider_name("OnUnauthenticatedRequest").build(),
                    StructField::optional("scope", AttributeType::string()).with_description("The set of user claims to be requested from the IdP. The default is ``openid``. To verify which scope values your IdP supports and how to separate multiple values, see the documentation for your IdP.").with_provider_name("Scope").build(),
                    StructField::optional("session_cookie_name", AttributeType::string()).with_description("The name of the cookie used to maintain session information. The default is AWSELBAuthSessionCookie.").with_provider_name("SessionCookieName").build(),
                    StructField::optional("session_timeout", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[1-9][0-9]*\\z", carina_core::schema::PatternMatch::Full)), None, None)).with_description("The maximum duration of the authentication session, in seconds. The default is 604800 seconds (7 days).").with_provider_name("SessionTimeout").build(),
                    StructField::required("user_pool_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The Amazon Resource Name (ARN) of the Amazon Cognito user pool.").with_provider_name("UserPoolArn").build(),
                    StructField::required("user_pool_client_id", AttributeType::string()).with_description("The ID of the Amazon Cognito user pool client.").with_provider_name("UserPoolClientId").build(),
                    StructField::required("user_pool_domain", AttributeType::string()).with_description("The domain prefix or fully-qualified domain name of the Amazon Cognito user pool.").with_provider_name("UserPoolDomain").build()]) }
    schema = schema.with_def("AuthenticateCognitoConfig", build_schema_def_0());
    #[inline(never)]
    fn build_schema_def_1() -> AttributeType { AttributeType::struct_with_field_groups("AuthenticateOidcConfig".to_string(), vec![StructField::optional("authentication_request_extra_params", AttributeType::map(AttributeType::string())).with_description("The query parameters (up to 10) to include in the redirect request to the authorization endpoint.").with_provider_name("AuthenticationRequestExtraParams").build(),
                    StructField::required("authorization_endpoint", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::HttpsUrl.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The authorization endpoint of the IdP. This must be a full URL, including the HTTPS protocol, the domain, and the path.").with_provider_name("AuthorizationEndpoint").build(),
                    StructField::required("client_id", AttributeType::string()).with_description("The OAuth 2.0 client identifier.").with_provider_name("ClientId").build(),
                    StructField::optional("client_secret", AttributeType::string()).write_only().with_description("The OAuth 2.0 client secret. This parameter is required if you are creating a rule. If you are modifying a rule, you can omit this parameter if you set ``UseExistingClientSecret`` to true.").with_provider_name("ClientSecret").build(),
                    StructField::required("issuer", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::HttpsUrl.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The OIDC issuer identifier of the IdP. This must be a full URL, including the HTTPS protocol, the domain, and the path.").with_provider_name("Issuer").build(),
                    StructField::optional("on_unauthenticated_request", AttributeType::enum_(crate::schemas::namespace::awscc_identity("OnUnauthenticatedRequest", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.Action.AuthenticateOidcConfig").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["deny".to_string(), "allow".to_string(), "authenticate".to_string()]), vec![("deny".to_string(), "deny".to_string()), ("allow".to_string(), "allow".to_string()), ("authenticate".to_string(), "authenticate".to_string())], None, None)).with_description("The behavior if the user is not authenticated. The following are possible values: + deny```` - Return an HTTP 401 Unauthorized error. + allow```` - Allow the request to be forwarded to the target. + authenticate```` - Redirect the request to the IdP authorization endpoint. This is the default value.").with_provider_name("OnUnauthenticatedRequest").build(),
                    StructField::optional("scope", AttributeType::string()).with_description("The set of user claims to be requested from the IdP. The default is ``openid``. To verify which scope values your IdP supports and how to separate multiple values, see the documentation for your IdP.").with_provider_name("Scope").build(),
                    StructField::optional("session_cookie_name", AttributeType::string()).with_description("The name of the cookie used to maintain session information. The default is AWSELBAuthSessionCookie.").with_provider_name("SessionCookieName").build(),
                    StructField::optional("session_timeout", AttributeType::refined_string(None, Some(carina_core::schema::PatternSpec::new("^[1-9][0-9]*\\z", carina_core::schema::PatternMatch::Full)), None, None)).with_description("The maximum duration of the authentication session, in seconds. The default is 604800 seconds (7 days).").with_provider_name("SessionTimeout").build(),
                    StructField::required("token_endpoint", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::HttpsUrl.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The token endpoint of the IdP. This must be a full URL, including the HTTPS protocol, the domain, and the path.").with_provider_name("TokenEndpoint").build(),
                    StructField::optional("use_existing_client_secret", AttributeType::bool()).with_description("Indicates whether to use the existing client secret when modifying a rule. If you are creating a rule, you can omit this parameter or set it to false.").with_provider_name("UseExistingClientSecret").build(),
                    StructField::required("user_info_endpoint", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::HttpsUrl.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The user info endpoint of the IdP. This must be a full URL, including the HTTPS protocol, the domain, and the path.").with_provider_name("UserInfoEndpoint").build()], vec![FieldGroup::at_least_one(["client_secret", "use_existing_client_secret"]).expect("generated at-least-one field group must be valid")]) }
    schema = schema.with_def("AuthenticateOidcConfig", build_schema_def_1());
    #[inline(never)]
    fn build_schema_def_2() -> AttributeType { AttributeType::struct_("FixedResponseConfig".to_string(), vec![StructField::optional("content_type", AttributeType::enum_(crate::schemas::namespace::awscc_identity("ContentType", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.Action.FixedResponseConfig").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["text/plain".to_string(), "text/css".to_string(), "text/html".to_string(), "application/javascript".to_string(), "application/json".to_string()]), vec![("text/plain".to_string(), "text_plain".to_string()), ("text/css".to_string(), "text_css".to_string()), ("text/html".to_string(), "text_html".to_string()), ("application/javascript".to_string(), "application_javascript".to_string()), ("application/json".to_string(), "application_json".to_string())], None, None)).with_description("The content type. Valid Values: text/plain | text/css | text/html | application/javascript | application/json").with_provider_name("ContentType").build(),
                    StructField::optional("message_body", AttributeType::string()).with_description("The message.").with_provider_name("MessageBody").build(),
                    StructField::required("status_code", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::HttpResponseStatusCode.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The HTTP response code (2XX, 4XX, or 5XX).").with_provider_name("StatusCode").build()]) }
    schema = schema.with_def("FixedResponseConfig", build_schema_def_2());
    #[inline(never)]
    fn build_schema_def_3() -> AttributeType { AttributeType::struct_("ForwardConfig".to_string(), vec![StructField::optional("target_group_stickiness_config", AttributeType::struct_("TargetGroupStickinessConfig".to_string(), vec![StructField::optional("duration_seconds", AttributeType::refined_int(None, Some((Some(1), Some(604800))))).with_description("[Application Load Balancers] The time period, in seconds, during which requests from a client should be routed to the same target group. The range is 1-604800 seconds (7 days). You must specify this value when enabling target group stickiness.").with_provider_name("DurationSeconds").build(),
                    StructField::optional("enabled", AttributeType::bool()).with_description("Indicates whether target group stickiness is enabled.").with_provider_name("Enabled").build()])).with_description("Information about the target group stickiness for a rule.").with_provider_name("TargetGroupStickinessConfig").build(),
                    StructField::optional("target_groups", AttributeType::refined_list(AttributeType::struct_("TargetGroupTuple".to_string(), vec![StructField::optional("target_group_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The Amazon Resource Name (ARN) of the target group.").with_provider_name("TargetGroupArn").build(),
                    StructField::optional("weight", AttributeType::refined_int(None, Some((Some(0), Some(999))))).with_description("The weight. The range is 0 to 999.").with_provider_name("Weight").build()]), true, Some((None, Some(5))), carina_core::schema::ListElements::Unique)).with_description("Information about how traffic will be distributed between multiple target groups in a forward rule.").with_provider_name("TargetGroups").with_block_name("target_group").build()]) }
    schema = schema.with_def("ForwardConfig", build_schema_def_3());
    #[inline(never)]
    fn build_schema_def_4() -> AttributeType { AttributeType::struct_("JwtValidationConfig".to_string(), vec![StructField::optional("additional_claims", AttributeType::refined_list(AttributeType::struct_("JwtValidationActionAdditionalClaim".to_string(), vec![StructField::required("format", AttributeType::enum_(crate::schemas::namespace::awscc_identity("Format", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.Action.JwtValidationConfig.JwtValidationActionAdditionalClaim").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["single-string".to_string(), "string-array".to_string(), "space-separated-values".to_string()]), vec![("single-string".to_string(), "single_string".to_string()), ("string-array".to_string(), "string_array".to_string()), ("space-separated-values".to_string(), "space_separated_values".to_string())], None, None)).with_description("The format of the claim value.").with_provider_name("Format").build(),
                    StructField::required("name", AttributeType::string()).with_description("The name of the claim. You can't specify ``exp``, ``iss``, ``nbf``, or ``iat`` because we validate them by default.").with_provider_name("Name").build(),
                    StructField::required("values", AttributeType::refined_list(AttributeType::refined_string(None, None, Some((None, Some(256))), None), true, Some((None, Some(10))), carina_core::schema::ListElements::Unique)).with_description("The claim value. The maximum size of the list is 10. Each value can be up to 256 characters in length. If the format is ``space-separated-values``, the values can't include spaces.").with_provider_name("Values").build()]), true, Some((None, Some(10))), carina_core::schema::ListElements::Unique)).with_description("").with_provider_name("AdditionalClaims").with_block_name("additional_claim").build(),
                    StructField::required("issuer", AttributeType::refined_string(None, None, Some((None, Some(256))), None)).with_description("").with_provider_name("Issuer").build(),
                    StructField::required("jwks_endpoint", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::HttpsUrl.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("").with_provider_name("JwksEndpoint").build()]) }
    schema = schema.with_def("JwtValidationConfig", build_schema_def_4());
    #[inline(never)]
    fn build_schema_def_5() -> AttributeType { AttributeType::struct_("MutualAuthentication".to_string(), vec![StructField::optional("advertise_trust_store_ca_names", AttributeType::enum_(crate::schemas::namespace::awscc_identity("AdvertiseTrustStoreCaNames", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.MutualAuthentication").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["on".to_string(), "off".to_string()]), vec![("on".to_string(), "on".to_string()), ("off".to_string(), "off".to_string())], None, None)).with_description("Indicates whether trust store CA certificate names are advertised.").with_provider_name("AdvertiseTrustStoreCaNames").build(),
                    StructField::optional("ignore_client_certificate_expiry", AttributeType::bool()).with_description("Indicates whether expired client certificates are ignored.").with_provider_name("IgnoreClientCertificateExpiry").build(),
                    StructField::optional("mode", AttributeType::enum_(crate::schemas::namespace::awscc_identity("Mode", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.MutualAuthentication").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["off".to_string(), "passthrough".to_string(), "verify".to_string()]), vec![("off".to_string(), "off".to_string()), ("passthrough".to_string(), "passthrough".to_string()), ("verify".to_string(), "verify".to_string())], None, None)).with_description("The client certificate handling method. Options are ``off``, ``passthrough`` or ``verify``. The default value on initial resource creation is ``off``. After mutual authentication is turned on, you must explicitly set the ``Mode`` to ``off`` to turn it off; removing the property from your template will not turn it off.").with_provider_name("Mode").build(),
                    StructField::optional("trust_store_arn", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::Arn.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The Amazon Resource Name (ARN) of the trust store.").with_provider_name("TrustStoreArn").build()]) }
    schema = schema.with_def("MutualAuthentication", build_schema_def_5());
    #[inline(never)]
    fn build_schema_def_6() -> AttributeType { AttributeType::struct_("RedirectConfig".to_string(), vec![StructField::optional("host", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::RedirectHost.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The hostname. This component is not percent-encoded. The hostname can contain #{host}.").with_provider_name("Host").build(),
                    StructField::optional("path", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::RedirectPath.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The absolute path, starting with the leading \"/\". This component is not percent-encoded. The path can contain #{host}, #{path}, and #{port}.").with_provider_name("Path").build(),
                    StructField::optional("port", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::RedirectPort.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The port. You can specify a value from 1 to 65535 or #{port}.").with_provider_name("Port").build(),
                    StructField::optional("protocol", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::RedirectProtocol.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The protocol. You can specify HTTP, HTTPS, or #{protocol}. You can redirect HTTP to HTTP, HTTP to HTTPS, and HTTPS to HTTPS. You can't redirect HTTPS to HTTP.").with_provider_name("Protocol").build(),
                    StructField::optional("query", AttributeType::string_member(crate::schemas::string_identity::StringIdentity::RedirectQuery.identity_layer(), carina_core::schema::StringMemberConstraints::new(None, None))).with_description("The query parameters, URL-encoded when necessary, but not percent-encoded. Do not include the leading \"?\", as it is automatically added. You can specify any of the reserved keywords.").with_provider_name("Query").build(),
                    StructField::required("status_code", AttributeType::enum_(crate::schemas::namespace::awscc_identity("StatusCode", &crate::schemas::namespace::AwsccNamespace::new("elasticloadbalancingv2.Listener.Action.RedirectConfig").expect("valid AWSCC namespace")).expect("valid AWSCC identity").into_core(), Some(vec!["HTTP_301".to_string(), "HTTP_302".to_string()]), vec![("HTTP_301".to_string(), "http_301".to_string()), ("HTTP_302".to_string(), "http_302".to_string())], None, None)).with_description("The HTTP redirect code. The redirect is either permanent (HTTP 301) or temporary (HTTP 302).").with_provider_name("StatusCode").build()]) }
    schema = schema.with_def("RedirectConfig", build_schema_def_6());
    #[inline(never)]
    fn build_schema_def_7() -> AttributeType { AttributeType::struct_("TargetGroupStickinessConfig".to_string(), vec![StructField::optional("duration_seconds", AttributeType::refined_int(None, Some((Some(1), Some(604800))))).with_description("[Application Load Balancers] The time period, in seconds, during which requests from a client should be routed to the same target group. The range is 1-604800 seconds (7 days). You must specify this value when enabling target group stickiness.").with_provider_name("DurationSeconds").build(),
                    StructField::optional("enabled", AttributeType::bool()).with_description("Indicates whether target group stickiness is enabled.").with_provider_name("Enabled").build()]) }
    schema = schema.with_def("TargetGroupStickinessConfig", build_schema_def_7());
    AwsccSchemaConfig {
        aws_type_name: "AWS::ElasticLoadBalancingV2::Listener",
        resource_type_name: "elasticloadbalancingv2.Listener",
        primary_identifier: &[crate::schemas::config::PrimaryIdentifierAttribute { provider_name: "ListenerArn", dsl_name: "listener_arn", origin: crate::schemas::config::IdentifierOrigin::CallerDetermined }],
        exclusive_groups: &[],
        tags: None,
        await_on_read_back: vec![],
        schema: schema.validate().expect("generated schema must pass admission"),
    }
}

/// Returns the resource type name and all enum valid values for this module
pub fn enum_valid_values() -> (
    &'static str,
    &'static [(&'static str, &'static [&'static str])],
) {
    (
        "elasticloadbalancingv2.Listener",
        &[
            ("type", VALID_ACTION_TYPE),
            ("alpn_policy", VALID_ALPN_POLICY),
            (
                "on_unauthenticated_request",
                VALID_AUTHENTICATE_COGNITO_CONFIG_ON_UNAUTHENTICATED_REQUEST,
            ),
            (
                "on_unauthenticated_request",
                VALID_AUTHENTICATE_OIDC_CONFIG_ON_UNAUTHENTICATED_REQUEST,
            ),
            ("content_type", VALID_FIXED_RESPONSE_CONFIG_CONTENT_TYPE),
            (
                "format",
                VALID_JWT_VALIDATION_ACTION_ADDITIONAL_CLAIM_FORMAT,
            ),
            (
                "advertise_trust_store_ca_names",
                VALID_MUTUAL_AUTHENTICATION_ADVERTISE_TRUST_STORE_CA_NAMES,
            ),
            ("mode", VALID_MUTUAL_AUTHENTICATION_MODE),
            ("protocol", VALID_PROTOCOL),
            ("status_code", VALID_REDIRECT_CONFIG_STATUS_CODE),
        ],
    )
}

/// Returns the IAM permissions declared by the CloudFormation handler for this operation.
pub fn required_permissions(op: carina_core::effect::PlanOp) -> &'static [&'static str] {
    match op {
        carina_core::effect::PlanOp::Create => &[
            "elasticloadbalancing:CreateListener",
            "elasticloadbalancing:DescribeListeners",
            "cognito-idp:DescribeUserPoolClient",
            "elasticloadbalancing:ModifyListenerAttributes",
        ],
        carina_core::effect::PlanOp::Read => &[
            "elasticloadbalancing:DescribeListeners",
            "elasticloadbalancing:DescribeListenerAttributes",
        ],
        carina_core::effect::PlanOp::Update => &[
            "elasticloadbalancing:ModifyListener",
            "elasticloadbalancing:DescribeListeners",
            "cognito-idp:DescribeUserPoolClient",
            "elasticloadbalancing:ModifyListenerAttributes",
            "elasticloadbalancing:DescribeListenerAttributes",
        ],
        carina_core::effect::PlanOp::Delete => &[
            "elasticloadbalancing:DeleteListener",
            "elasticloadbalancing:DescribeListeners",
        ],
    }
}
