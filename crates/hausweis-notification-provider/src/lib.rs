//! Provider-neutral outbound email contract for hAusWeis.
//!
//! Implementations adapt this contract to a provider's HTTP API or SMTP transport.
//! Provider credentials, request formats, response bodies and SDK types must stay
//! inside the implementation and never leak into this crate.

use std::{future::Future, pin::Pin, time::Duration};

/// An outbound email after domain templates have been rendered.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EmailMessage {
    /// Stable identifier used as the provider idempotency key where supported.
    pub idempotency_key: String,
    /// Sender mailbox address (must be verified with the provider).
    pub from: String,
    /// Optional display name for the sender.
    pub from_name: Option<String>,
    pub to: String,
    pub subject: String,
    pub text_body: Option<String>,
    pub html_body: Option<String>,
}

/// Provider acknowledgement. It means accepted by the provider, not delivered
/// to the recipient's mailbox. The reference may identify a job or message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SendReceipt {
    pub provider_reference: Option<String>,
}

/// Normalized failure categories used by the worker's retry/dead-letter policy.
/// Do not store raw provider response bodies or credentials in these errors.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProviderErrorKind {
    /// Temporary network/provider failure; retry after the supplied delay.
    Transient { retry_after: Option<Duration> },
    /// Provider throttling; retry no earlier than the supplied delay.
    RateLimited { retry_after: Option<Duration> },
    /// The request or recipient is permanently invalid.
    Permanent,
    /// Authentication/configuration failure; operator intervention is required.
    Configuration,
    /// No concrete provider has been configured.
    NotConfigured,
}

/// Sanitized provider error safe for logs and queue state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProviderError {
    pub kind: ProviderErrorKind,
    /// Stable, implementation-defined diagnostic code; never a raw response body.
    pub code: Option<String>,
}

impl ProviderError {
    pub fn new(kind: ProviderErrorKind, code: Option<String>) -> Self {
        Self { kind, code }
    }

    pub fn is_retryable(&self) -> bool {
        matches!(
            &self.kind,
            ProviderErrorKind::Transient { .. } | ProviderErrorKind::RateLimited { .. }
        )
    }
}

/// Object-safe async provider API. A concrete adapter can be selected at runtime
/// without exposing its SDK or wire protocol to the Notification Worker.
pub trait EmailProvider: Send + Sync {
    fn send<'a>(
        &'a self,
        message: &'a EmailMessage,
    ) -> Pin<Box<dyn Future<Output = Result<SendReceipt, ProviderError>> + Send + 'a>>;
}

/// Fail-closed placeholder used until a real provider adapter is configured.
/// It never pretends that a message was sent.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnconfiguredEmailProvider;

impl EmailProvider for UnconfiguredEmailProvider {
    fn send<'a>(
        &'a self,
        _message: &'a EmailMessage,
    ) -> Pin<Box<dyn Future<Output = Result<SendReceipt, ProviderError>> + Send + 'a>> {
        Box::pin(async {
            Err(ProviderError::new(
                ProviderErrorKind::NotConfigured,
                Some("email_provider_not_configured".to_owned()),
            ))
        })
    }
}

/// Unisender Go Web API v1 adapter.
#[cfg(all(not(target_arch = "wasm32"), feature = "unisender-go"))]
pub mod unisender_go {
    use super::{EmailMessage, EmailProvider, ProviderError, ProviderErrorKind, SendReceipt};
    use reqwest::{Client, StatusCode, header, redirect::Policy};
    use serde_json::{Value, json};
    use std::{future::Future, pin::Pin, time::Duration};

    const DEFAULT_ENDPOINT: &str =
        "https://goapi.unisender.ru/ru/transactional/api/v1/email/send.json";
    const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
    const DUPLICATE_IDEMPOTENCE_CODE: i64 = 1573;
    const RECIPIENT_TEMPORARY_UNAVAILABLE_DELAY: Duration = Duration::from_secs(3 * 24 * 60 * 60);

    /// Sends one recipient per API call, matching the hAusWeis delivery unit.
    /// The API key is only sent in X-API-KEY and is never placed in URLs or bodies.
    #[derive(Clone)]
    pub struct UnisenderGoEmailProvider {
        client: Client,
        api_key: String,
        from_email: String,
        from_name: Option<String>,
        endpoint: String,
    }

    impl UnisenderGoEmailProvider {
        pub fn new(
            api_key: impl Into<String>,
            from_email: impl Into<String>,
            from_name: Option<String>,
        ) -> Result<Self, ProviderError> {
            Self::with_endpoint(api_key, from_email, from_name, DEFAULT_ENDPOINT)
        }

        /// Allows the official Unisender Go data-centre endpoints only.
        /// This prevents accidentally turning the provider credential into an
        /// arbitrary outbound HTTP header (SSRF / credential exfiltration).
        pub fn with_endpoint(
            api_key: impl Into<String>,
            from_email: impl Into<String>,
            from_name: Option<String>,
            endpoint: impl Into<String>,
        ) -> Result<Self, ProviderError> {
            let api_key = api_key.into().trim().to_owned();
            let from_email = from_email.into().trim().to_owned();
            let endpoint = endpoint.into();

            if api_key.trim().is_empty() || from_email.trim().is_empty() {
                return Err(ProviderError::new(
                    ProviderErrorKind::Configuration,
                    Some("unisender_go_missing_credentials_or_sender".to_owned()),
                ));
            }

            let parsed = reqwest::Url::parse(&endpoint).map_err(|_| {
                ProviderError::new(
                    ProviderErrorKind::Configuration,
                    Some("unisender_go_invalid_endpoint".to_owned()),
                )
            })?;
            let allowed_host = matches!(
                parsed.host_str(),
                Some("goapi.unisender.ru" | "go1.unisender.ru" | "go2.unisender.ru")
            );
            if parsed.scheme() != "https"
                || !allowed_host
                || !parsed.username().is_empty()
                || parsed.password().is_some()
                || parsed.query().is_some()
                || parsed.fragment().is_some()
                || parsed.port_or_known_default() != Some(443)
                || parsed.path() != "/ru/transactional/api/v1/email/send.json"
            {
                return Err(ProviderError::new(
                    ProviderErrorKind::Configuration,
                    Some("unisender_go_endpoint_not_allowed".to_owned()),
                ));
            }

            // Select the workspace crypto backend explicitly. reqwest uses the
            // rustls-no-provider feature so another TLS provider cannot be chosen
            // implicitly when the workspace contains multiple rustls backends.
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();

            let client = Client::builder()
                .timeout(REQUEST_TIMEOUT)
                // Never forward X-API-KEY to a redirect target.
                .redirect(Policy::none())
                .build()
                .map_err(|_| {
                    ProviderError::new(
                        ProviderErrorKind::Configuration,
                        Some("unisender_go_http_client_initialization_failed".to_owned()),
                    )
                })?;

            Ok(Self {
                client,
                api_key,
                from_email,
                from_name,
                endpoint,
            })
        }

        fn request_body(&self, message: &EmailMessage) -> Result<Value, ProviderError> {
            if message.idempotency_key.is_empty() || message.idempotency_key.chars().count() > 64 {
                return Err(ProviderError::new(
                    ProviderErrorKind::Permanent,
                    Some("unisender_go_invalid_idempotency_key".to_owned()),
                ));
            }
            if message.subject.trim().is_empty()
                || message.to.trim().is_empty()
                || (message.text_body.is_none() && message.html_body.is_none())
            {
                return Err(ProviderError::new(
                    ProviderErrorKind::Permanent,
                    Some("unisender_go_invalid_email_message".to_owned()),
                ));
            }

            let mut body = serde_json::Map::new();
            if let Some(html) = &message.html_body {
                body.insert("html".to_owned(), json!(html));
            }
            if let Some(text) = &message.text_body {
                body.insert("plaintext".to_owned(), json!(text));
            }

            let mut api_message = serde_json::Map::new();
            api_message.insert("recipients".to_owned(), json!([{ "email": message.to, "metadata": { "hausweis_delivery_id": message.idempotency_key } }]));
            api_message.insert("body".to_owned(), Value::Object(body));
            api_message.insert("subject".to_owned(), json!(message.subject));
            // Authentication emails contain single-use secrets in links. Do not
            // allow click/open tracking to rewrite or expose those URLs.
            api_message.insert("track_links".to_owned(), json!(0));
            api_message.insert("track_read".to_owned(), json!(0));

            let sender = if message.from.trim().is_empty() {
                &self.from_email
            } else {
                &message.from
            };
            api_message.insert("from_email".to_owned(), json!(sender));

            if let Some(name) = message.from_name.as_ref().or(self.from_name.as_ref()) {
                api_message.insert("from_name".to_owned(), json!(name));
            }
            api_message.insert("idempotence_key".to_owned(), json!(message.idempotency_key));

            Ok(json!({ "message": Value::Object(api_message) }))
        }
    }

    impl EmailProvider for UnisenderGoEmailProvider {
        fn send<'a>(
            &'a self,
            message: &'a EmailMessage,
        ) -> Pin<Box<dyn Future<Output = Result<SendReceipt, ProviderError>> + Send + 'a>> {
            Box::pin(async move {
                let body = self.request_body(message)?;
                let response = self
                    .client
                    .post(&self.endpoint)
                    .header(header::ACCEPT, "application/json")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("X-API-KEY", self.api_key.as_str())
                    .json(&body)
                    .send()
                    .await
                    .map_err(|error| {
                        let kind = if error.is_timeout() || error.is_connect() {
                            ProviderErrorKind::Transient { retry_after: None }
                        } else {
                            ProviderErrorKind::Configuration
                        };
                        ProviderError::new(kind, Some("unisender_go_transport_error".to_owned()))
                    })?;

                let status = response.status();
                let retry_after = response
                    .headers()
                    .get(header::RETRY_AFTER)
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.parse::<u64>().ok())
                    .map(Duration::from_secs);

                // Gateways may return non-JSON bodies for 401/429/5xx responses.
                if status == StatusCode::TOO_MANY_REQUESTS {
                    return Err(ProviderError::new(
                        ProviderErrorKind::RateLimited { retry_after },
                        Some("unisender_go_rate_limited".to_owned()),
                    ));
                }
                if status == StatusCode::REQUEST_TIMEOUT || status == StatusCode::TOO_EARLY {
                    return Err(ProviderError::new(
                        ProviderErrorKind::Transient { retry_after },
                        Some("unisender_go_request_timeout".to_owned()),
                    ));
                }
                if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
                    return Err(ProviderError::new(
                        ProviderErrorKind::Configuration,
                        Some("unisender_go_authentication_failed".to_owned()),
                    ));
                }
                if status.is_server_error() {
                    return Err(ProviderError::new(
                        ProviderErrorKind::Transient { retry_after },
                        Some("unisender_go_server_error".to_owned()),
                    ));
                }

                let payload: Value = response.json().await.map_err(|_| {
                    ProviderError::new(
                        if status.is_success() {
                            ProviderErrorKind::Transient { retry_after: None }
                        } else {
                            ProviderErrorKind::Permanent
                        },
                        Some("unisender_go_invalid_json_response".to_owned()),
                    )
                })?;
                let api_code = payload.get("code").and_then(Value::as_i64);

                // Unisender rejects a repeated idempotence_key for one minute.
                // This response acknowledges that the provider has already seen
                // this delivery key, avoiding another attempt and duplicate email.
                if api_code == Some(DUPLICATE_IDEMPOTENCE_CODE) {
                    return Ok(SendReceipt {
                        provider_reference: None,
                    });
                }

                if let Some(reason) = payload
                    .get("failed_emails")
                    .and_then(Value::as_object)
                    .and_then(|failed| {
                        failed
                            .iter()
                            .find(|(email, _)| email.eq_ignore_ascii_case(&message.to))
                    })
                    .and_then(|(_, reason)| reason.as_str())
                {
                    let (kind, code) = match reason {
                        "temporary_unavailable" => (
                            ProviderErrorKind::Transient {
                                retry_after: Some(RECIPIENT_TEMPORARY_UNAVAILABLE_DELAY),
                            },
                            "recipient_temporary_unavailable",
                        ),
                        "invalid" => (ProviderErrorKind::Permanent, "recipient_invalid"),
                        "unsubscribed" => (ProviderErrorKind::Permanent, "recipient_unsubscribed"),
                        "duplicate" => (ProviderErrorKind::Permanent, "recipient_duplicate"),
                        "permanent_unavailable" => (
                            ProviderErrorKind::Permanent,
                            "recipient_permanently_unavailable",
                        ),
                        "complained" => (ProviderErrorKind::Permanent, "recipient_complained"),
                        "blocked" => (ProviderErrorKind::Permanent, "recipient_blocked"),
                        _ => (ProviderErrorKind::Permanent, "recipient_rejected"),
                    };
                    return Err(ProviderError::new(kind, Some(code.to_owned())));
                }

                if !status.is_success()
                    || payload.get("status").and_then(Value::as_str) != Some("success")
                {
                    return Err(ProviderError::new(
                        ProviderErrorKind::Permanent,
                        api_code
                            .map(|code| format!("unisender_go_api_{code}"))
                            .or_else(|| Some("unisender_go_request_rejected".to_owned())),
                    ));
                }

                let job_id = payload
                    .get("job_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let Some(job_id) = job_id else {
                    return Err(ProviderError::new(
                        ProviderErrorKind::Transient { retry_after: None },
                        Some("unisender_go_missing_job_id".to_owned()),
                    ));
                };

                Ok(SendReceipt {
                    provider_reference: Some(job_id),
                })
            })
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_official_https_data_centres_are_accepted() {
            assert!(
                UnisenderGoEmailProvider::with_endpoint(
                    "key",
                    "noreply@example.com",
                    None,
                    "https://go1.unisender.ru/ru/transactional/api/v1/email/send.json",
                )
                .is_ok()
            );
            assert!(
                UnisenderGoEmailProvider::with_endpoint(
                    "key",
                    "noreply@example.com",
                    None,
                    "http://goapi.unisender.ru/ru/transactional/api/v1/email/send.json",
                )
                .is_err()
            );
            assert!(
                UnisenderGoEmailProvider::with_endpoint(
                    "key",
                    "noreply@example.com",
                    None,
                    "https://attacker.example/collect",
                )
                .is_err()
            );
        }

        #[test]
        fn request_uses_single_recipient_and_provider_idempotence_key() {
            let provider = UnisenderGoEmailProvider::new(
                "test-api-key",
                "noreply@example.com",
                Some("hAusWeis".to_owned()),
            )
            .unwrap();
            let message = EmailMessage {
                idempotency_key: "delivery-123".to_owned(),
                from: "noreply@example.com".to_owned(),
                from_name: None,
                to: "user@example.com".to_owned(),
                subject: "Verify your email".to_owned(),
                text_body: Some("Verify".to_owned()),
                html_body: Some("<p>Verify</p>".to_owned()),
            };

            let body = provider.request_body(&message).unwrap();
            assert_eq!(
                body["message"]["recipients"][0]["email"],
                "user@example.com"
            );
            assert_eq!(body["message"]["from_email"], "noreply@example.com");
            assert_eq!(body["message"]["from_name"], "hAusWeis");
            assert_eq!(body["message"]["idempotence_key"], "delivery-123");
            assert_eq!(body["message"]["track_links"], 0);
            assert_eq!(body["message"]["track_read"], 0);
            assert_eq!(body["message"]["body"]["plaintext"], "Verify");
            assert_eq!(body["message"]["body"]["html"], "<p>Verify</p>");
        }

        #[test]
        fn rejects_provider_idempotence_keys_longer_than_64_characters() {
            let provider =
                UnisenderGoEmailProvider::new("test-api-key", "noreply@example.com", None).unwrap();
            let message = EmailMessage {
                idempotency_key: "x".repeat(65),
                from: "noreply@example.com".to_owned(),
                from_name: None,
                to: "user@example.com".to_owned(),
                subject: "Verify".to_owned(),
                text_body: Some("Verify".to_owned()),
                html_body: None,
            };

            assert_eq!(
                provider.request_body(&message).unwrap_err().code.as_deref(),
                Some("unisender_go_invalid_idempotency_key"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unconfigured_provider_fails_closed() {
        let message = EmailMessage {
            idempotency_key: "delivery-123".to_owned(),
            from: "noreply@example.invalid".to_owned(),
            from_name: None,
            to: "user@example.invalid".to_owned(),
            subject: "Verify your email".to_owned(),
            text_body: Some("Open the verification link".to_owned()),
            html_body: None,
        };

        let error = UnconfiguredEmailProvider.send(&message).await.unwrap_err();
        assert_eq!(error.kind, ProviderErrorKind::NotConfigured);
        assert!(!error.is_retryable());
    }

    #[test]
    fn only_transient_and_rate_limit_errors_are_retryable() {
        assert!(
            ProviderError::new(ProviderErrorKind::Transient { retry_after: None }, None)
                .is_retryable()
        );
        assert!(
            ProviderError::new(
                ProviderErrorKind::RateLimited {
                    retry_after: Some(Duration::from_secs(30)),
                },
                None,
            )
            .is_retryable()
        );
        assert!(!ProviderError::new(ProviderErrorKind::Permanent, None).is_retryable());
        assert!(!ProviderError::new(ProviderErrorKind::Configuration, None).is_retryable());
    }
}
