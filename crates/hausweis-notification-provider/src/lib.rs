//! Provider-neutral outbound email contract for hAusWeis.
//!
//! Implementations adapt this contract to a provider's HTTP API or SMTP transport.
//! Provider credentials, request formats, response bodies and SDK types must stay
//! inside the implementation and never leak into this crate.

use std::{
    future::Future,
    pin::Pin,
    time::Duration,
};

/// An outbound email after domain templates have been rendered.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EmailMessage {
    /// Stable identifier used as the provider idempotency key where supported.
    pub idempotency_key: String,
    pub from: String,
    pub to: String,
    pub subject: String,
    pub text_body: Option<String>,
    pub html_body: Option<String>,
}

/// Provider acknowledgement. It means accepted by the provider, not delivered
/// to the recipient's mailbox.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SendReceipt {
    pub provider_message_id: Option<String>,
}

/// Normalized failure categories used by the worker's retry/dead-letter policy.
/// Do not store raw provider response bodies or credentials in these errors.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProviderErrorKind {
    /// Temporary network/provider failure; retry with backoff.
    Transient,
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
            ProviderErrorKind::Transient | ProviderErrorKind::RateLimited { .. }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unconfigured_provider_fails_closed() {
        let message = EmailMessage {
            idempotency_key: "delivery-123".to_owned(),
            from: "noreply@example.invalid".to_owned(),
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
        assert!(ProviderError::new(ProviderErrorKind::Transient, None).is_retryable());
        assert!(ProviderError::new(
            ProviderErrorKind::RateLimited { retry_after: Some(Duration::from_secs(30)) },
            None,
        ).is_retryable());
        assert!(!ProviderError::new(ProviderErrorKind::Permanent, None).is_retryable());
        assert!(!ProviderError::new(ProviderErrorKind::Configuration, None).is_retryable());
    }
}
