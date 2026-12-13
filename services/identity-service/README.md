# Identity Service

Identity owns personal accounts, credentials, email-verification state, access tokens and refreshable sessions.

## ConnectRPC API

The service is exposed through the shared ConnectRPC + Protobuf endpoint:

- `Register`: creates a pending account and queues email verification. Existing pending or active accounts are not modified, and every valid request receives the same generic response with no account identifier. The legacy `password` request field is deprecated and ignored.
- `VerifyEmail`: accepts the single-use email token and a new password chosen by the mailbox owner, then atomically sets the credential and activates the account.
- `ResendVerification`: queues a fresh verification email for pending accounts. It always returns the same accepted response, including for unknown/active addresses.
- `Login`: authenticates an active account and creates a session.
- `RefreshSession`: rotates the refresh token and issues a new access token. Each login creates a device/session family with a fixed 30-day absolute expiry. A duplicate refresh within a 15-second concurrency grace period returns the same successor token; replay after that window revokes only that family.
- `Logout`: revokes the refresh-token session.
- `RequestPasswordReset`: queues a reset notification without disclosing whether the email exists.
- `ResetPassword`: consumes a single-use reset token, changes the password and revokes all refresh sessions.

## Security properties

- Passwords are hashed with Argon2id. Hashing and verification run on Tokio's blocking pool behind a shared semaphore; `ARGON2_MAX_CONCURRENCY` defaults to 4 (accepted range: 1–64).
- Login failures are throttled by keyed HMAC fingerprints of both normalized email and the client IP supplied by the trusted NGINX proxy. A failure from one IP cannot lock the account for other clients. After five completed failures, that pair receives exponential backoff (2–60 seconds); the counter resets after 15 minutes. Argon2 capacity rejections are not counted as authentication failures. Raw email and IP addresses are never stored in the throttle table.
- NGINX applies a separate per-IP limit to Identity authentication RPCs (5 requests/second, burst 10; HTTP 429 on excess).
- Passwords must be 12–128 bytes. Email addresses are normalized to lowercase for uniqueness.
- Access tokens are Ed25519 JWTs with a 15-minute lifetime, issuer, audience, key ID and session ID.
- Refresh tokens are 256-bit cryptographically random opaque values. Only SHA-256 digests are stored in PostgreSQL.
- Refresh-token rotation is transactional and scoped to a session family. A family has a fixed 30-day absolute expiry; refreshing does not extend it. A duplicate refresh during the 15-second concurrency grace period returns the same successor refresh token (encrypted at rest on the predecessor row). A later replay revokes only that family, not the user's other devices.
- Logout revokes the whole family for the supplied refresh token. Password reset revokes every family for the account.
- Verification resend is limited to one request per five minutes and five requests per 24-hour window per keyed email fingerprint. It also uses independent application-level email, source-IP and email+IP buckets (20 admitted requests/IP/hour and 3 admitted requests/email+IP/hour); IPv6 sources are grouped by /64. Unknown and active accounts receive the same generic accepted response.
- Email-verification tokens expire after 24 hours; password-reset tokens expire after 30 minutes. Only token digests are stored in their token tables.
- Password reset revokes all refresh sessions. Existing access tokens remain valid until their short expiry.
- Login uses a dummy Argon2id hash for unknown email addresses; it is precomputed at service startup.
- Pending registration stores no user-chosen credential. Repeated registration requests never mutate an existing account, rotate verification tokens, or replace its display name. The mailbox owner chooses the password in `VerifyEmail`; the token, password hash and account activation are committed atomically. Active accounts cannot be overwritten by registration.
- Registration and password-reset requests are independently throttled in the application using keyed HMAC fingerprints for normalized email, source IP, and email+IP. Email receives a short 60-second cooldown only (never a durable lockout); source IP is capped at 20 requests/hour and an email+IP pair at 3 requests/hour per operation. IPv6 source addresses are grouped by /64. These controls do not depend on NGINX.
- Password-reset requests do not consume earlier outstanding reset tokens. This prevents a third party who knows an address from repeatedly invalidating the mailbox owner's reset link. Reset tokens remain single-use when redeemed and expire after 30 minutes.
- Pending accounts are deleted 48 hours after their last registration/verification replacement (24-hour verification-token lifetime plus a 24-hour recovery window); dependent tokens and undelivered notifications are removed by foreign-key cascade.
- Runtime JWT verification is fail-closed. Only health/readiness endpoints and exact RPC paths explicitly allowlisted by Identity are public. The Identity allowlist includes the credential/token-based account lifecycle RPCs and the public JWKS endpoint.

## Domain outbox and notification delivery

Identity writes these domain event types to `outbox_events`:

- `identity.account.registered`
- `identity.email_verification.requested`
- `identity.account.activated`
- `identity.password_reset.requested`

The Buffa-generated `IdentityOutboxPayload` contains only the account ID. Verification and password-reset secrets are never written to the domain outbox. They are stored in `identity_notification_deliveries` as AES-256-GCM ciphertext with recipient/template metadata and an expiry. Expired or delivered rows are deleted by a periodic cleanup task. Admission to the encrypted delivery queue is serialized transactionally and capped at 10,000 pending rows globally and 3 pending rows per account; requests rejected by the capacity guard receive the same generic API response, and their newly created token is immediately consumed. A verification resend removes older pending verification deliveries before inserting the replacement, so stale links are not left queued. The migration removes legacy secret-bearing notification events from the active outbox.

**Email delivery runs in the separate Notification Worker.** The worker reads only the encrypted delivery queue through the dedicated `identity_notification_app` PostgreSQL role, decrypts one-time tokens using the mounted delivery-encryption key, renders verification/reset templates, and sends through the provider-neutral `EmailProvider` contract. The first adapter is Unisender Go. Configure `NOTIFICATION_PROVIDER=unisender-go`, the API-key Docker secret, a verified sender address, and the public frontend URL before enabling it. The default local Compose configuration keeps the provider disabled, so no external email is sent. Provider acceptance clears the ciphertext and records the provider job ID; actual delivery/bounce/open/click state is updated asynchronously by authenticated Unisender webhooks. Transient failures use bounded retries with backoff; permanent, exhausted, and expired deliveries are marked dead-lettered. The worker never writes secrets to the domain outbox or logs.

## Configuration

- `DATABASE_URL`: restricted application role.
- `MIGRATOR_DATABASE_URL`: dedicated migration role.
- `IDENTITY_ED25519_PKCS8_PATH`: mounted PKCS#8 Ed25519 private key. The root entrypoint copies it to private tmpfs and drops to UID/GID `10001`.
- `IDENTITY_DELIVERY_ENCRYPTION_KEY_PATH`: mounted Base64-encoded 32-byte AES key. The entrypoint stages it in the same private tmpfs before dropping privileges.
- `ARGON2_MAX_CONCURRENCY`: maximum concurrent Argon2 operations (default 4).
- `IDENTITY_JWT_KID`: key identifier published in JWKS.
- `IDENTITY_JWT_ISSUER` / `IDENTITY_JWT_AUDIENCE`: JWT issuer/audience. Defaults match local Compose.
- `AUTH_JWKS_JSON`, `AUTH_ISSUER`, `AUTH_AUDIENCE`: runtime JWT verification configuration. Authentication is always enabled; `AUTH_REQUIRED` is ignored.

Generate a local delivery-encryption key with:

```bash
openssl rand -base64 32 > identity-delivery-encryption-key.base64
```

Set `IDENTITY_DELIVERY_ENCRYPTION_KEY_FILE` in `.env` to that file. Keep it outside version control and back it up securely; replacing it without a key-rotation procedure makes pending encrypted deliveries unreadable.

The public key is exposed at `/.well-known/jwks.json`. The private key is never returned.

## Local smoke test

With PostgreSQL and Identity running and `protoc` installed:

```bash
bash services/identity-service/tests/identity-smoke.sh
```

The test exercises registration, encrypted delivery queue insertion, privacy-preserving verification resend, pending-account login rejection, email activation, refresh rotation with an idempotent concurrent retry, replay isolation between device families, logout, password reset and old/new password behavior.

## Login abuse protection and client IP provenance

Login throttling uses keyed fingerprints only; raw email addresses and IP addresses are not stored in the throttle table. Three dimensions are tracked independently:

- Email: after five failed password checks, apply a short progressive delay (capped at five seconds). This is deliberately a delay, not a long account lock, so a third party cannot permanently deny the mailbox owner access.
- Source IP: aggregate failures across different email addresses; after 30 failures in the 15-minute window, apply progressive blocking up to 60 seconds.
- Email + source IP: retain the pair-specific progressive backoff.

IPv6 source addresses are grouped by /64. Successful authentication clears the email and email/IP counters; the IP aggregate remains until its rolling window expires so a successful login cannot erase evidence of spraying against other accounts.

The Identity service requires a single parseable `X-Forwarded-For` address from the gateway and rejects missing or malformed values rather than using a shared `unknown` identity. NGINX rewrites this header to its effective client address. The gateway only accepts forwarded client addresses from proxies listed in `infrastructure/nginx/trusted_proxies.conf`. Add exact source IPs/CIDRs for the actual load balancers or reverse proxies before placing the gateway behind them. Never trust arbitrary client-supplied forwarding headers or broad private address ranges. The default allowlist trusts loopback only.
