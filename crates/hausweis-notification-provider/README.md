# Notification provider contract

This crate defines the provider-neutral boundary between the hAusWeis Notification
Worker and any outbound email transport.

## Contract

- `EmailProvider::send` is object-safe and asynchronous, so an adapter can be
  selected at runtime.
- `EmailMessage` contains only rendered, provider-independent message fields.
- `idempotency_key` is stable across retries; adapters should forward it to
  providers that support idempotency.
- `SendReceipt` means the provider accepted the message. It does not claim
  mailbox delivery.
- `ProviderErrorKind` normalizes failures for retry, backoff and dead-letter
  decisions. Raw provider response bodies and credentials must never be copied
  into errors or logs.
- `UnconfiguredEmailProvider` is a fail-closed placeholder. It returns
  `NotConfigured` and never reports false success.

## Adding an adapter

Implement `EmailProvider` in a separate adapter module/crate. Keep provider SDKs,
HTTP payloads, authentication, rate-limit headers and response parsing inside
that adapter. Map provider outcomes to `SendReceipt` or sanitized
`ProviderError` values.

No provider, endpoint, credential or outbound network request is included yet.
