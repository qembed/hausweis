# Identity Service

Identity owns account credentials, email-verification state, access tokens and refreshable sessions.

## ConnectRPC API

The service is exposed through the shared ConnectRPC + Protobuf endpoint:

- `Register`: creates a pending account and queues email verification.
- `VerifyEmail`: consumes a single-use verification token and activates the account.
- `Login`: authenticates an active account and creates a session.
- `RefreshSession`: rotates the refresh token and issues a new access token.
- `Logout`: revokes the refresh-token session.
- `RequestPasswordReset`: queues a reset notification without disclosing whether the email exists.
- `ResetPassword`: consumes a single-use reset token, changes the password and revokes all refresh sessions.

## Security properties in this increment

- Passwords are hashed with Argon2id using the crate's recommended default parameters; hashing and verification run on Tokio's blocking pool.
- Passwords must be 12–128 bytes. Email addresses are normalized to lowercase for uniqueness.
- Access tokens are Ed25519 JWTs with a 15-minute lifetime, issuer, audience, key ID and session ID.
- Refresh tokens are 256-bit cryptographically random opaque values. Only SHA-256 digests are stored in PostgreSQL.
- Refresh-token rotation is transactional. Reuse of a previously rotated token revokes all sessions for that account.
- Email-verification tokens expire after 24 hours; password-reset tokens expire after 30 minutes. Only token digests are stored in their token tables.
- Password reset revokes all refresh sessions. Existing access tokens remain valid until their short expiry.
- Login uses a dummy Argon2id hash for unknown email addresses to reduce account-enumeration timing differences.
- Registration and notification requests write Protobuf payloads to the transactional outbox in the same database transaction as their state changes.

## Transactional outbox

Identity writes these event types to `outbox_events`:

- `identity.account.registered`
- `identity.email_verification.requested`
- `identity.account.activated`
- `identity.password_reset.requested`

The outbox payload is the Buffa-generated `IdentityOutboxPayload` Protobuf message. Verification/reset tokens are present only in the notification payload so a trusted delivery worker can send them; the token tables contain only hashes. Access to the outbox and delivery worker must therefore remain restricted.

**Email delivery is not part of this increment.** The transactional outbox is ready for the Notification service / JetStream publisher, but no SMTP/provider credentials or mail transport have been selected. Until that integration is deployed, verification/reset messages are queued rather than emailed. The isolated CI smoke test reads the queued token from the test database to exercise the full account/session state machine.

## Configuration

Identity uses the existing Compose secrets and environment:

- `DATABASE_URL`: restricted application role.
- `MIGRATOR_DATABASE_URL`: dedicated migration role.
- `IDENTITY_ED25519_PKCS8_PATH`: mounted PKCS#8 Ed25519 private key. The root entrypoint copies it to a private tmpfs file, then drops to UID/GID `10001` before starting the service.
- `IDENTITY_JWT_KID`: key identifier published in JWKS.
- `IDENTITY_JWT_ISSUER` / `IDENTITY_JWT_AUDIENCE`: JWT issuer/audience. Defaults match local Compose.

The public key is exposed at `/.well-known/jwks.json`. The private key is never returned.

## Local smoke test

With PostgreSQL and Identity running and `protoc` installed:

```bash
bash services/identity-service/tests/identity-smoke.sh
```

The test exercises registration, pending-account login rejection, email activation, login, refresh rotation/replay detection, logout, password reset and old/new password behavior.
