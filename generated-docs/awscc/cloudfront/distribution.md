---
title: "awscc.cloudfront.Distribution"
---


CloudFormation Type: `AWS::CloudFront::Distribution`

A distribution tells CloudFront where you want content to be delivered from, and the details about how to track and manage content delivery.

## Example

```crn
awscc.cloudfront.Distribution {
  distribution_config = {
    comment                = 'Example distribution'
    enabled                = true
    http_version           = awscc.cloudfront.Distribution.DistributionConfig.HttpVersion.http2
    price_class            = awscc.cloudfront.Distribution.DistributionConfig.PriceClass.price_class_100

    default_cache_behavior = {
      target_origin_id       = 'example-origin'
      viewer_protocol_policy = awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.ViewerProtocolPolicy.redirect_to_https
      allowed_methods        = [
        awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.AllowedMethods.get,
        awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.AllowedMethods.head,
      ]
      cached_methods         = [
        awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.CachedMethods.get,
        awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.CachedMethods.head,
      ]

      # AWS managed CachingOptimized cache policy.
      cache_policy_id        = '658327ea-f89d-4fab-a63d-7e88639e58f6'
    }

    origin {
      id          = 'example-origin'
      domain_name = 'example.com'

      custom_origin_config = {
        http_port              = 80
        https_port             = 443
        origin_protocol_policy = awscc.cloudfront.Distribution.DistributionConfig.Origin.CustomOriginConfig.OriginProtocolPolicy.https_only
        origin_ssl_protocols   = [
          awscc.cloudfront.Distribution.DistributionConfig.Origin.CustomOriginConfig.OriginSslProtocols.tlsv1_2,
        ]
      }
    }

    restrictions           = {
      geo_restriction = {
        restriction_type = awscc.cloudfront.Distribution.DistributionConfig.Restrictions.GeoRestriction.RestrictionType.none
      }
    }

    viewer_certificate     = {
      cloud_front_default_certificate = true
    }
  }

  tags = {
    Environment = 'example'
  }
}
```

## Argument Reference

### `distribution_config`

- **Type:** [Struct(DistributionConfig)](#distribution_config-1)
- **Required:** Yes

The distribution's configuration.

### `tags`

- **Type:** Map\<`String`, `String`\>
- **Required:** No

A complex type that contains zero or more ``Tag`` elements.

## Enum Values

### distribution_config.cache_behaviors.allowed_methods (AllowedMethods)

| Value | DSL Identifier |
|-------|----------------|
| `GET` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.AllowedMethods.get` |
| `HEAD` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.AllowedMethods.head` |
| `OPTIONS` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.AllowedMethods.options` |
| `PUT` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.AllowedMethods.put` |
| `PATCH` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.AllowedMethods.patch` |
| `POST` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.AllowedMethods.post` |
| `DELETE` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.AllowedMethods.delete` |

Shorthand formats: `get` or `AllowedMethods.get`

### distribution_config.cache_behaviors.cached_methods (CachedMethods)

| Value | DSL Identifier |
|-------|----------------|
| `GET` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.CachedMethods.get` |
| `HEAD` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.CachedMethods.head` |
| `OPTIONS` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.CachedMethods.options` |

Shorthand formats: `get` or `CachedMethods.get`

### distribution_config.cache_behaviors.function_associations.event_type (EventType)

| Value | DSL Identifier |
|-------|----------------|
| `viewer-request` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.FunctionAssociation.EventType.viewer_request` |
| `viewer-response` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.FunctionAssociation.EventType.viewer_response` |

Shorthand formats: `viewer_request` or `EventType.viewer_request`

### distribution_config.cache_behaviors.lambda_function_associations.event_type (EventType)

| Value | DSL Identifier |
|-------|----------------|
| `viewer-request` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.LambdaFunctionAssociation.EventType.viewer_request` |
| `origin-request` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.LambdaFunctionAssociation.EventType.origin_request` |
| `origin-response` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.LambdaFunctionAssociation.EventType.origin_response` |
| `viewer-response` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.LambdaFunctionAssociation.EventType.viewer_response` |

Shorthand formats: `viewer_request` or `EventType.viewer_request`

### distribution_config.cache_behaviors.viewer_protocol_policy (ViewerProtocolPolicy)

| Value | DSL Identifier |
|-------|----------------|
| `allow-all` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.ViewerProtocolPolicy.allow_all` |
| `redirect-to-https` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.ViewerProtocolPolicy.redirect_to_https` |
| `https-only` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.ViewerProtocolPolicy.https_only` |

Shorthand formats: `allow_all` or `ViewerProtocolPolicy.allow_all`

### distribution_config.connection_mode (ConnectionMode)

| Value | DSL Identifier |
|-------|----------------|
| `direct` | `awscc.cloudfront.Distribution.DistributionConfig.ConnectionMode.direct` |
| `tenant-only` | `awscc.cloudfront.Distribution.DistributionConfig.ConnectionMode.tenant_only` |

Shorthand formats: `direct` or `ConnectionMode.direct`

### distribution_config.custom_origin.origin_protocol_policy (OriginProtocolPolicy)

| Value | DSL Identifier |
|-------|----------------|
| `http-only` | `awscc.cloudfront.Distribution.DistributionConfig.LegacyCustomOrigin.OriginProtocolPolicy.http_only` |
| `https-only` | `awscc.cloudfront.Distribution.DistributionConfig.LegacyCustomOrigin.OriginProtocolPolicy.https_only` |
| `match-viewer` | `awscc.cloudfront.Distribution.DistributionConfig.LegacyCustomOrigin.OriginProtocolPolicy.match_viewer` |

Shorthand formats: `http_only` or `OriginProtocolPolicy.http_only`

### distribution_config.custom_origin.origin_ssl_protocols (OriginSslProtocols)

| Value | DSL Identifier |
|-------|----------------|
| `SSLv3` | `awscc.cloudfront.Distribution.DistributionConfig.LegacyCustomOrigin.OriginSslProtocols.sslv3` |
| `TLSv1` | `awscc.cloudfront.Distribution.DistributionConfig.LegacyCustomOrigin.OriginSslProtocols.tlsv1` |
| `TLSv1.1` | `awscc.cloudfront.Distribution.DistributionConfig.LegacyCustomOrigin.OriginSslProtocols.tlsv1_1` |
| `TLSv1.2` | `awscc.cloudfront.Distribution.DistributionConfig.LegacyCustomOrigin.OriginSslProtocols.tlsv1_2` |

Shorthand formats: `sslv3` or `OriginSslProtocols.sslv3`

### distribution_config.default_cache_behavior.allowed_methods (AllowedMethods)

| Value | DSL Identifier |
|-------|----------------|
| `GET` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.AllowedMethods.get` |
| `HEAD` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.AllowedMethods.head` |
| `OPTIONS` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.AllowedMethods.options` |
| `PUT` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.AllowedMethods.put` |
| `PATCH` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.AllowedMethods.patch` |
| `POST` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.AllowedMethods.post` |
| `DELETE` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.AllowedMethods.delete` |

Shorthand formats: `get` or `AllowedMethods.get`

### distribution_config.default_cache_behavior.cached_methods (CachedMethods)

| Value | DSL Identifier |
|-------|----------------|
| `GET` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.CachedMethods.get` |
| `HEAD` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.CachedMethods.head` |
| `OPTIONS` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.CachedMethods.options` |

Shorthand formats: `get` or `CachedMethods.get`

### distribution_config.default_cache_behavior.function_associations.event_type (EventType)

| Value | DSL Identifier |
|-------|----------------|
| `viewer-request` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.FunctionAssociation.EventType.viewer_request` |
| `viewer-response` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.FunctionAssociation.EventType.viewer_response` |

Shorthand formats: `viewer_request` or `EventType.viewer_request`

### distribution_config.default_cache_behavior.lambda_function_associations.event_type (EventType)

| Value | DSL Identifier |
|-------|----------------|
| `viewer-request` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.LambdaFunctionAssociation.EventType.viewer_request` |
| `origin-request` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.LambdaFunctionAssociation.EventType.origin_request` |
| `origin-response` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.LambdaFunctionAssociation.EventType.origin_response` |
| `viewer-response` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.LambdaFunctionAssociation.EventType.viewer_response` |

Shorthand formats: `viewer_request` or `EventType.viewer_request`

### distribution_config.default_cache_behavior.viewer_protocol_policy (ViewerProtocolPolicy)

| Value | DSL Identifier |
|-------|----------------|
| `allow-all` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.ViewerProtocolPolicy.allow_all` |
| `redirect-to-https` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.ViewerProtocolPolicy.redirect_to_https` |
| `https-only` | `awscc.cloudfront.Distribution.DistributionConfig.DefaultCacheBehavior.ViewerProtocolPolicy.https_only` |

Shorthand formats: `allow_all` or `ViewerProtocolPolicy.allow_all`

### distribution_config.http_version (HttpVersion)

| Value | DSL Identifier |
|-------|----------------|
| `http1.1` | `awscc.cloudfront.Distribution.DistributionConfig.HttpVersion.http1_1` |
| `http2` | `awscc.cloudfront.Distribution.DistributionConfig.HttpVersion.http2` |
| `http2and3` | `awscc.cloudfront.Distribution.DistributionConfig.HttpVersion.http2and3` |
| `http3` | `awscc.cloudfront.Distribution.DistributionConfig.HttpVersion.http3` |

Shorthand formats: `http1_1` or `HttpVersion.http1_1`

### distribution_config.origin_groups.items.selection_criteria (OriginGroupSelectionCriteria)

| Value | DSL Identifier |
|-------|----------------|
| `default` | `awscc.cloudfront.Distribution.DistributionConfig.OriginGroups.OriginGroup.OriginGroupSelectionCriteria.default` |
| `media-quality-based` | `awscc.cloudfront.Distribution.DistributionConfig.OriginGroups.OriginGroup.OriginGroupSelectionCriteria.media_quality_based` |

Shorthand formats: `default` or `OriginGroupSelectionCriteria.default`

### distribution_config.origins.custom_origin_config.ip_address_type (IpAddressType)

| Value | DSL Identifier |
|-------|----------------|
| `ipv4` | `awscc.cloudfront.Distribution.DistributionConfig.Origin.CustomOriginConfig.IpAddressType.ipv4` |
| `ipv6` | `awscc.cloudfront.Distribution.DistributionConfig.Origin.CustomOriginConfig.IpAddressType.ipv6` |
| `dualstack` | `awscc.cloudfront.Distribution.DistributionConfig.Origin.CustomOriginConfig.IpAddressType.dualstack` |

Shorthand formats: `ipv4` or `IpAddressType.ipv4`

### distribution_config.origins.custom_origin_config.origin_protocol_policy (OriginProtocolPolicy)

| Value | DSL Identifier |
|-------|----------------|
| `http-only` | `awscc.cloudfront.Distribution.DistributionConfig.Origin.CustomOriginConfig.OriginProtocolPolicy.http_only` |
| `match-viewer` | `awscc.cloudfront.Distribution.DistributionConfig.Origin.CustomOriginConfig.OriginProtocolPolicy.match_viewer` |
| `https-only` | `awscc.cloudfront.Distribution.DistributionConfig.Origin.CustomOriginConfig.OriginProtocolPolicy.https_only` |

Shorthand formats: `http_only` or `OriginProtocolPolicy.http_only`

### distribution_config.origins.custom_origin_config.origin_ssl_protocols (OriginSslProtocols)

| Value | DSL Identifier |
|-------|----------------|
| `SSLv3` | `awscc.cloudfront.Distribution.DistributionConfig.Origin.CustomOriginConfig.OriginSslProtocols.sslv3` |
| `TLSv1` | `awscc.cloudfront.Distribution.DistributionConfig.Origin.CustomOriginConfig.OriginSslProtocols.tlsv1` |
| `TLSv1.1` | `awscc.cloudfront.Distribution.DistributionConfig.Origin.CustomOriginConfig.OriginSslProtocols.tlsv1_1` |
| `TLSv1.2` | `awscc.cloudfront.Distribution.DistributionConfig.Origin.CustomOriginConfig.OriginSslProtocols.tlsv1_2` |

Shorthand formats: `sslv3` or `OriginSslProtocols.sslv3`

### distribution_config.price_class (PriceClass)

| Value | DSL Identifier |
|-------|----------------|
| `PriceClass_100` | `awscc.cloudfront.Distribution.DistributionConfig.PriceClass.price_class_100` |
| `PriceClass_200` | `awscc.cloudfront.Distribution.DistributionConfig.PriceClass.price_class_200` |
| `PriceClass_All` | `awscc.cloudfront.Distribution.DistributionConfig.PriceClass.price_class_all` |
| `None` | `awscc.cloudfront.Distribution.DistributionConfig.PriceClass.none` |

Shorthand formats: `price_class_100` or `PriceClass.price_class_100`

### distribution_config.restrictions.geo_restriction.restriction_type (RestrictionType)

| Value | DSL Identifier |
|-------|----------------|
| `none` | `awscc.cloudfront.Distribution.DistributionConfig.Restrictions.GeoRestriction.RestrictionType.none` |
| `blacklist` | `awscc.cloudfront.Distribution.DistributionConfig.Restrictions.GeoRestriction.RestrictionType.blacklist` |
| `whitelist` | `awscc.cloudfront.Distribution.DistributionConfig.Restrictions.GeoRestriction.RestrictionType.whitelist` |

Shorthand formats: `none` or `RestrictionType.none`

### distribution_config.viewer_certificate.minimum_protocol_version (MinimumProtocolVersion)

| Value | DSL Identifier |
|-------|----------------|
| `SSLv3` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerCertificate.MinimumProtocolVersion.sslv3` |
| `TLSv1` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerCertificate.MinimumProtocolVersion.tlsv1` |
| `TLSv1_2016` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerCertificate.MinimumProtocolVersion.tlsv1_2016` |
| `TLSv1.1_2016` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerCertificate.MinimumProtocolVersion.tlsv1_1_2016` |
| `TLSv1.2_2018` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerCertificate.MinimumProtocolVersion.tlsv1_2_2018` |
| `TLSv1.2_2019` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerCertificate.MinimumProtocolVersion.tlsv1_2_2019` |
| `TLSv1.2_2021` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerCertificate.MinimumProtocolVersion.tlsv1_2_2021` |
| `TLSv1.3_2025` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerCertificate.MinimumProtocolVersion.tlsv1_3_2025` |
| `TLSv1.2_2025` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerCertificate.MinimumProtocolVersion.tlsv1_2_2025` |

Shorthand formats: `sslv3` or `MinimumProtocolVersion.sslv3`

### distribution_config.viewer_certificate.ssl_support_method (SslSupportMethod)

| Value | DSL Identifier |
|-------|----------------|
| `sni-only` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerCertificate.SslSupportMethod.sni_only` |
| `vip` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerCertificate.SslSupportMethod.vip` |
| `static-ip` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerCertificate.SslSupportMethod.static_ip` |

Shorthand formats: `sni_only` or `SslSupportMethod.sni_only`

### distribution_config.viewer_mtls_config.mode (ViewerMtlsMode)

| Value | DSL Identifier |
|-------|----------------|
| `required` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerMtlsConfig.ViewerMtlsMode.required` |
| `optional` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerMtlsConfig.ViewerMtlsMode.optional` |
| `passthrough` | `awscc.cloudfront.Distribution.DistributionConfig.ViewerMtlsConfig.ViewerMtlsMode.passthrough` |

Shorthand formats: `required` or `ViewerMtlsMode.required`

### forwarded_values.cookies.forward (Forward)

| Value | DSL Identifier |
|-------|----------------|
| `all` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.ForwardedValues.Cookies.Forward.all` |
| `none` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.ForwardedValues.Cookies.Forward.none` |
| `whitelist` | `awscc.cloudfront.Distribution.DistributionConfig.CacheBehavior.ForwardedValues.Cookies.Forward.whitelist` |

Shorthand formats: `all` or `Forward.all`

## Struct Definitions

### distribution_config

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `aliases` | List\<`String`\> (ordered) | No | This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. A complex type that contains information about CNAMEs (alternate domain names), if any, for this distribution. |
| `anycast_ip_list_id` | `String` | No | To use this field for a multi-tenant distribution, use a connection group instead. For more information, see [ConnectionGroup](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_ConnectionGroup.html). ID of the Anycast static IP list that is associated with the distribution. |
| `cnam_es` | List\<`String`\> (ordered) | No | An alias for the CF distribution's domain name. This property is legacy. We recommend that you use [Aliases](https://docs.aws.amazon.com/AWSCloudFormation/latest/UserGuide/aws-properties-cloudfront-distribution-distributionconfig.html#cfn-cloudfront-distribution-distributionconfig-aliases) instead. |
| `cache_behaviors` | List\<[Struct(CacheBehavior)](#distribution_configcache_behaviors)\> (ordered) | No | A complex type that contains zero or more ``CacheBehavior`` elements. |
| `cache_tag_config` | [Struct(CacheTagConfig)](#distribution_configcache_tag_config) | No | Configuration for cache tag extraction from origin responses. When specified, CloudFront reads the header named in ``HeaderName`` from origin responses and stores the comma-separated values as cache tags on the object. Distributions without ``CacheTagConfig`` do not extract tags. When ``CacheTagConfig`` is removed from a distribution via ``UpdateDistribution``, CloudFront stops extracting tags from origin responses. Changing the ``HeaderName`` on an existing distribution does not retroactively affect previously cached objects. Tag-based invalidations will not apply to objects already cached using a previous header. To ensure tag invalidations function after updating the header name, use path-based invalidations to recache all objects that use cache tags. |
| `comment` | `String` | No | A comment to describe the distribution. The comment cannot be longer than 128 characters. Default: "". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `connection_function_association` | [Struct(ConnectionFunctionAssociation)](#distribution_configconnection_function_association) | No | The distribution's connection function association. |
| `connection_mode` | [ConnectionMode](#distribution_configconnection_mode-connectionmode) | No | This field specifies whether the connection mode is through a standard distribution (direct) or a multi-tenant distribution with distribution tenants (tenant-only). |
| `continuous_deployment_policy_id` | `String` | No | This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. The identifier of a continuous deployment policy. For more information, see ``CreateContinuousDeploymentPolicy``. |
| `custom_error_responses` | List\<[Struct(CustomErrorResponse)](#distribution_configcustom_error_responses)\> (ordered) | No | A complex type that controls the following: + Whether CloudFront replaces HTTP status codes in the 4xx and 5xx range with custom error messages before returning the response to the viewer. + How long CloudFront caches HTTP status codes in the 4xx and 5xx range. For more information about custom error pages, see [Customizing Error Responses](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/custom-error-pages.html) in the *Amazon CloudFront Developer Guide*. |
| `custom_origin` | [Struct(LegacyCustomOrigin)](#distribution_configcustom_origin) | No | The user-defined HTTP server that serves as the origin for content that CF distributes. This property is legacy. We recommend that you use [Origin](https://docs.aws.amazon.com/AWSCloudFormation/latest/UserGuide/aws-properties-cloudfront-distribution-origin.html) instead. |
| `default_cache_behavior` | [Struct(DefaultCacheBehavior)](#distribution_configdefault_cache_behavior) | Yes | A complex type that describes the default cache behavior if you don't specify a ``CacheBehavior`` element or if files don't match any of the values of ``PathPattern`` in ``CacheBehavior`` elements. You must create exactly one default cache behavior. |
| `default_root_object` | `String (pattern: /^(?:[^/][\s\S]*)?\z/ (Full))` | No | When a viewer requests the root URL for your distribution, the default root object is the object that you want CloudFront to request from your origin. For example, if your root URL is ``https://www.example.com``, you can specify CloudFront to return the ``index.html`` file as the default root object. You can specify a default root object so that viewers see a specific file or object, instead of another object in your distribution (for example, ``https://www.example.com/product-description.html``). A default root object avoids exposing the contents of your distribution. You can specify the object name or a path to the object name (for example, ``index.html`` or ``exampleFolderName/index.html``). Your string can't begin with a forward slash (``/``). Only specify the object name or the path to the object. If you don't want to specify a default root object when you create a distribution, include an empty ``DefaultRootObject`` element. To delete the default root object from an existing distribution, update the distribution configuration and include an empty ``DefaultRootObject`` element. To replace the default root object, update the distribution configuration and specify the new object. For more information about the default root object, see [Specify a default root object](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/DefaultRootObject.html) in the *Amazon CloudFront Developer Guide*. Default: "". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `enabled` | `Bool` | Yes | From this field, you can enable or disable the selected distribution. |
| `http_version` | [HttpVersion](#distribution_confighttp_version-httpversion) | No | (Optional) Specify the HTTP version(s) that you want viewers to use to communicate with CF. The default value for new distributions is ``http1.1``. For viewers and CF to use HTTP/2, viewers must support TLSv1.2 or later, and must support Server Name Indication (SNI). For viewers and CF to use HTTP/3, viewers must support TLSv1.3 and Server Name Indication (SNI). CF supports HTTP/3 connection migration to allow the viewer to switch networks without losing connection. For more information about connection migration, see [Connection Migration](https://docs.aws.amazon.com/https://www.rfc-editor.org/rfc/rfc9000.html#name-connection-migration) at RFC 9000. For more information about supported TLSv1.3 ciphers, see [Supported protocols and ciphers between viewers and CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/secure-connections-supported-viewer-protocols-ciphers.html). Default: "http1.1". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `ipv6_enabled` | `Bool` | No | To use this field for a multi-tenant distribution, use a connection group instead. For more information, see [ConnectionGroup](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_ConnectionGroup.html). If you want CloudFront to respond to IPv6 DNS requests with an IPv6 address for your distribution, specify ``true``. If you specify ``false``, CloudFront responds to IPv6 DNS requests with the DNS response code ``NOERROR`` and with no IP addresses. This allows viewers to submit a second request, for an IPv4 address for your distribution. In general, you should enable IPv6 if you have users on IPv6 networks who want to access your content. However, if you're using signed URLs or signed cookies to restrict access to your content, and if you're using a custom policy that includes the ``IpAddress`` parameter to restrict the IP addresses that can access your content, don't enable IPv6. If you want to restrict access to some content by IP address and not restrict access to other content (or restrict access but not by IP address), you can create two distributions. For more information, see [Creating a Signed URL Using a Custom Policy](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/private-content-creating-signed-url-custom-policy.html) in the *Amazon CloudFront Developer Guide*. If you're using an R53AWSIntlong alias resource record set to route traffic to your CloudFront distribution, you need to create a second alias resource record set when both of the following are true: + You enable IPv6 for the distribution + You're using alternate domain names in the URLs for your objects For more information, see [Routing Traffic to an Amazon CloudFront Web Distribution by Using Your Domain Name](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/routing-to-cloudfront-distribution.html) in the *Developer Guide*. If you created a CNAME resource record set, either with R53AWSIntlong or with another DNS service, you don't need to make any changes. A CNAME record will route traffic to your distribution regardless of the IP address format of the viewer request. |
| `logging` | [Struct(Logging)](#distribution_configlogging) | No | A complex type that controls whether access logs are written for the distribution. For more information about logging, see [Access Logs](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/AccessLogs.html) in the *Amazon CloudFront Developer Guide*. |
| `origin_groups` | [Struct(OriginGroups)](#distribution_configorigin_groups) | No | A complex type that contains information about origin groups for this distribution. Specify a value for either the ``Origins`` or ``OriginGroups`` property. |
| `origins` | List\<[Struct(Origin)](#distribution_configorigins)\> (items: 1..unbounded, unordered) | No | A complex type that contains information about origins for this distribution. Specify a value for either the ``Origins`` or ``OriginGroups`` property. |
| `price_class` | [PriceClass](#distribution_configprice_class-priceclass) | No | This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. The price class that corresponds with the maximum price that you want to pay for CloudFront service. If you specify ``PriceClass_All``, CloudFront responds to requests for your objects from all CloudFront edge locations. If you specify a price class other than ``PriceClass_All``, CloudFront serves your objects from the CloudFront edge location that has the lowest latency among the edge locations in your price class. Viewers who are in or near regions that are excluded from your specified price class may encounter slower performance. For more information about price classes, see [Choosing the Price Class for a CloudFront Distribution](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/PriceClass.html) in the *Amazon CloudFront Developer Guide*. For information about CloudFront pricing, including how price classes (such as Price Class 100) map to CloudFront regions, see [Amazon CloudFront Pricing](https://docs.aws.amazon.com/cloudfront/pricing/). Default: "PriceClass_All". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `restrictions` | [Struct(Restrictions)](#distribution_configrestrictions) | No | A complex type that identifies ways in which you want to restrict distribution of your content. Default: {"GeoRestriction":{"RestrictionType":"none"}}. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `s3_origin` | [Struct(LegacyS3Origin)](#distribution_configs3_origin) | No | The origin as an S3 bucket. This property is legacy. We recommend that you use [Origin](https://docs.aws.amazon.com/AWSCloudFormation/latest/UserGuide/aws-properties-cloudfront-distribution-origin.html) instead. |
| `staging` | `Bool` | No | This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. A Boolean that indicates whether this is a staging distribution. When this value is ``true``, this is a staging distribution. When this value is ``false``, this is not a staging distribution. |
| `tenant_config` | [Struct(TenantConfig)](#distribution_configtenant_config) | No | This field only supports multi-tenant distributions. You can't specify this field for standard distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. A distribution tenant configuration. |
| `viewer_certificate` | [Struct(ViewerCertificate)](#distribution_configviewer_certificate) | No | A complex type that determines the distribution's SSL/TLS configuration for communicating with viewers. Default: {"CloudFrontDefaultCertificate":true}. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `viewer_mtls_config` | [Struct(ViewerMtlsConfig)](#distribution_configviewer_mtls_config) | No | The distribution's viewer mTLS configuration. |
| `web_acl_id` | `String` | No | Multi-tenant distributions only support WAF V2 web ACLs. A unique identifier that specifies the WAF web ACL, if any, to associate with this distribution. To specify a web ACL created using the latest version of WAF, use the ACL ARN, for example ``arn:aws:wafv2:us-east-1:123456789012:global/webacl/ExampleWebACL/a1b2c3d4-5678-90ab-cdef-EXAMPLE11111``. To specify a web ACL created using WAF Classic, use the ACL ID, for example ``a1b2c3d4-5678-90ab-cdef-EXAMPLE11111``. WAF is a web application firewall that lets you monitor the HTTP and HTTPS requests that are forwarded to CloudFront, and lets you control access to your content. Based on conditions that you specify, such as the IP addresses that requests originate from or the values of query strings, CloudFront responds to requests either with the requested content or with an HTTP 403 status code (Forbidden). You can also configure CloudFront to return a custom error page when a request is blocked. For more information about WAF, see the [Developer Guide](https://docs.aws.amazon.com/waf/latest/developerguide/what-is-aws-waf.html). Default: "". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |

### distribution_config.cache_behaviors

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `allowed_methods` | List\<[AllowedMethods](#distribution_configcache_behaviorsallowed_methods-allowedmethods)\> (items: 2..=7, unordered) | No | A complex type that controls which HTTP methods CloudFront processes and forwards to your Amazon S3 bucket or your custom origin. There are three choices: + CloudFront forwards only ``GET`` and ``HEAD`` requests. + CloudFront forwards only ``GET``, ``HEAD``, and ``OPTIONS`` requests. + CloudFront forwards ``GET, HEAD, OPTIONS, PUT, PATCH, POST``, and ``DELETE`` requests. If you pick the third choice, you may need to restrict access to your Amazon S3 bucket or to your custom origin so users can't perform operations that you don't want them to. For example, you might not want users to have permissions to delete objects from your origin. Default: ["GET","HEAD"]. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `cache_policy_id` | `String` | No | The unique identifier of the cache policy that is attached to this cache behavior. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) or [Using the managed cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-managed-cache-policies.html) in the *Amazon CloudFront Developer Guide*. A ``CacheBehavior`` must include either a ``CachePolicyId`` or ``ForwardedValues``. We recommend that you use a ``CachePolicyId``. |
| `cached_methods` | List\<[CachedMethods](#distribution_configcache_behaviorscached_methods-cachedmethods)\> (items: 2..=3, unordered) | No | A complex type that controls whether CloudFront caches the response to requests using the specified HTTP methods. There are two choices: + CloudFront caches responses to ``GET`` and ``HEAD`` requests. + CloudFront caches responses to ``GET``, ``HEAD``, and ``OPTIONS`` requests. If you pick the second choice for your Amazon S3 Origin, you may need to forward Access-Control-Request-Method, Access-Control-Request-Headers, and Origin headers for the responses to be cached correctly. Default: ["GET","HEAD"]. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `compress` | `Bool` | No | Whether you want CloudFront to automatically compress certain files for this cache behavior. If so, specify true; if not, specify false. For more information, see [Serving Compressed Files](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/ServingCompressedFiles.html) in the *Amazon CloudFront Developer Guide*. Default: false. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `default_ttl` | `Float` | No | This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. This field is deprecated. We recommend that you use the ``DefaultTTL`` field in a cache policy instead of this field. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) or [Using the managed cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-managed-cache-policies.html) in the *Amazon CloudFront Developer Guide*. The default amount of time that you want objects to stay in CloudFront caches before CloudFront forwards another request to your origin to determine whether the object has been updated. The value that you specify applies only when your origin does not add HTTP headers such as ``Cache-Control max-age``, ``Cache-Control s-maxage``, and ``Expires`` to objects. For more information, see [Managing How Long Content Stays in an Edge Cache (Expiration)](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/Expiration.html) in the *Amazon CloudFront Developer Guide*. Default: 86400. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `field_level_encryption_id` | `String` | No | The value of ``ID`` for the field-level encryption configuration that you want CloudFront to use for encrypting specific fields of data for this cache behavior. Default: "". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `forwarded_values` | [Struct(ForwardedValues)](#forwarded_values) | No | This field is deprecated. We recommend that you use a cache policy or an origin request policy instead of this field. For more information, see [Working with policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/working-with-policies.html) in the *Amazon CloudFront Developer Guide*. If you want to include values in the cache key, use a cache policy. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) or [Using the managed cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-managed-cache-policies.html) in the *Amazon CloudFront Developer Guide*. If you want to send values to the origin but not include them in the cache key, use an origin request policy. For more information, see [Creating origin request policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-origin-requests.html#origin-request-create-origin-request-policy) or [Using the managed origin request policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-managed-origin-request-policies.html) in the *Amazon CloudFront Developer Guide*. A ``CacheBehavior`` must include either a ``CachePolicyId`` or ``ForwardedValues``. We recommend that you use a ``CachePolicyId``. A complex type that specifies how CloudFront handles query strings, cookies, and HTTP headers. |
| `function_associations` | List\<[Struct(FunctionAssociation)](#distribution_configcache_behaviorsfunction_associations)\> (ordered) | No | A list of CloudFront functions that are associated with this cache behavior. CloudFront functions must be published to the ``LIVE`` stage to associate them with a cache behavior. |
| `grpc_config` | [Struct(GrpcConfig)](#grpc_config) | No | The gRPC configuration for your cache behavior. |
| `lambda_function_associations` | List\<[Struct(LambdaFunctionAssociation)](#distribution_configcache_behaviorslambda_function_associations)\> (items: unbounded..=4, ordered) | No | A complex type that contains zero or more Lambda@Edge function associations for a cache behavior. |
| `max_ttl` | `Float` | No | This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. This field is deprecated. We recommend that you use the ``MaxTTL`` field in a cache policy instead of this field. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) or [Using the managed cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-managed-cache-policies.html) in the *Amazon CloudFront Developer Guide*. The maximum amount of time that you want objects to stay in CloudFront caches before CloudFront forwards another request to your origin to determine whether the object has been updated. The value that you specify applies only when your origin adds HTTP headers such as ``Cache-Control max-age``, ``Cache-Control s-maxage``, and ``Expires`` to objects. For more information, see [Managing How Long Content Stays in an Edge Cache (Expiration)](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/Expiration.html) in the *Amazon CloudFront Developer Guide*. Default: 31536000. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `min_ttl` | `Float` | No | This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. This field is deprecated. We recommend that you use the ``MinTTL`` field in a cache policy instead of this field. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) or [Using the managed cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-managed-cache-policies.html) in the *Amazon CloudFront Developer Guide*. The minimum amount of time that you want objects to stay in CloudFront caches before CloudFront forwards another request to your origin to determine whether the object has been updated. For more information, see [Managing How Long Content Stays in an Edge Cache (Expiration)](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/Expiration.html) in the *Amazon CloudFront Developer Guide*. You must specify ``0`` for ``MinTTL`` if you configure CloudFront to forward all headers to your origin (under ``Headers``, if you specify ``1`` for ``Quantity`` and ``*`` for ``Name``). Default: 0. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `origin_request_policy_id` | `String` | No | The unique identifier of the origin request policy that is attached to this cache behavior. For more information, see [Creating origin request policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-origin-requests.html#origin-request-create-origin-request-policy) or [Using the managed origin request policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-managed-origin-request-policies.html) in the *Amazon CloudFront Developer Guide*. |
| `path_pattern` | `String` | Yes | The pattern (for example, ``images/*.jpg``) that specifies which requests to apply the behavior to. When CloudFront receives a viewer request, the requested path is compared with path patterns in the order in which cache behaviors are listed in the distribution. You can optionally include a slash (``/``) at the beginning of the path pattern. For example, ``/images/*.jpg``. CloudFront behavior is the same with or without the leading ``/``. The path pattern for the default cache behavior is ``*`` and cannot be changed. If the request for an object does not match the path pattern for any cache behaviors, CloudFront applies the behavior in the default cache behavior. For more information, see [Path Pattern](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-web-values-specify.html#DownloadDistValuesPathPattern) in the *Amazon CloudFront Developer Guide*. |
| `realtime_log_config_arn` | `awscc.Arn (pattern: /^arn:(?:aws\|aws-cn\|aws-us-gov\|aws-iso\|aws-iso-b\|aws-iso-e\|aws-iso-f\|aws-eusc):[^:]+:.*$/ (Full), custom validator)` | No | The Amazon Resource Name (ARN) of the real-time log configuration that is attached to this cache behavior. For more information, see [Real-time logs](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/real-time-logs.html) in the *Amazon CloudFront Developer Guide*. |
| `response_headers_policy_id` | `String` | No | The identifier for a response headers policy. |
| `smooth_streaming` | `Bool` | No | This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. Indicates whether you want to distribute media files in the Microsoft Smooth Streaming format using the origin that is associated with this cache behavior. If so, specify ``true``; if not, specify ``false``. If you specify ``true`` for ``SmoothStreaming``, you can still distribute other content using this cache behavior if the content matches the value of ``PathPattern``. Default: false. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `target_origin_id` | `String` | Yes | The value of ``ID`` for the origin that you want CloudFront to route requests to when they match this cache behavior. |
| `trusted_key_groups` | List\<`String`\> (ordered) | No | A list of key groups that CloudFront can use to validate signed URLs or signed cookies. When a cache behavior contains trusted key groups, CloudFront requires signed URLs or signed cookies for all requests that match the cache behavior. The URLs or cookies must be signed with a private key whose corresponding public key is in the key group. The signed URL or cookie contains information about which public key CloudFront should use to verify the signature. For more information, see [Serving private content](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/PrivateContent.html) in the *Amazon CloudFront Developer Guide*. |
| `trusted_signers` | List\<`String`\> (ordered) | No | We recommend using ``TrustedKeyGroups`` instead of ``TrustedSigners``. This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. A list of AWS-account IDs whose public keys CloudFront can use to validate signed URLs or signed cookies. When a cache behavior contains trusted signers, CloudFront requires signed URLs or signed cookies for all requests that match the cache behavior. The URLs or cookies must be signed with the private key of a CloudFront key pair in the trusted signer's AWS-account. The signed URL or cookie contains information about which public key CloudFront should use to verify the signature. For more information, see [Serving private content](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/PrivateContent.html) in the *Amazon CloudFront Developer Guide*. |
| `viewer_protocol_policy` | [ViewerProtocolPolicy](#distribution_configcache_behaviorsviewer_protocol_policy-viewerprotocolpolicy) | Yes | The protocol that viewers can use to access the files in the origin specified by ``TargetOriginId`` when a request matches the path pattern in ``PathPattern``. You can specify the following options: + ``allow-all``: Viewers can use HTTP or HTTPS. + ``redirect-to-https``: If a viewer submits an HTTP request, CloudFront returns an HTTP status code of 301 (Moved Permanently) to the viewer along with the HTTPS URL. The viewer then resubmits the request using the new URL. + ``https-only``: If a viewer sends an HTTP request, CloudFront returns an HTTP status code of 403 (Forbidden). For more information about requiring the HTTPS protocol, see [Requiring HTTPS Between Viewers and CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-https-viewers-to-cloudfront.html) in the *Amazon CloudFront Developer Guide*. The only way to guarantee that viewers retrieve an object that was fetched from the origin using HTTPS is never to use any other protocol to fetch the object. If you have recently changed from HTTP to HTTPS, we recommend that you clear your objects' cache because cached objects are protocol agnostic. That means that an edge location will return an object from the cache regardless of whether the current request protocol matches the protocol used previously. For more information, see [Managing Cache Expiration](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/Expiration.html) in the *Amazon CloudFront Developer Guide*. |

### distribution_config.cache_behaviors.function_associations

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `event_type` | [EventType](#distribution_configcache_behaviorsfunction_associationsevent_type-eventtype) | No | The event type of the function, either ``viewer-request`` or ``viewer-response``. You cannot use origin-facing event types (``origin-request`` and ``origin-response``) with a CloudFront function. |
| `function_arn` | `awscc.Arn (pattern: /^arn:(?:aws\|aws-cn\|aws-us-gov\|aws-iso\|aws-iso-b\|aws-iso-e\|aws-iso-f\|aws-eusc):[^:]+:.*$/ (Full), custom validator)` | No | The Amazon Resource Name (ARN) of the function. |

### distribution_config.cache_behaviors.lambda_function_associations

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `event_type` | [EventType](#distribution_configcache_behaviorslambda_function_associationsevent_type-eventtype) | No | Specifies the event type that triggers a Lambda@Edge function invocation. You can specify the following values: + ``viewer-request``: The function executes when CloudFront receives a request from a viewer and before it checks to see whether the requested object is in the edge cache. + ``origin-request``: The function executes only when CloudFront sends a request to your origin. When the requested object is in the edge cache, the function doesn't execute. + ``origin-response``: The function executes after CloudFront receives a response from the origin and before it caches the object in the response. When the requested object is in the edge cache, the function doesn't execute. + ``viewer-response``: The function executes before CloudFront returns the requested object to the viewer. The function executes regardless of whether the object was already in the edge cache. If the origin returns an HTTP status code other than HTTP 200 (OK), the function doesn't execute. |
| `include_body` | `Bool` | No | A flag that allows a Lambda@Edge function to have read access to the body content. For more information, see [Accessing the Request Body by Choosing the Include Body Option](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/lambda-include-body-access.html) in the Amazon CloudFront Developer Guide. |
| `lambda_function_arn` | `awscc.Arn (pattern: /^arn:(?:aws\|aws-cn\|aws-us-gov\|aws-iso\|aws-iso-b\|aws-iso-e\|aws-iso-f\|aws-eusc):[^:]+:.*$/ (Full), custom validator)` | No | The ARN of the Lambda@Edge function. You must specify the ARN of a function version; you can't specify an alias or $LATEST. |

### distribution_config.cache_tag_config

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `header_name` | `String` | Yes | The name of the HTTP header that your origin includes in responses. CloudFront uses this header to extract cache tags. The header value must contain comma-separated tag values (for example, ``product:electronics, category:tv, brand:example``). |

### distribution_config.connection_function_association

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `id` | `String (len: 1..=64)` | Yes | The association's ID. |

### distribution_config.custom_error_responses

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `error_caching_min_ttl` | `Float` | No | The minimum amount of time, in seconds, that you want CloudFront to cache the HTTP status code specified in ``ErrorCode``. When this time period has elapsed, CloudFront queries your origin to see whether the problem that caused the error has been resolved and the requested object is now available. For more information, see [Customizing Error Responses](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/custom-error-pages.html) in the *Amazon CloudFront Developer Guide*. Default: 300. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `error_code` | `Int (one of: 400, 403, 404, 405, 414, 416, 500, 501, 502, 503, 504)` | Yes | The HTTP status code for which you want to specify a custom error page and/or a caching duration. |
| `response_code` | `Int` | No | The HTTP status code that you want CloudFront to return to the viewer along with the custom error page. There are a variety of reasons that you might want CloudFront to return a status code different from the status code that your origin returned to CloudFront, for example: + Some Internet devices (some firewalls and corporate proxies, for example) intercept HTTP 4xx and 5xx and prevent the response from being returned to the viewer. If you substitute ``200``, the response typically won't be intercepted. + If you don't care about distinguishing among different client errors or server errors, you can specify ``400`` or ``500`` as the ``ResponseCode`` for all 4xx or 5xx errors. + You might want to return a ``200`` status code (OK) and static website so your customers don't know that your website is down. If you specify a value for ``ResponseCode``, you must also specify a value for ``ResponsePagePath``. |
| `response_page_path` | `String` | No | The path to the custom error page that you want CloudFront to return to a viewer when your origin returns the HTTP status code specified by ``ErrorCode``, for example, ``/4xx-errors/403-forbidden.html``. If you want to store your objects and your custom error pages in different locations, your distribution must include a cache behavior for which the following is true: + The value of ``PathPattern`` matches the path to your custom error messages. For example, suppose you saved custom error pages for 4xx errors in an Amazon S3 bucket in a directory named ``/4xx-errors``. Your distribution must include a cache behavior for which the path pattern routes requests for your custom error pages to that location, for example, ``/4xx-errors/*``. + The value of ``TargetOriginId`` specifies the value of the ``ID`` element for the origin that contains your custom error pages. If you specify a value for ``ResponsePagePath``, you must also specify a value for ``ResponseCode``. We recommend that you store custom error pages in an Amazon S3 bucket. If you store custom error pages on an HTTP server and the server starts to return 5xx errors, CloudFront can't get the files that you want to return to viewers because the origin server is unavailable. |

### distribution_config.custom_origin

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `dns_name` | `String` | Yes | The domain name assigned to your CF distribution. |
| `http_port` | `Int` | No | The HTTP port that CF uses to connect to the origin. Specify the HTTP port that the origin listens on. Default: 80. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `https_port` | `Int` | No | The HTTPS port that CF uses to connect to the origin. Specify the HTTPS port that the origin listens on. Default: 443. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `origin_protocol_policy` | [OriginProtocolPolicy](#distribution_configcustom_originorigin_protocol_policy-originprotocolpolicy) | Yes | Specifies the protocol (HTTP or HTTPS) that CF uses to connect to the origin. |
| `origin_ssl_protocols` | List\<[OriginSslProtocols](#distribution_configcustom_originorigin_ssl_protocols-originsslprotocols)\> (ordered) | Yes | The minimum SSL/TLS protocol version that CF uses when communicating with your origin server over HTTPs. For more information, see [Minimum Origin SSL Protocol](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-web-values-specify.html#DownloadDistValuesOriginSSLProtocols) in the *Developer Guide*. |

### distribution_config.default_cache_behavior

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `allowed_methods` | List\<[AllowedMethods](#distribution_configdefault_cache_behaviorallowed_methods-allowedmethods)\> (items: 2..=7, unordered) | No | A complex type that controls which HTTP methods CloudFront processes and forwards to your Amazon S3 bucket or your custom origin. There are three choices: + CloudFront forwards only ``GET`` and ``HEAD`` requests. + CloudFront forwards only ``GET``, ``HEAD``, and ``OPTIONS`` requests. + CloudFront forwards ``GET, HEAD, OPTIONS, PUT, PATCH, POST``, and ``DELETE`` requests. If you pick the third choice, you may need to restrict access to your Amazon S3 bucket or to your custom origin so users can't perform operations that you don't want them to. For example, you might not want users to have permissions to delete objects from your origin. Default: ["GET","HEAD"]. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `cache_policy_id` | `String` | No | The unique identifier of the cache policy that is attached to the default cache behavior. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) or [Using the managed cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-managed-cache-policies.html) in the *Amazon CloudFront Developer Guide*. A ``DefaultCacheBehavior`` must include either a ``CachePolicyId`` or ``ForwardedValues``. We recommend that you use a ``CachePolicyId``. Default: "". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `cached_methods` | List\<[CachedMethods](#distribution_configdefault_cache_behaviorcached_methods-cachedmethods)\> (items: 2..=3, unordered) | No | A complex type that controls whether CloudFront caches the response to requests using the specified HTTP methods. There are two choices: + CloudFront caches responses to ``GET`` and ``HEAD`` requests. + CloudFront caches responses to ``GET``, ``HEAD``, and ``OPTIONS`` requests. If you pick the second choice for your Amazon S3 Origin, you may need to forward Access-Control-Request-Method, Access-Control-Request-Headers, and Origin headers for the responses to be cached correctly. Default: ["GET","HEAD"]. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `compress` | `Bool` | No | Whether you want CloudFront to automatically compress certain files for this cache behavior. If so, specify ``true``; if not, specify ``false``. For more information, see [Serving Compressed Files](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/ServingCompressedFiles.html) in the *Amazon CloudFront Developer Guide*. Default: false. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `default_ttl` | `Float` | No | This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. This field is deprecated. We recommend that you use the ``DefaultTTL`` field in a cache policy instead of this field. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) or [Using the managed cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-managed-cache-policies.html) in the *Amazon CloudFront Developer Guide*. The default amount of time that you want objects to stay in CloudFront caches before CloudFront forwards another request to your origin to determine whether the object has been updated. The value that you specify applies only when your origin does not add HTTP headers such as ``Cache-Control max-age``, ``Cache-Control s-maxage``, and ``Expires`` to objects. For more information, see [Managing How Long Content Stays in an Edge Cache (Expiration)](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/Expiration.html) in the *Amazon CloudFront Developer Guide*. Default: 86400. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `field_level_encryption_id` | `String` | No | The value of ``ID`` for the field-level encryption configuration that you want CloudFront to use for encrypting specific fields of data for the default cache behavior. Default: "". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `forwarded_values` | [Struct(ForwardedValues)](#forwarded_values) | No | This field is deprecated. We recommend that you use a cache policy or an origin request policy instead of this field. For more information, see [Working with policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/working-with-policies.html) in the *Amazon CloudFront Developer Guide*. If you want to include values in the cache key, use a cache policy. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) or [Using the managed cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-managed-cache-policies.html) in the *Amazon CloudFront Developer Guide*. If you want to send values to the origin but not include them in the cache key, use an origin request policy. For more information, see [Creating origin request policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-origin-requests.html#origin-request-create-origin-request-policy) or [Using the managed origin request policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-managed-origin-request-policies.html) in the *Amazon CloudFront Developer Guide*. A ``DefaultCacheBehavior`` must include either a ``CachePolicyId`` or ``ForwardedValues``. We recommend that you use a ``CachePolicyId``. A complex type that specifies how CloudFront handles query strings, cookies, and HTTP headers. |
| `function_associations` | List\<[Struct(FunctionAssociation)](#distribution_configdefault_cache_behaviorfunction_associations)\> (ordered) | No | A list of CloudFront functions that are associated with this cache behavior. Your functions must be published to the ``LIVE`` stage to associate them with a cache behavior. |
| `grpc_config` | [Struct(GrpcConfig)](#grpc_config) | No | The gRPC configuration for your cache behavior. |
| `lambda_function_associations` | List\<[Struct(LambdaFunctionAssociation)](#distribution_configdefault_cache_behaviorlambda_function_associations)\> (items: unbounded..=4, ordered) | No | A complex type that contains zero or more Lambda@Edge function associations for a cache behavior. |
| `max_ttl` | `Float` | No | This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. This field is deprecated. We recommend that you use the ``MaxTTL`` field in a cache policy instead of this field. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) or [Using the managed cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-managed-cache-policies.html) in the *Amazon CloudFront Developer Guide*. The maximum amount of time that you want objects to stay in CloudFront caches before CloudFront forwards another request to your origin to determine whether the object has been updated. The value that you specify applies only when your origin adds HTTP headers such as ``Cache-Control max-age``, ``Cache-Control s-maxage``, and ``Expires`` to objects. For more information, see [Managing How Long Content Stays in an Edge Cache (Expiration)](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/Expiration.html) in the *Amazon CloudFront Developer Guide*. Default: 31536000. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `min_ttl` | `Float` | No | This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. This field is deprecated. We recommend that you use the ``MinTTL`` field in a cache policy instead of this field. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) or [Using the managed cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-managed-cache-policies.html) in the *Amazon CloudFront Developer Guide*. The minimum amount of time that you want objects to stay in CloudFront caches before CloudFront forwards another request to your origin to determine whether the object has been updated. For more information, see [Managing How Long Content Stays in an Edge Cache (Expiration)](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/Expiration.html) in the *Amazon CloudFront Developer Guide*. You must specify ``0`` for ``MinTTL`` if you configure CloudFront to forward all headers to your origin (under ``Headers``, if you specify ``1`` for ``Quantity`` and ``*`` for ``Name``). Default: 0. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `origin_request_policy_id` | `String` | No | The unique identifier of the origin request policy that is attached to the default cache behavior. For more information, see [Creating origin request policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-origin-requests.html#origin-request-create-origin-request-policy) or [Using the managed origin request policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-managed-origin-request-policies.html) in the *Amazon CloudFront Developer Guide*. Default: "". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `realtime_log_config_arn` | `awscc.Arn (pattern: /^arn:(?:aws\|aws-cn\|aws-us-gov\|aws-iso\|aws-iso-b\|aws-iso-e\|aws-iso-f\|aws-eusc):[^:]+:.*$/ (Full), custom validator)` | No | The Amazon Resource Name (ARN) of the real-time log configuration that is attached to this cache behavior. For more information, see [Real-time logs](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/real-time-logs.html) in the *Amazon CloudFront Developer Guide*. Default: "". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `response_headers_policy_id` | `String` | No | The identifier for a response headers policy. Default: "". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `smooth_streaming` | `Bool` | No | This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. Indicates whether you want to distribute media files in the Microsoft Smooth Streaming format using the origin that is associated with this cache behavior. If so, specify ``true``; if not, specify ``false``. If you specify ``true`` for ``SmoothStreaming``, you can still distribute other content using this cache behavior if the content matches the value of ``PathPattern``. Default: false. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `target_origin_id` | `String` | Yes | The value of ``ID`` for the origin that you want CloudFront to route requests to when they use the default cache behavior. |
| `trusted_key_groups` | List\<`String`\> (ordered) | No | A list of key groups that CloudFront can use to validate signed URLs or signed cookies. When a cache behavior contains trusted key groups, CloudFront requires signed URLs or signed cookies for all requests that match the cache behavior. The URLs or cookies must be signed with a private key whose corresponding public key is in the key group. The signed URL or cookie contains information about which public key CloudFront should use to verify the signature. For more information, see [Serving private content](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/PrivateContent.html) in the *Amazon CloudFront Developer Guide*. |
| `trusted_signers` | List\<`String`\> (ordered) | No | We recommend using ``TrustedKeyGroups`` instead of ``TrustedSigners``. This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. A list of AWS-account IDs whose public keys CloudFront can use to validate signed URLs or signed cookies. When a cache behavior contains trusted signers, CloudFront requires signed URLs or signed cookies for all requests that match the cache behavior. The URLs or cookies must be signed with the private key of a CloudFront key pair in a trusted signer's AWS-account. The signed URL or cookie contains information about which public key CloudFront should use to verify the signature. For more information, see [Serving private content](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/PrivateContent.html) in the *Amazon CloudFront Developer Guide*. |
| `viewer_protocol_policy` | [ViewerProtocolPolicy](#distribution_configdefault_cache_behaviorviewer_protocol_policy-viewerprotocolpolicy) | Yes | The protocol that viewers can use to access the files in the origin specified by ``TargetOriginId`` when a request matches the path pattern in ``PathPattern``. You can specify the following options: + ``allow-all``: Viewers can use HTTP or HTTPS. + ``redirect-to-https``: If a viewer submits an HTTP request, CloudFront returns an HTTP status code of 301 (Moved Permanently) to the viewer along with the HTTPS URL. The viewer then resubmits the request using the new URL. + ``https-only``: If a viewer sends an HTTP request, CloudFront returns an HTTP status code of 403 (Forbidden). For more information about requiring the HTTPS protocol, see [Requiring HTTPS Between Viewers and CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/using-https-viewers-to-cloudfront.html) in the *Amazon CloudFront Developer Guide*. The only way to guarantee that viewers retrieve an object that was fetched from the origin using HTTPS is never to use any other protocol to fetch the object. If you have recently changed from HTTP to HTTPS, we recommend that you clear your objects' cache because cached objects are protocol agnostic. That means that an edge location will return an object from the cache regardless of whether the current request protocol matches the protocol used previously. For more information, see [Managing Cache Expiration](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/Expiration.html) in the *Amazon CloudFront Developer Guide*. |

### distribution_config.default_cache_behavior.function_associations

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `event_type` | [EventType](#distribution_configdefault_cache_behaviorfunction_associationsevent_type-eventtype) | No | The event type of the function, either ``viewer-request`` or ``viewer-response``. You cannot use origin-facing event types (``origin-request`` and ``origin-response``) with a CloudFront function. |
| `function_arn` | `awscc.Arn (pattern: /^arn:(?:aws\|aws-cn\|aws-us-gov\|aws-iso\|aws-iso-b\|aws-iso-e\|aws-iso-f\|aws-eusc):[^:]+:.*$/ (Full), custom validator)` | No | The Amazon Resource Name (ARN) of the function. |

### distribution_config.default_cache_behavior.lambda_function_associations

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `event_type` | [EventType](#distribution_configdefault_cache_behaviorlambda_function_associationsevent_type-eventtype) | No | Specifies the event type that triggers a Lambda@Edge function invocation. You can specify the following values: + ``viewer-request``: The function executes when CloudFront receives a request from a viewer and before it checks to see whether the requested object is in the edge cache. + ``origin-request``: The function executes only when CloudFront sends a request to your origin. When the requested object is in the edge cache, the function doesn't execute. + ``origin-response``: The function executes after CloudFront receives a response from the origin and before it caches the object in the response. When the requested object is in the edge cache, the function doesn't execute. + ``viewer-response``: The function executes before CloudFront returns the requested object to the viewer. The function executes regardless of whether the object was already in the edge cache. If the origin returns an HTTP status code other than HTTP 200 (OK), the function doesn't execute. |
| `include_body` | `Bool` | No | A flag that allows a Lambda@Edge function to have read access to the body content. For more information, see [Accessing the Request Body by Choosing the Include Body Option](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/lambda-include-body-access.html) in the Amazon CloudFront Developer Guide. |
| `lambda_function_arn` | `awscc.Arn (pattern: /^arn:(?:aws\|aws-cn\|aws-us-gov\|aws-iso\|aws-iso-b\|aws-iso-e\|aws-iso-f\|aws-eusc):[^:]+:.*$/ (Full), custom validator)` | No | The ARN of the Lambda@Edge function. You must specify the ARN of a function version; you can't specify an alias or $LATEST. |

### distribution_config.logging

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `bucket` | `String` | No | The Amazon S3 bucket to store the access logs in, for example, ``amzn-s3-demo-bucket.s3.amazonaws.com``. |
| `include_cookies` | `Bool` | No | Specifies whether you want CloudFront to include cookies in access logs, specify ``true`` for ``IncludeCookies``. If you choose to include cookies in logs, CloudFront logs all cookies regardless of how you configure the cache behaviors for this distribution. If you don't want to include cookies when you create a distribution or if you want to disable include cookies for an existing distribution, specify ``false`` for ``IncludeCookies``. Default: false. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `prefix` | `String` | No | An optional string that you want CloudFront to prefix to the access log ``filenames`` for this distribution, for example, ``myprefix/``. If you want to enable logging, but you don't want to specify a prefix, you still must include an empty ``Prefix`` element in the ``Logging`` element. Default: "". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |

### distribution_config.origin_groups

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `items` | List\<[Struct(OriginGroup)](#distribution_configorigin_groupsitems)\> (ordered) | No | The items (origin groups) in a distribution. |
| `quantity` | `Int` | Yes | The number of origin groups. |

### distribution_config.origin_groups.items

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `failover_criteria` | [Struct(OriginGroupFailoverCriteria)](#distribution_configorigin_groupsitemsfailover_criteria) | Yes | A complex type that contains information about the failover criteria for an origin group. |
| `id` | `String` | Yes | The origin group's ID. |
| `members` | [Struct(OriginGroupMembers)](#distribution_configorigin_groupsitemsmembers) | Yes | A complex type that contains information about the origins in an origin group. |
| `selection_criteria` | [OriginGroupSelectionCriteria](#distribution_configorigin_groupsitemsselection_criteria-origingroupselectioncriteria) | No | The selection criteria for the origin group. For more information, see [Create an origin group](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/high_availability_origin_failover.html#concept_origin_groups.creating) in the *Amazon CloudFront Developer Guide*. |

### distribution_config.origin_groups.items.failover_criteria

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `status_codes` | [Struct(StatusCodes)](#distribution_configorigin_groupsitemsfailover_criteriastatus_codes) | Yes | The status codes that, when returned from the primary origin, will trigger CloudFront to failover to the second origin. |

### distribution_config.origin_groups.items.failover_criteria.status_codes

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `items` | List\<`Int`\> (items: 1..unbounded, ordered) | Yes | The items (status codes) for an origin group. |
| `quantity` | `Int` | Yes | The number of status codes. |

### distribution_config.origin_groups.items.members

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `items` | List\<[Struct(OriginGroupMember)](#distribution_configorigin_groupsitemsmembersitems)\> (items: 2..=2, ordered) | Yes | Items (origins) in an origin group. |
| `quantity` | `Int` | Yes | The number of origins in an origin group. |

### distribution_config.origin_groups.items.members.items

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `origin_id` | `String` | Yes | The ID for an origin in an origin group. |

### distribution_config.origins

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `connection_attempts` | `Int (range: 1..=3)` | No | The number of times that CloudFront attempts to connect to the origin. The minimum number is 1, the maximum is 3, and the default (if you don't specify otherwise) is 3. For a custom origin (including an Amazon S3 bucket that's configured with static website hosting), this value also specifies the number of times that CloudFront attempts to get a response from the origin, in the case of an [Origin Response Timeout](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-web-values-specify.html#DownloadDistValuesOriginResponseTimeout). For more information, see [Origin Connection Attempts](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-web-values-specify.html#origin-connection-attempts) in the *Amazon CloudFront Developer Guide*. |
| `connection_timeout` | `Int (range: 1..=10)` | No | The number of seconds that CloudFront waits when trying to establish a connection to the origin. The minimum timeout is 1 second, the maximum is 10 seconds, and the default (if you don't specify otherwise) is 10 seconds. For more information, see [Origin Connection Timeout](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-web-values-specify.html#origin-connection-timeout) in the *Amazon CloudFront Developer Guide*. |
| `custom_origin_config` | [Struct(CustomOriginConfig)](#distribution_configoriginscustom_origin_config) | No | Use this type to specify an origin that is not an Amazon S3 bucket, with one exception. If the Amazon S3 bucket is configured with static website hosting, use this type. If the Amazon S3 bucket is not configured with static website hosting, use the ``S3OriginConfig`` type instead. |
| `domain_name` | `String` | Yes | The domain name for the origin. For more information, see [Origin Domain Name](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-web-values-specify.html#DownloadDistValuesDomainName) in the *Amazon CloudFront Developer Guide*. |
| `id` | `String` | Yes | A unique identifier for the origin. This value must be unique within the distribution. Use this value to specify the ``TargetOriginId`` in a ``CacheBehavior`` or ``DefaultCacheBehavior``. |
| `origin_access_control_id` | `String` | No | The unique identifier of an origin access control for this origin. For more information, see [Restricting access to an Amazon S3 origin](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/private-content-restricting-access-to-s3.html) in the *Amazon CloudFront Developer Guide*. |
| `origin_custom_headers` | List\<[Struct(OriginCustomHeader)](#distribution_configoriginsorigin_custom_headers)\> (ordered) | No | A list of HTTP header names and values that CloudFront adds to the requests that it sends to the origin. For more information, see [Adding Custom Headers to Origin Requests](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/add-origin-custom-headers.html) in the *Amazon CloudFront Developer Guide*. |
| `origin_path` | `String` | No | An optional path that CloudFront appends to the origin domain name when CloudFront requests content from the origin. For more information, see [Origin Path](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-web-values-specify.html#DownloadDistValuesOriginPath) in the *Amazon CloudFront Developer Guide*. Default: "". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `origin_shield` | [Struct(OriginShield)](#distribution_configoriginsorigin_shield) | No | CloudFront Origin Shield. Using Origin Shield can help reduce the load on your origin. For more information, see [Using Origin Shield](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/origin-shield.html) in the *Amazon CloudFront Developer Guide*. |
| `response_completion_timeout` | `Int` | No | The time (in seconds) that a request from CloudFront to the origin can stay open and wait for a response. If the complete response isn't received from the origin by this time, CloudFront ends the connection. The value for ``ResponseCompletionTimeout`` must be equal to or greater than the value for ``OriginReadTimeout``. If you don't set a value for ``ResponseCompletionTimeout``, CloudFront doesn't enforce a maximum value. For more information, see [Response completion timeout](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/DownloadDistValuesOrigin.html#response-completion-timeout) in the *Amazon CloudFront Developer Guide*. |
| `s3_origin_config` | [Struct(S3OriginConfig)](#distribution_configoriginss3_origin_config) | No | Use this type to specify an origin that is an Amazon S3 bucket that is not configured with static website hosting. To specify any other type of origin, including an Amazon S3 bucket that is configured with static website hosting, use the ``CustomOriginConfig`` type instead. |
| `vpc_origin_config` | [Struct(VpcOriginConfig)](#distribution_configoriginsvpc_origin_config) | No | The VPC origin configuration. |

### distribution_config.origins.custom_origin_config

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `http_port` | `Int` | No | The HTTP port that CloudFront uses to connect to the origin. Specify the HTTP port that the origin listens on. Default: 80. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `https_port` | `Int` | No | The HTTPS port that CloudFront uses to connect to the origin. Specify the HTTPS port that the origin listens on. Default: 443. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `ip_address_type` | [IpAddressType](#distribution_configoriginscustom_origin_configip_address_type-ipaddresstype) | No | Specifies which IP protocol CloudFront uses when connecting to your origin. If your origin uses both IPv4 and IPv6 protocols, you can choose ``dualstack`` to help optimize reliability. |
| `origin_keepalive_timeout` | `Int (range: 1..unbounded)` | No | Specifies how long, in seconds, CloudFront persists its connection to the origin. The minimum timeout is 1 second, the maximum is 120 seconds, and the default (if you don't specify otherwise) is 5 seconds. For more information, see [Keep-alive timeout (custom origins only)](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/DownloadDistValuesOrigin.html#DownloadDistValuesOriginKeepaliveTimeout) in the *Amazon CloudFront Developer Guide*. Default: 5. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `origin_mtls_config` | [Struct(OriginMtlsConfig)](#distribution_configoriginscustom_origin_configorigin_mtls_config) | No | Configures mutual TLS authentication between CloudFront and your origin server. |
| `origin_protocol_policy` | [OriginProtocolPolicy](#distribution_configoriginscustom_origin_configorigin_protocol_policy-originprotocolpolicy) | Yes | Specifies the protocol (HTTP or HTTPS) that CloudFront uses to connect to the origin. Valid values are: + ``http-only`` – CloudFront always uses HTTP to connect to the origin. + ``match-viewer`` – CloudFront connects to the origin using the same protocol that the viewer used to connect to CloudFront. + ``https-only`` – CloudFront always uses HTTPS to connect to the origin. |
| `origin_read_timeout` | `Int (range: 1..unbounded)` | No | Specifies how long, in seconds, CloudFront waits for a response from the origin. This is also known as the *origin response timeout*. The minimum timeout is 1 second, the maximum is 120 seconds, and the default (if you don't specify otherwise) is 30 seconds. For more information, see [Response timeout](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/DownloadDistValuesOrigin.html#DownloadDistValuesOriginResponseTimeout) in the *Amazon CloudFront Developer Guide*. Default: 30. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `origin_ssl_protocols` | List\<[OriginSslProtocols](#distribution_configoriginscustom_origin_configorigin_ssl_protocols-originsslprotocols)\> (ordered) | No | Specifies the minimum SSL/TLS protocol that CloudFront uses when connecting to your origin over HTTPS. Valid values include ``SSLv3``, ``TLSv1``, ``TLSv1.1``, and ``TLSv1.2``. For more information, see [Minimum Origin SSL Protocol](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/DownloadDistValuesOrigin.html#DownloadDistValuesOriginSSLProtocols) in the *Amazon CloudFront Developer Guide*. Default: ["TLSv1","SSLv3"]. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |

### distribution_config.origins.custom_origin_config.origin_mtls_config

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `client_certificate_arn` | `awscc.Arn (pattern: /^arn:(?:aws\|aws-cn\|aws-us-gov\|aws-iso\|aws-iso-b\|aws-iso-e\|aws-iso-f\|aws-eusc):[^:]+:.*$/ (Full), custom validator)` | Yes | The Amazon Resource Name (ARN) of the client certificate stored in AWS Certificate Manager (ACM) that CloudFront uses to authenticate with your origin using Mutual TLS. |

### distribution_config.origins.origin_custom_headers

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `header_name` | `String (len: unbounded..=256)` | Yes | The name of a header that you want CloudFront to send to your origin. For more information, see [Adding Custom Headers to Origin Requests](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/forward-custom-headers.html) in the *Amazon CloudFront Developer Guide*. |
| `header_value` | `String (len: unbounded..=1783)` | Yes | The value for the header that you specified in the ``HeaderName`` field. |

### distribution_config.origins.origin_shield

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `enabled` | `Bool` | No | A flag that specifies whether Origin Shield is enabled. When it's enabled, CloudFront routes all requests through Origin Shield, which can help protect your origin. When it's disabled, CloudFront might send requests directly to your origin from multiple edge locations or regional edge caches. |
| `origin_shield_region` | `awscc.Region (custom validator, DSL transform: HyphenToUnderscore)` | No | The AWS-Region for Origin Shield. Specify the AWS-Region that has the lowest latency to your origin. To specify a region, use the region code, not the region name. For example, specify the US East (Ohio) region as ``us-east-2``. When you enable CloudFront Origin Shield, you must specify the AWS-Region for Origin Shield. For the list of AWS-Regions that you can specify, and for help choosing the best Region for your origin, see [Choosing the for Origin Shield](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/origin-shield.html#choose-origin-shield-region) in the *Amazon CloudFront Developer Guide*. |

### distribution_config.origins.s3_origin_config

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `origin_access_identity` | `String (pattern: /^(?:origin-access-identity/cloudfront/[\s\S]+)?\z/ (Full))` | No | If you're using origin access control (OAC) instead of origin access identity, specify an empty ``OriginAccessIdentity`` element. For more information, see [Restricting access to an](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/private-content-restricting-access-to-origin.html) in the *Amazon CloudFront Developer Guide*. The CloudFront origin access identity to associate with the origin. Use an origin access identity to configure the origin so that viewers can *only* access objects in an Amazon S3 bucket through CloudFront. The format of the value is: ``origin-access-identity/cloudfront/ID-of-origin-access-identity`` The ``ID-of-origin-access-identity`` is the value that CloudFront returned in the ``ID`` element when you created the origin access identity. If you want viewers to be able to access objects using either the CloudFront URL or the Amazon S3 URL, specify an empty ``OriginAccessIdentity`` element. To delete the origin access identity from an existing distribution, update the distribution configuration and include an empty ``OriginAccessIdentity`` element. To replace the origin access identity, update the distribution configuration and specify the new origin access identity. For more information about the origin access identity, see [Serving Private Content through CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/PrivateContent.html) in the *Amazon CloudFront Developer Guide*. Default: "". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `origin_read_timeout` | `Int (range: 1..unbounded)` | No | Specifies how long, in seconds, CloudFront waits for a response from the origin. This is also known as the *origin response timeout*. The minimum timeout is 1 second, the maximum is 120 seconds, and the default (if you don't specify otherwise) is 30 seconds. For more information, see [Response timeout](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/DownloadDistValuesOrigin.html#DownloadDistValuesOriginResponseTimeout) in the *Amazon CloudFront Developer Guide*. Default: 30. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |

### distribution_config.origins.vpc_origin_config

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `origin_keepalive_timeout` | `Int (range: 1..unbounded)` | No | Specifies how long, in seconds, CloudFront persists its connection to the origin. The minimum timeout is 1 second, the maximum is 120 seconds, and the default (if you don't specify otherwise) is 5 seconds. For more information, see [Keep-alive timeout (custom origins only)](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/DownloadDistValuesOrigin.html#DownloadDistValuesOriginKeepaliveTimeout) in the *Amazon CloudFront Developer Guide*. Default: 5. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `origin_read_timeout` | `Int (range: 1..unbounded)` | No | Specifies how long, in seconds, CloudFront waits for a response from the origin. This is also known as the *origin response timeout*. The minimum timeout is 1 second, the maximum is 120 seconds, and the default (if you don't specify otherwise) is 30 seconds. For more information, see [Response timeout](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/DownloadDistValuesOrigin.html#DownloadDistValuesOriginResponseTimeout) in the *Amazon CloudFront Developer Guide*. Default: 30. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `owner_account_id` | `awscc.AccountId (pattern: /^[0-9]{12}$/ (Full), len: 12..=12)` | No | The account ID of the AWS-account that owns the VPC origin. |
| `vpc_origin_id` | `String` | Yes | The VPC origin ID. |

### distribution_config.restrictions

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `geo_restriction` | [Struct(GeoRestriction)](#distribution_configrestrictionsgeo_restriction) | Yes | A complex type that controls the countries in which your content is distributed. CF determines the location of your users using ``MaxMind`` GeoIP databases. To disable geo restriction, remove the [Restrictions](https://docs.aws.amazon.com/AWSCloudFormation/latest/UserGuide/aws-properties-cloudfront-distribution-distributionconfig.html#cfn-cloudfront-distribution-distributionconfig-restrictions) property from your stack template. |

### distribution_config.restrictions.geo_restriction

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `locations` | List\<`String (pattern: /^[A-Z]{2}\z/ (Full))`\> (ordered) | No | A complex type that contains a ``Location`` element for each country in which you want CloudFront either to distribute your content (``whitelist``) or not distribute your content (``blacklist``). The ``Location`` element is a two-letter, uppercase country code for a country that you want to include in your ``blacklist`` or ``whitelist``. Include one ``Location`` element for each country. CloudFront and ``MaxMind`` both use ``ISO 3166`` country codes. For the current list of countries and the corresponding codes, see ``ISO 3166-1-alpha-2`` code on the *International Organization for Standardization* website. You can also refer to the country list on the CloudFront console, which includes both country names and codes. |
| `restriction_type` | [RestrictionType](#distribution_configrestrictionsgeo_restrictionrestriction_type-restrictiontype) | Yes | The method that you want to use to restrict distribution of your content by country: + ``none``: No geo restriction is enabled, meaning access to content is not restricted by client geo location. + ``blacklist``: The ``Location`` elements specify the countries in which you don't want CloudFront to distribute your content. + ``whitelist``: The ``Location`` elements specify the countries in which you want CloudFront to distribute your content. |

### distribution_config.s3_origin

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `dns_name` | `String` | Yes | The domain name assigned to your CF distribution. |
| `origin_access_identity` | `String` | No | The CF origin access identity to associate with the distribution. Use an origin access identity to configure the distribution so that end users can only access objects in an S3 through CF. This property is legacy. We recommend that you use [OriginAccessControl](https://docs.aws.amazon.com/AWSCloudFormation/latest/UserGuide/aws-resource-cloudfront-originaccesscontrol.html) instead. Default: "". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |

### distribution_config.tenant_config

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `parameter_definitions` | List\<[Struct(ParameterDefinition)](#distribution_configtenant_configparameter_definitions)\> (ordered) | No |  |

### distribution_config.tenant_config.parameter_definitions

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `definition` | [Struct(Definition)](#distribution_configtenant_configparameter_definitionsdefinition) | Yes | The value that you assigned to the parameter. |
| `name` | `String (pattern: /^[a-zA-Z0-9_-]+\z/ (Full), len: 1..=128)` | Yes | The name of the parameter. |

### distribution_config.tenant_config.parameter_definitions.definition

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `string_schema` | [Struct(StringSchema)](#distribution_configtenant_configparameter_definitionsdefinitionstring_schema) | No |  |

### distribution_config.tenant_config.parameter_definitions.definition.string_schema

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `comment` | `String` | No |  |
| `default_value` | `String (len: 1..=256)` | No |  |
| `required` | `Bool` | Yes |  |

### distribution_config.viewer_certificate

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `acm_certificate_arn` | `awscc.Arn (pattern: /^arn:(?:aws\|aws-cn\|aws-us-gov\|aws-iso\|aws-iso-b\|aws-iso-e\|aws-iso-f\|aws-eusc):[^:]+:.*$/ (Full), custom validator)` | No | In CloudFormation, this field name is ``AcmCertificateArn``. Note the different capitalization. If the distribution uses ``Aliases`` (alternate domain names or CNAMEs) and the SSL/TLS certificate is stored in [(ACM)](https://docs.aws.amazon.com/acm/latest/userguide/acm-overview.html), provide the Amazon Resource Name (ARN) of the ACM certificate. CloudFront only supports ACM certificates in the US East (N. Virginia) Region (``us-east-1``). If you specify an ACM certificate ARN, you must also specify values for ``MinimumProtocolVersion`` and ``SSLSupportMethod``. (In CloudFormation, the field name is ``SslSupportMethod``. Note the different capitalization.) |
| `cloud_front_default_certificate` | `Bool` | No | If the distribution uses the CloudFront domain name such as ``d111111abcdef8.cloudfront.net``, set this field to ``true``. If the distribution uses ``Aliases`` (alternate domain names or CNAMEs), omit this field and specify values for the following fields: + ``AcmCertificateArn`` or ``IamCertificateId`` (specify a value for one, not both) + ``MinimumProtocolVersion`` + ``SslSupportMethod`` |
| `iam_certificate_id` | `String (len: unbounded..=32)` | No | This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see [Unsupported features for SaaS Manager for Amazon CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-config-options.html#unsupported-saas) in the *Amazon CloudFront Developer Guide*. In CloudFormation, this field name is ``IamCertificateId``. Note the different capitalization. If the distribution uses ``Aliases`` (alternate domain names or CNAMEs) and the SSL/TLS certificate is stored in [(IAM)](https://docs.aws.amazon.com/IAM/latest/UserGuide/id_credentials_server-certs.html), provide the ID of the IAM certificate. If you specify an IAM certificate ID, you must also specify values for ``MinimumProtocolVersion`` and ``SSLSupportMethod``. (In CloudFormation, the field name is ``SslSupportMethod``. Note the different capitalization.) |
| `minimum_protocol_version` | [MinimumProtocolVersion](#distribution_configviewer_certificateminimum_protocol_version-minimumprotocolversion) | No | If the distribution uses ``Aliases`` (alternate domain names or CNAMEs), specify the security policy that you want CloudFront to use for HTTPS connections with viewers. The security policy determines two settings: + The minimum SSL/TLS protocol that CloudFront can use to communicate with viewers. + The ciphers that CloudFront can use to encrypt the content that it returns to viewers. For more information, see [Security Policy](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/distribution-web-values-specify.html#DownloadDistValues-security-policy) and [Supported Protocols and Ciphers Between Viewers and CloudFront](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/secure-connections-supported-viewer-protocols-ciphers.html#secure-connections-supported-ciphers) in the *Amazon CloudFront Developer Guide*. On the CloudFront console, this setting is called *Security Policy*. When you're using SNI only (you set ``SSLSupportMethod`` to ``sni-only``), you must specify ``TLSv1`` or higher. (In CloudFormation, the field name is ``SslSupportMethod``. Note the different capitalization.) If the distribution uses the CloudFront domain name such as ``d111111abcdef8.cloudfront.net`` (you set ``CloudFrontDefaultCertificate`` to ``true``), CloudFront automatically sets the security policy to ``TLSv1`` regardless of the value that you set here. |
| `ssl_support_method` | [SslSupportMethod](#distribution_configviewer_certificatessl_support_method-sslsupportmethod) | No | In CloudFormation, this field name is ``SslSupportMethod``. Note the different capitalization. If the distribution uses ``Aliases`` (alternate domain names or CNAMEs), specify which viewers the distribution accepts HTTPS connections from. + ``sni-only`` – The distribution accepts HTTPS connections from only viewers that support [server name indication (SNI)](https://docs.aws.amazon.com/https://en.wikipedia.org/wiki/Server_Name_Indication). This is recommended. Most browsers and clients support SNI. + ``vip`` – The distribution accepts HTTPS connections from all viewers including those that don't support SNI. This is not recommended, and results in additional monthly charges from CloudFront. + ``static-ip`` - Do not specify this value unless your distribution has been enabled for this feature by the CloudFront team. If you have a use case that requires static IP addresses for a distribution, contact CloudFront through the [Center](https://docs.aws.amazon.com/support/home). If the distribution uses the CloudFront domain name such as ``d111111abcdef8.cloudfront.net``, don't set a value for this field. |

### distribution_config.viewer_mtls_config

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `mode` | [ViewerMtlsMode](#distribution_configviewer_mtls_configmode-viewermtlsmode) | No | The viewer mTLS mode. Default: "required". AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `trust_store_config` | [Struct(TrustStoreConfig)](#distribution_configviewer_mtls_configtrust_store_config) | No | The trust store configuration associated with the viewer mTLS configuration. |

### distribution_config.viewer_mtls_config.trust_store_config

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `advertise_trust_store_ca_names` | `Bool` | No | The configuration to use to advertise trust store CA names. |
| `ignore_certificate_expiry` | `Bool` | No | The configuration to use to ignore certificate expiration. |
| `trust_store_id` | `String` | Yes | The trust store ID. |

### forwarded_values

Used by: `distribution_config.cache_behaviors.forwarded_values`, `distribution_config.default_cache_behavior.forwarded_values`

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `cookies` | [Struct(Cookies)](#forwarded_valuescookies) | No | This field is deprecated. We recommend that you use a cache policy or an origin request policy instead of this field. If you want to include cookies in the cache key, use a cache policy. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) in the *Amazon CloudFront Developer Guide*. If you want to send cookies to the origin but not include them in the cache key, use an origin request policy. For more information, see [Creating origin request policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-origin-requests.html#origin-request-create-origin-request-policy) in the *Amazon CloudFront Developer Guide*. A complex type that specifies whether you want CloudFront to forward cookies to the origin and, if so, which ones. For more information about forwarding cookies to the origin, see [How CloudFront Forwards, Caches, and Logs Cookies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/Cookies.html) in the *Amazon CloudFront Developer Guide*. Default: {"Forward":"none"}. AWS applies the server default; pinned carina-core cannot apply nested field defaults. |
| `headers` | List\<`String`\> (ordered) | No | This field is deprecated. We recommend that you use a cache policy or an origin request policy instead of this field. If you want to include headers in the cache key, use a cache policy. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) in the *Amazon CloudFront Developer Guide*. If you want to send headers to the origin but not include them in the cache key, use an origin request policy. For more information, see [Creating origin request policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-origin-requests.html#origin-request-create-origin-request-policy) in the *Amazon CloudFront Developer Guide*. A complex type that specifies the ``Headers``, if any, that you want CloudFront to forward to the origin for this cache behavior (whitelisted headers). For the headers that you specify, CloudFront also caches separate versions of a specified object that is based on the header values in viewer requests. For more information, see [Caching Content Based on Request Headers](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/header-caching.html) in the *Amazon CloudFront Developer Guide*. |
| `query_string` | `Bool` | Yes | This field is deprecated. We recommend that you use a cache policy or an origin request policy instead of this field. If you want to include query strings in the cache key, use a cache policy. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) in the *Amazon CloudFront Developer Guide*. If you want to send query strings to the origin but not include them in the cache key, use an origin request policy. For more information, see [Creating origin request policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-origin-requests.html#origin-request-create-origin-request-policy) in the *Amazon CloudFront Developer Guide*. Indicates whether you want CloudFront to forward query strings to the origin that is associated with this cache behavior and cache based on the query string parameters. CloudFront behavior depends on the value of ``QueryString`` and on the values that you specify for ``QueryStringCacheKeys``, if any: If you specify true for ``QueryString`` and you don't specify any values for ``QueryStringCacheKeys``, CloudFront forwards all query string parameters to the origin and caches based on all query string parameters. Depending on how many query string parameters and values you have, this can adversely affect performance because CloudFront must forward more requests to the origin. If you specify true for ``QueryString`` and you specify one or more values for ``QueryStringCacheKeys``, CloudFront forwards all query string parameters to the origin, but it only caches based on the query string parameters that you specify. If you specify false for ``QueryString``, CloudFront doesn't forward any query string parameters to the origin, and doesn't cache based on query string parameters. For more information, see [Configuring CloudFront to Cache Based on Query String Parameters](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/QueryStringParameters.html) in the *Amazon CloudFront Developer Guide*. |
| `query_string_cache_keys` | List\<`String`\> (ordered) | No | This field is deprecated. We recommend that you use a cache policy or an origin request policy instead of this field. If you want to include query strings in the cache key, use a cache policy. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) in the *Amazon CloudFront Developer Guide*. If you want to send query strings to the origin but not include them in the cache key, use an origin request policy. For more information, see [Creating origin request policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-origin-requests.html#origin-request-create-origin-request-policy) in the *Amazon CloudFront Developer Guide*. A complex type that contains information about the query string parameters that you want CloudFront to use for caching for this cache behavior. |

### forwarded_values.cookies

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `forward` | [Forward](#forwarded_valuescookiesforward-forward) | Yes | This field is deprecated. We recommend that you use a cache policy or an origin request policy instead of this field. If you want to include cookies in the cache key, use a cache policy. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) in the *Amazon CloudFront Developer Guide*. If you want to send cookies to the origin but not include them in the cache key, use origin request policy. For more information, see [Creating origin request policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-origin-requests.html#origin-request-create-origin-request-policy) in the *Amazon CloudFront Developer Guide*. Specifies which cookies to forward to the origin for this cache behavior: all, none, or the list of cookies specified in the ``WhitelistedNames`` complex type. Amazon S3 doesn't process cookies. When the cache behavior is forwarding requests to an Amazon S3 origin, specify none for the ``Forward`` element. |
| `whitelisted_names` | List\<`String`\> (ordered) | No | This field is deprecated. We recommend that you use a cache policy or an origin request policy instead of this field. If you want to include cookies in the cache key, use a cache policy. For more information, see [Creating cache policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-the-cache-key.html#cache-key-create-cache-policy) in the *Amazon CloudFront Developer Guide*. If you want to send cookies to the origin but not include them in the cache key, use an origin request policy. For more information, see [Creating origin request policies](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/controlling-origin-requests.html#origin-request-create-origin-request-policy) in the *Amazon CloudFront Developer Guide*. Required if you specify ``whitelist`` for the value of ``Forward``. A complex type that specifies how many different cookies you want CloudFront to forward to the origin for this cache behavior and, if you want to forward selected cookies, the names of those cookies. If you specify ``all`` or ``none`` for the value of ``Forward``, omit ``WhitelistedNames``. If you change the value of ``Forward`` from ``whitelist`` to ``all`` or ``none`` and you don't delete the ``WhitelistedNames`` element and its child elements, CloudFront deletes them automatically. For the current limit on the number of cookie names that you can whitelist for each cache behavior, see [CloudFront Limits](https://docs.aws.amazon.com/general/latest/gr/xrefaws_service_limits.html#limits_cloudfront) in the *General Reference*. |

### grpc_config

Used by: `distribution_config.cache_behaviors.grpc_config`, `distribution_config.default_cache_behavior.grpc_config`

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `enabled` | `Bool` | Yes | Enables your CloudFront distribution to receive gRPC requests and to proxy them directly to your origins. |

## Attribute Reference

### `domain_name`

- **Type:** `DomainName (custom validator)`



### `id`

- **Type:** `String`



### `arn`

- **Type:** `awscc.cloudfront.Distribution.Arn (pattern: /^arn:(?:aws|aws-cn|aws-us-gov|aws-iso|aws-iso-b|aws-iso-e|aws-iso-f|aws-eusc):cloudfront::[^:]*:distribution/.+$/ (Full), custom validator)`

The ARN of the CloudFront distribution. Synthesized by the provider from the distribution id; CloudFront's CloudFormation type does not expose ARN through the Cloud Control API.

## AWS API narrowings

These fields are narrower than or equal to CFN. Input rules combine documented AWS domains, recorded live observations, and Carina canonical spellings for stable state comparison. A canonical DSL spelling does not claim AWS rejects other spellings. Attaching a type name adds no structural constraints. Field names below use CFN spelling.

| CFN field | Relation to CFN | Evidence URL | Verbatim quote / exact observation | Checked / observed |
| --- | --- | --- | --- | --- |
| `/definitions/CacheBehavior/properties/AllowedMethods` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_AllowedMethods.html) | ` Valid Values: GET \| HEAD \| POST \| PUT \| PATCH \| OPTIONS \| DELETE `<br>` The number of HTTP methods that you want CloudFront to forward to your origin. Valid values are 2 (for GET and HEAD requests), 3 (for GET, HEAD, and OPTIONS requests) and 7 (for GET, HEAD, OPTIONS, PUT, PATCH, POST, and DELETE requests). ` | 2026-11-07 |
| `/definitions/CacheBehavior/properties/CachedMethods` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_CachedMethods.html) | ` A complex type that contains the HTTP methods that you want CloudFront to cache responses to. Valid values for CachedMethods include GET, HEAD, and OPTIONS, depending on which caching option you choose. For more information, see the preceding section. `<br>` The number of HTTP methods for which you want CloudFront to cache responses. Valid values are 2 (for caching responses to GET and HEAD requests) and 3 (for caching responses to GET, HEAD, and OPTIONS requests). ` | 2026-11-07 |
| `/definitions/CacheBehavior/properties/LambdaFunctionAssociations` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_LambdaFunctionAssociations.html) | ` If you want to invoke one or more Lambda@Edge functions triggered by requests that match the PathPattern of the cache behavior, specify the applicable values for Quantity and Items. Note that there can be up to 4 LambdaFunctionAssociation items in this list (one for each possible value of EventType) and each EventType can be associated with only one function. ` | 2026-11-07 |
| `/definitions/ConnectionFunctionAssociation/properties/Id` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_ConnectionFunctionAssociation.html#cloudfront-Type-ConnectionFunctionAssociation-Id) | ` The association's ID. `<br>` Length Constraints: Minimum length of 1. Maximum length of 64. ` | 2026-11-07 |
| `/definitions/Cookies/properties/Forward` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_CookiePreference.html#cloudfront-Type-CookiePreference-Forward) | ` This field is deprecated. We recommend that you use a cache policy or an origin request policy instead of this field. `<br>` If you want to include cookies in the cache key, use a cache policy. For more information, see Creating cache policies in the Amazon CloudFront Developer Guide. `<br>` If you want to send cookies to the origin but not include them in the cache key, use origin request policy. For more information, see Creating origin request policies in the Amazon CloudFront Developer Guide. `<br>` Specifies which cookies to forward to the origin for this cache behavior: all, none, or the list of cookies specified in the WhitelistedNames complex type. `<br>` Amazon S3 doesn't process cookies. When the cache behavior is forwarding requests to an Amazon S3 origin, specify none for the Forward element. `<br>` Valid Values: none \| whitelist \| all ` | 2026-11-07 |
| `/definitions/CustomErrorResponse/properties/ErrorCode` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/creating-custom-error-pages.html) | ` The HTTP status codes for which CloudFront can return a custom error page include the following: `<br>` 400, 403, 404, 405, 414, 416 `<br>` 500, 501, 502, 503, 504 ` | 2026-11-07 |
| `/definitions/CustomOriginConfig/properties/OriginKeepaliveTimeout` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_CustomOriginConfig.html#cloudfront-Type-CustomOriginConfig-OriginKeepaliveTimeout) | ` Specifies how long, in seconds, CloudFront persists its connection to the origin. The minimum timeout is 1 second, the maximum is 300 seconds, and the default (if you don't specify otherwise) is 5 seconds. `<br>` For more information, see Keep-alive timeout (custom origins only) in the Amazon CloudFront Developer Guide. ` | 2026-11-07 |
| `/definitions/CustomOriginConfig/properties/OriginReadTimeout` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_CustomOriginConfig.html#cloudfront-Type-CustomOriginConfig-OriginReadTimeout) | ` Specifies how long, in seconds, CloudFront waits for a response from the origin. This is also known as the origin response timeout. The minimum timeout is 1 second, the maximum is 120 seconds, and the default (if you don't specify otherwise) is 30 seconds. `<br>` For more information, see Response timeout in the Amazon CloudFront Developer Guide. ` | 2026-11-07 |
| `/definitions/CustomOriginConfig/properties/OriginSSLProtocols` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_OriginSslProtocols.html#cloudfront-Type-OriginSslProtocols-Items) | ` A list that contains allowed SSL/TLS protocols for this distribution. `<br>` Valid Values: SSLv3 \| TLSv1 \| TLSv1.1 \| TLSv1.2 ` | 2026-11-07 |
| `/definitions/DefaultCacheBehavior/properties/AllowedMethods` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_AllowedMethods.html) | ` Valid Values: GET \| HEAD \| POST \| PUT \| PATCH \| OPTIONS \| DELETE `<br>` The number of HTTP methods that you want CloudFront to forward to your origin. Valid values are 2 (for GET and HEAD requests), 3 (for GET, HEAD, and OPTIONS requests) and 7 (for GET, HEAD, OPTIONS, PUT, PATCH, POST, and DELETE requests). ` | 2026-11-07 |
| `/definitions/DefaultCacheBehavior/properties/CachedMethods` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_CachedMethods.html) | ` A complex type that contains the HTTP methods that you want CloudFront to cache responses to. Valid values for CachedMethods include GET, HEAD, and OPTIONS, depending on which caching option you choose. For more information, see the preceding section. `<br>` The number of HTTP methods for which you want CloudFront to cache responses. Valid values are 2 (for caching responses to GET and HEAD requests) and 3 (for caching responses to GET, HEAD, and OPTIONS requests). ` | 2026-11-07 |
| `/definitions/DefaultCacheBehavior/properties/LambdaFunctionAssociations` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_LambdaFunctionAssociations.html) | ` If you want to invoke one or more Lambda@Edge functions triggered by requests that match the PathPattern of the cache behavior, specify the applicable values for Quantity and Items. Note that there can be up to 4 LambdaFunctionAssociation items in this list (one for each possible value of EventType) and each EventType can be associated with only one function. ` | 2026-11-07 |
| `/definitions/DistributionConfig/properties/DefaultRootObject` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_DistributionConfig.html#cloudfront-Type-DistributionConfig-DefaultRootObject) | ` When a viewer requests the root URL for your distribution, the default root object is the object that you want CloudFront to request from your origin. For example, if your root URL is https://www.example.com, you can specify CloudFront to return the index.html file as the default root object. You can specify a default root object so that viewers see a specific file or object, instead of another object in your distribution (for example, https://www.example.com/product-description.html). A default root object avoids exposing the contents of your distribution. `<br>` You can specify the object name or a path to the object name (for example, index.html or exampleFolderName/index.html). Your string can't begin with a forward slash (/). Only specify the object name or the path to the object. `<br>` If you don't want to specify a default root object when you create a distribution, include an empty DefaultRootObject element. `<br>` To delete the default root object from an existing distribution, update the distribution configuration and include an empty DefaultRootObject element. `<br>` To replace the default root object, update the distribution configuration and specify the new object. `<br>` For more information about the default root object, see Specify a default root object in the Amazon CloudFront Developer Guide. ` | 2026-11-07 |
| `/definitions/DistributionConfig/properties/HttpVersion` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_DistributionConfig.html#cloudfront-Type-DistributionConfig-HttpVersion) | ` (Optional) Specify the HTTP version(s) that you want viewers to use to communicate with CloudFront. The default value for new web distributions is http2. Viewers that don't support HTTP/2 automatically use an earlier HTTP version. `<br>` For viewers and CloudFront to use HTTP/2, viewers must support TLSv1.2 or later, and must support Server Name Indication (SNI). `<br>` For viewers and CloudFront to use HTTP/3, viewers must support TLSv1.3 and Server Name Indication (SNI). CloudFront supports HTTP/3 connection migration to allow the viewer to switch networks without losing connection. For more information about connection migration, see Connection Migration at RFC 9000. For more information about supported TLSv1.3 ciphers, see Supported protocols and ciphers between viewers and CloudFront. `<br>` Valid Values: http1.1 \| http2 \| http3 \| http2and3 ` | 2026-11-07 |
| `/definitions/DistributionConfig/properties/Origins` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_Origins.html#cloudfront-Type-Origins-Items) | ` A list of origins. `<br>` Array Members: Minimum number of 1 item. ` | 2026-11-07 |
| `/definitions/DistributionConfig/properties/PriceClass` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_DistributionConfig.html#cloudfront-Type-DistributionConfig-PriceClass) | ` This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see Unsupported features for SaaS Manager for Amazon CloudFront in the Amazon CloudFront Developer Guide. `<br>` The price class that corresponds with the maximum price that you want to pay for CloudFront service. If you specify PriceClass_All, CloudFront responds to requests for your objects from all CloudFront edge locations. `<br>` If you specify a price class other than PriceClass_All, CloudFront serves your objects from the CloudFront edge location that has the lowest latency among the edge locations in your price class. Viewers who are in or near regions that are excluded from your specified price class may encounter slower performance. `<br>` For more information about price classes, see Choosing the Price Class for a CloudFront Distribution in the Amazon CloudFront Developer Guide. For information about CloudFront pricing, including how price classes (such as Price Class 100) map to CloudFront regions, see Amazon CloudFront Pricing. `<br>` Valid Values: PriceClass_100 \| PriceClass_200 \| PriceClass_All \| None ` | 2026-11-07 |
| `/definitions/GeoRestriction/properties/Locations` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_GeoRestriction.html#cloudfront-Type-GeoRestriction-Items) | ` A complex type that contains a Location element for each country in which you want CloudFront either to distribute your content (whitelist) or not distribute your content (blacklist). `<br>` The Location element is a two-letter, uppercase country code for a country that you want to include in your blacklist or whitelist. Include one Location element for each country. `<br>` CloudFront and MaxMind both use ISO 3166 country codes. For the current list of countries and the corresponding codes, see ISO 3166-1-alpha-2 code on the International Organization for Standardization website. You can also refer to the country list on the CloudFront console, which includes both country names and codes. ` | 2026-11-07 |
| `/definitions/LegacyCustomOrigin/properties/OriginProtocolPolicy` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_CustomOriginConfig.html#cloudfront-Type-CustomOriginConfig-OriginProtocolPolicy) | ` Specifies the protocol (HTTP or HTTPS) that CloudFront uses to connect to the origin. Valid values are: `<br>` http-only – CloudFront always uses HTTP to connect to the origin. `<br>` match-viewer – CloudFront connects to the origin using the same protocol that the viewer used to connect to CloudFront. `<br>` https-only – CloudFront always uses HTTPS to connect to the origin. `<br>` Valid Values: http-only \| match-viewer \| https-only ` | 2026-11-07 |
| `/definitions/LegacyCustomOrigin/properties/OriginSSLProtocols` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_OriginSslProtocols.html#cloudfront-Type-OriginSslProtocols-Items) | ` A list that contains allowed SSL/TLS protocols for this distribution. `<br>` Valid Values: SSLv3 \| TLSv1 \| TLSv1.1 \| TLSv1.2 ` | 2026-11-07 |
| `/definitions/Origin/properties/ConnectionAttempts` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_Origin.html#cloudfront-Type-Origin-ConnectionAttempts) | ` The number of times that CloudFront attempts to connect to the origin. The minimum number is 1, the maximum is 3, and the default (if you don't specify otherwise) is 3. `<br>` For a custom origin (including an Amazon S3 bucket that's configured with static website hosting), this value also specifies the number of times that CloudFront attempts to get a response from the origin, in the case of an Origin Response Timeout. `<br>` For more information, see Origin Connection Attempts in the Amazon CloudFront Developer Guide. ` | 2026-11-07 |
| `/definitions/Origin/properties/ConnectionTimeout` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_Origin.html#cloudfront-Type-Origin-ConnectionTimeout) | ` The number of seconds that CloudFront waits when trying to establish a connection to the origin. The minimum timeout is 1 second, the maximum is 10 seconds, and the default (if you don't specify otherwise) is 10 seconds. `<br>` For more information, see Origin Connection Timeout in the Amazon CloudFront Developer Guide. ` | 2026-11-07 |
| `/definitions/OriginCustomHeader/properties/HeaderName` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/cloudfront-limits.html) | ` Custom headers: maximum length of a header name 256 characters ` | 2026-11-07 |
| `/definitions/OriginCustomHeader/properties/HeaderValue` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/cloudfront-limits.html) | ` Custom headers: maximum length of a header value 1,783 characters ` | 2026-11-07 |
| `/definitions/OriginGroupMembers/properties/Items` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_OriginGroupMembers.html#cloudfront-Type-OriginGroupMembers-Items) | ` Items (origins) in an origin group. `<br>` Array Members: Fixed number of 2 items. ` | 2026-11-07 |
| `/definitions/ParameterDefinition/properties/Name` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_ParameterDefinition.html#cloudfront-Type-ParameterDefinition-Name) | ` The name of the parameter. `<br>` Length Constraints: Minimum length of 1. Maximum length of 128. `<br>` Pattern: [a-zA-Z0-9-_]+ ` | 2026-11-07 |
| `/definitions/S3OriginConfig/properties/OriginAccessIdentity` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_S3OriginConfig.html#cloudfront-Type-S3OriginConfig-OriginAccessIdentity) | ` If you're using origin access control (OAC) instead of origin access identity, specify an empty OriginAccessIdentity element. For more information, see Restricting access to an AWS in the Amazon CloudFront Developer Guide. `<br>` The CloudFront origin access identity to associate with the origin. Use an origin access identity to configure the origin so that viewers can only access objects in an Amazon S3 bucket through CloudFront. The format of the value is: `<br>` origin-access-identity/cloudfront/ID-of-origin-access-identity `<br>` The ID-of-origin-access-identity is the value that CloudFront returned in the ID element when you created the origin access identity. `<br>` If you want viewers to be able to access objects using either the CloudFront URL or the Amazon S3 URL, specify an empty OriginAccessIdentity element. `<br>` To delete the origin access identity from an existing distribution, update the distribution configuration and include an empty OriginAccessIdentity element. `<br>` To replace the origin access identity, update the distribution configuration and specify the new origin access identity. `<br>` For more information about the origin access identity, see Serving Private Content through CloudFront in the Amazon CloudFront Developer Guide. ` | 2026-11-07 |
| `/definitions/S3OriginConfig/properties/OriginReadTimeout` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_S3OriginConfig.html#cloudfront-Type-S3OriginConfig-OriginReadTimeout) | ` Specifies how long, in seconds, CloudFront waits for a response from the origin. This is also known as the origin response timeout. The minimum timeout is 1 second, the maximum is 120 seconds, and the default (if you don't specify otherwise) is 30 seconds. `<br>` For more information, see Response timeout in the Amazon CloudFront Developer Guide. ` | 2026-11-07 |
| `/definitions/StatusCodes/properties/Items` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_StatusCodes.html#cloudfront-Type-StatusCodes-Items) | ` The items (status codes) for an origin group. `<br>` Array Members: Minimum number of 1 item. ` | 2026-11-07 |
| `/definitions/StringSchema/properties/DefaultValue` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_StringSchemaConfig.html#cloudfront-Type-StringSchemaConfig-DefaultValue) | ` The default value of the parameter. `<br>` Length Constraints: Minimum length of 1. Maximum length of 256. ` | 2026-11-07 |
| `/definitions/ViewerCertificate/properties/IamCertificateId` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_ViewerCertificate.html#cloudfront-Type-ViewerCertificate-IAMCertificateId) | ` This field only supports standard distributions. You can't specify this field for multi-tenant distributions. For more information, see Unsupported features for SaaS Manager for Amazon CloudFront in the Amazon CloudFront Developer Guide. `<br>` In CloudFormation, this field name is IamCertificateId. Note the different capitalization. `<br>` If the distribution uses Aliases (alternate domain names or CNAMEs) and the SSL/TLS certificate is stored in AWS Identity and Access Management (IAM), provide the ID of the IAM certificate. `<br>` If you specify an IAM certificate ID, you must also specify values for MinimumProtocolVersion and SSLSupportMethod. (In CloudFormation, the field name is SslSupportMethod. Note the different capitalization.) `<br>` Length Constraints: Minimum length of 0. Maximum length of 32. ` | 2026-11-07 |
| `/definitions/ViewerCertificate/properties/MinimumProtocolVersion` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_ViewerCertificate.html#cloudfront-Type-ViewerCertificate-MinimumProtocolVersion) | ` If the distribution uses Aliases (alternate domain names or CNAMEs), specify the security policy that you want CloudFront to use for HTTPS connections with viewers. The security policy determines two settings: `<br>` The minimum SSL/TLS protocol that CloudFront can use to communicate with viewers. `<br>` The ciphers that CloudFront can use to encrypt the content that it returns to viewers. `<br>` For more information, see Security Policy and Supported Protocols and Ciphers Between Viewers and CloudFront in the Amazon CloudFront Developer Guide. `<br>` On the CloudFront console, this setting is called Security Policy. `<br>` When you're using SNI only (you set SSLSupportMethod to sni-only), you must specify TLSv1 or higher. (In CloudFormation, the field name is SslSupportMethod. Note the different capitalization.) `<br>` If the distribution uses the CloudFront domain name such as d111111abcdef8.cloudfront.net (you set CloudFrontDefaultCertificate to true), CloudFront automatically sets the security policy to TLSv1 regardless of the value that you set here. `<br>` Valid Values: SSLv3 \| TLSv1 \| TLSv1_2016 \| TLSv1.1_2016 \| TLSv1.2_2018 \| TLSv1.2_2019 \| TLSv1.2_2021 \| TLSv1.3_2025 \| TLSv1.2_2025 ` | 2026-11-07 |
| `/definitions/VpcOriginConfig/properties/OriginKeepaliveTimeout` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_VpcOriginConfig.html#cloudfront-Type-VpcOriginConfig-OriginKeepaliveTimeout) | ` Specifies how long, in seconds, CloudFront persists its connection to the origin. The minimum timeout is 1 second, the maximum is 300 seconds, and the default (if you don't specify otherwise) is 5 seconds. `<br>` For more information, see Keep-alive timeout (custom origins only) in the Amazon CloudFront Developer Guide. ` | 2026-11-07 |
| `/definitions/VpcOriginConfig/properties/OriginReadTimeout` | Subset: CFN ∩ reviewed input domain | [Source record](https://docs.aws.amazon.com/cloudfront/latest/APIReference/API_VpcOriginConfig.html#cloudfront-Type-VpcOriginConfig-OriginReadTimeout) | ` Specifies how long, in seconds, CloudFront waits for a response from the origin. This is also known as the origin response timeout. The minimum timeout is 1 second, the maximum is 120 seconds, and the default (if you don't specify otherwise) is 30 seconds. `<br>` For more information, see Response timeout in the Amazon CloudFront Developer Guide. ` | 2026-11-07 |

