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

The Unisender endpoint adapter is included behind the feature flag, but no credentials are
included and the adapter is not wired into the Notification Worker yet.


## Unisender Go adapter

The crate includes an optional native-only `UnisenderGoEmailProvider` adapter for
the official Web API v1. Enable the `unisender-go` Cargo feature to compile it; it is
intentionally unavailable on WASM targets. It sends one recipient per request to
`https://goapi.unisender.ru/ru/transactional/api/v1/email/send.json` using
`X-API-KEY`. Official `go1` and `go2` data-centre endpoints can be selected
explicitly; arbitrary hosts and non-HTTPS endpoints are rejected.

The adapter:
- maps rendered text/HTML, sender identity and the stable delivery key to
  `email/send`;
- enforces Unisender's 64-character `idempotence_key` limit;
- maps HTTP 429 and 5xx to retryable errors, auth failures to configuration
  errors, and recipient suppression/invalid-address statuses to permanent errors;
- treats Unisender API error 1573 (repeated idempotence key) as an acknowledgement
  of the previously observed delivery key, preventing a retry from generating a
  duplicate email;
- disables click/open tracking for security-sensitive links (the Unisender account must have this option enabled by support);
- never includes the API key or raw provider response body in normalized errors.

Configure the API key and verified sender mailbox in the Notification Worker
secret/configuration layer. Do not put credentials in this crate, source control,
the database delivery payload, or logs. The adapter does not bypass Unisender
suppression, unsubscribe or complaint controls.

Unisender accepts a message into its sending queue; that is not proof of mailbox
delivery. Delivery status should be tracked separately through its webhook API.
