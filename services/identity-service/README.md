# Identity Service

Identity owns personal accounts, credentials, email-verification state, access tokens and refreshable sessions.

## ConnectRPC API

The service is exposed through the shared ConnectRPC + Protobuf endpoint:

- `Register`: creates a pending account and queues email verification.
- `VerifyEmail`: consumes a single-use verification token and activates the account.
- `Login`: authenticates an active account and creates a session.
- `RefreshSession`: rotates the refresh token and issues a new access token.
- `Logout`: revokes the refresh-token session.
- `RequestPasswordReset`: queues a reset notification without disclosing whether the email exists.
- `ResetPassword`: consumes a single-use reset token, changes the password and revokes all refresh sessions.

## Security properties

- Passwords are hashed with Argon2id. Hashing and verification run on Tokio's blocking pool behind a shared semaphore; `ARGON2_MAX_CONCURRENCY` defaults to 4 (accepted range: 1–64).
- Login attempts are throttled by a keyed HMAC fingerprint of the normalized email: at most 30 attempts in a 15-minute window. The fingerprint key is derived with a separate context string from the notification-encryption secret; raw email addresses are not copied into the throttle table.
- NGINX applies a separate per-IP limit to Identity authentication RPCs (5 requests/second, burst 10; HTTP 429 on excess).
- Passwords must be 12–128 bytes. Email addresses are normalized to lowercase for uniqueness.
- Access tokens are Ed25519 JWTs with a 15-minute lifetime, issuer, audience, key ID and session ID.
- Refresh tokens are 256-bit cryptographically random opaque values. Only SHA-256 digests are stored in PostgreSQL.
- Refresh-token rotation is transactional. Reuse of a previously rotated token revokes all sessions for that account.
- Email-verification tokens expire after 24 hours; password-reset tokens expire after 30 minutes. Only token digests are stored in their token tables.
- Password reset revokes all refresh sessions. Existing access tokens remain valid until their short expiry.
- Login uses a dummy Argon2id hash for unknown email addresses; it is precomputed at service startup.
- Runtime JWT verification is fail-closed. Only health/readiness endpoints and exact RPC paths explicitly allowlisted by Identity are public. The Identity allowlist includes the credential/token-based account lifecycle RPCs and the public JWKS endpoint.

## Domain outbox and notification delivery

Identity writes these domain event types to `outbox_events`:

- `identity.account.registered`
- `identity.email_verification.requested`
- `identity.account.activated`
- `identity.password_reset.requested`

The Buffa-generated `IdentityOutboxPayload` contains only the account ID. Verification and password-reset secrets are never written to the domain outbox. They are stored in `identity_notification_deliveries` as AES-256-GCM ciphertext with recipient/template metadata and an expiry. Expired or delivered rows are deleted by a periodic cleanup task. The migration removes legacy secret-bearing notification events from the active outbox.

**Email delivery is not implemented yet.** The encrypted delivery queue is the protected handoff boundary for the future Notification worker; no worker, SMTP/provider credentials or mail transport have been selected. Until that integration is deployed, verification/reset messages remain queued and are not emailed. CI seeds known one-time tokens directly into the token tables; it no longer reads secrets from the outbox.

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

The test exercises registration, encrypted delivery queue insertion, pending-account login rejection, email activation, login, refresh rotation/replay detection, logout, password reset and old/new password behavior.
