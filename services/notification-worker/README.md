# Notification Worker

The Notification Worker is a separately deployable process. It polls Identity's encrypted delivery table and sends verification and password-reset emails through the provider-neutral `EmailProvider` interface.

## Configuration

- `NOTIFICATION_PROVIDER=disabled|unisender-go`. The default is `disabled`; this leaves queued deliveries untouched and makes local Compose safe without provider credentials. Compose runs `notification-role-provisioner` before Identity migrations, so the restricted login is also created on existing PostgreSQL volumes.
- `IDENTITY_NOTIFICATION_DATABASE_URL`: dedicated PostgreSQL login. The role may read delivery rows and update delivery state only; it cannot insert, delete, or access other Identity data.
- `IDENTITY_DELIVERY_ENCRYPTION_KEY_PATH`: mounted Base64-encoded AES-256-GCM key shared with Identity.
- `UNISENDER_GO_API_KEY_FILE`: path to the mounted Unisender Go API-key secret. The key is never passed in a command-line argument or logged.
- `UNISENDER_GO_FROM_EMAIL` and optional `UNISENDER_GO_FROM_NAME`: verified sender identity.
- `IDENTITY_PUBLIC_BASE_URL`: public frontend origin.
- `IDENTITY_VERIFICATION_PATH` (default `/verify-email`) and `IDENTITY_PASSWORD_RESET_PATH` (default `/reset-password`): frontend routes that accept a `token` query parameter.

Enable Unisender only after verifying the sender domain and confirming with Unisender support that click/open tracking is disabled for authentication links.

## Delivery guarantees

- Claims one row at a time with `FOR UPDATE SKIP LOCKED` and a 60-second lease, so multiple replicas can safely share the queue.
- Uses the stable delivery UUID as the provider idempotency key.
- Successful provider acceptance marks the row delivered and clears its encrypted token payload.
- Transient failures and rate limits use provider `Retry-After` or bounded exponential backoff; ten failed attempts, permanent errors, and expired deliveries are dead-lettered.
- Provider error codes are stored without raw response bodies. Recipient addresses, tokens, API keys, and message bodies are never logged.
- The worker never reads or writes the domain outbox and never places secrets in Temporal workflow history.
