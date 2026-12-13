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

### Unisender credentials and activation

The API key is **not stored in `.env`**. Compose reads `UNISENDER_GO_API_KEY_FILE` from `.env` only as a filesystem path, then mounts the referenced file as the Docker secret `unisender_go_api_key` at `/run/secrets/unisender_go_api_key`. The worker receives only `UNISENDER_GO_API_KEY_FILE=/run/secrets/unisender_go_api_key`; it never receives the key as an environment variable.

For local development, create a separate file outside the repository (for example, `./secrets/unisender-go-api-key`) containing only the API key, restrict its permissions (`chmod 600`), set `UNISENDER_GO_API_KEY_FILE` in the untracked local `.env` to that file's absolute path, and keep `NOTIFICATION_PROVIDER=disabled` until deliberately testing. Never commit the key file, `.env`, or deployment secret material. For production, provision the Docker secret from the deployment secret manager/host secret store and point `UNISENDER_GO_API_KEY_FILE` at that protected file; do not put the key itself in `.env`, Compose YAML, CI variables that are exposed to builds, logs, or Temporal workflow input/history.

The sender address and display name (`UNISENDER_GO_FROM_EMAIL`, `UNISENDER_GO_FROM_NAME`) are non-secret configuration and may be set in `.env`/deployment environment. Keep `NOTIFICATION_PROVIDER=disabled` until the later activation and end-to-end verification session. At that time, verify the sender domain, confirm with Unisender support that click/open tracking is disabled for authentication links, register and verify the webhook, and send a controlled test message. No live Unisender credentials, webhook registration, or delivery test are part of this PR validation.

Enable Unisender only after verifying the sender domain and confirming with Unisender support that click/open tracking is disabled for authentication links. The worker exposes `GET` and `POST /webhooks/unisender-go` on `NOTIFICATION_HTTP_ADDR`; NGINX publishes that exact path. Register `https://<public-api-host>/webhooks/unisender-go` in Unisender Go as a Web API webhook using `event_format=json_post`, `delivery_info=0`, `max_parallel=5`, and email-status events (`accepted`, `sent`, `delivered`, `soft_bounced`, `hard_bounced`, `opened`, `clicked`, `unsubscribed`, `subscribed`, `spam`). Also enable the optional `spam_block: ["*"]` event to receive account-wide SMTP block warnings. The GET probe returns HTTP 200. POST callbacks are authenticated using Unisender's documented MD5 body-auth field, and updates are correlated using per-recipient `hausweis_delivery_id` metadata plus the provider job ID. Do not configure gzip callbacks; the handler intentionally accepts JSON only.

## Delivery guarantees

- Claims one row at a time with `FOR UPDATE SKIP LOCKED` and a 60-second lease, so multiple replicas can safely share the queue.
- Uses the stable delivery UUID as the provider idempotency key.
- Successful provider acceptance marks the row submitted and clears its encrypted token payload. Actual delivery status is recorded separately from callbacks.
- Transient failures and rate limits use provider `Retry-After` or bounded exponential backoff; ten failed attempts, permanent errors, and expired deliveries are dead-lettered.
- Provider error codes are stored without raw response bodies. Recipient addresses, tokens, API keys, and message bodies are never logged.
- The worker never reads or writes the domain outbox and never places secrets in Temporal workflow history.
