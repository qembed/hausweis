use std::{env, net::IpAddr, sync::{Arc, OnceLock}, time::{SystemTime, UNIX_EPOCH}};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use ring::{aead::{self, Aad, LessSafeKey, Nonce, UnboundKey}, hmac};
use base64::{engine::general_purpose::{URL_SAFE_NO_PAD, STANDARD}, Engine as _};
use buffa::Message;
use buffa_types::google::protobuf::Timestamp;
use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult};
use hausweis_proto::proto::hausweis::identity::v1::{
    AccountStatus, IdentityOutboxPayload, IdentityService,
    LoginRequest, LoginResponse, LogoutRequest, LogoutResponse,
    RefreshSessionRequest, RefreshSessionResponse, RegisterRequest, RegisterResponse,
    RequestPasswordResetRequest, RequestPasswordResetResponse, ResendVerificationRequest, ResendVerificationResponse, ResetPasswordRequest,
    ResetPasswordResponse, VerifyEmailRequest, VerifyEmailResponse,
};
use ring::{digest::{digest, SHA256}, rand::{SecureRandom, SystemRandom}, signature::{Ed25519KeyPair, KeyPair}};
use sqlx::{PgPool, Row};
use uuid::Uuid;

const ACCESS_TOKEN_TTL_SECS: u64 = 900;
const REFRESH_TOKEN_TTL_DAYS: i64 = 30;
const VERIFICATION_TOKEN_TTL_HOURS: i64 = 24;
const RESET_TOKEN_TTL_MINUTES: i64 = 30;

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

fn random_token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    SystemRandom::new().fill(&mut bytes).map_err(|_| "secure random generator unavailable")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn token_hash(token: &str) -> Vec<u8> {
    digest(&SHA256, token.as_bytes()).as_ref().to_vec()
}

fn rate_limit_fingerprint(domain: &[u8], value: &str) -> Result<Vec<u8>, ConnectError> {
    let path = env::var("IDENTITY_DELIVERY_ENCRYPTION_KEY_PATH")
        .map_err(|_| hausweis_service_runtime::unavailable_error("identity", "dependency operation"))?;
    let encoded = std::fs::read_to_string(path)
        .map_err(|_| hausweis_service_runtime::unavailable_error("identity", "dependency operation"))?;
    let key_bytes = STANDARD.decode(encoded.trim())
        .map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?;
    let mut derivation_input = domain.to_vec();
    derivation_input.extend_from_slice(&key_bytes);
    let derived_key = digest(&SHA256, &derivation_input);
    let key = hmac::Key::new(hmac::HMAC_SHA256, derived_key.as_ref());
    Ok(hmac::sign(&key, value.as_bytes()).as_ref().to_vec())
}

fn email_rate_limit_fingerprint(email: &str) -> Result<Vec<u8>, ConnectError> {
    rate_limit_fingerprint(b"hausweis-identity-email-rate-limit-v1", email)
}

fn ip_rate_limit_fingerprint(ip: &str) -> Result<Vec<u8>, ConnectError> {
    rate_limit_fingerprint(b"hausweis-identity-ip-rate-limit-v1", ip)
}

fn pair_rate_limit_fingerprint(email: &str, ip: &str) -> Result<Vec<u8>, ConnectError> {
    rate_limit_fingerprint(
        b"hausweis-identity-email-ip-rate-limit-v1",
        &format!("{email}\\0{ip}"),
    )
}

fn trusted_client_ip(ctx: &RequestContext) -> Result<String, ConnectError> {
    let raw_ip = ctx.header("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.contains(',') && value.len() <= 64)
        .ok_or_else(|| hausweis_service_runtime::unavailable_error("identity", "dependency operation"))?;
    canonical_client_ip(raw_ip)
        .ok_or_else(|| hausweis_service_runtime::unavailable_error("identity", "dependency operation"))
}

fn canonical_client_ip(raw: &str) -> Option<String> {
    let address: IpAddr = raw.trim().parse().ok()?;
    Some(match address {
        IpAddr::V4(ip) => ip.to_string(),
        IpAddr::V6(ip) => {
            let octets = ip.octets();
            format!(
                "{:x}:{:x}:{:x}:{:x}::/64",
                u16::from_be_bytes([octets[0], octets[1]]),
                u16::from_be_bytes([octets[2], octets[3]]),
                u16::from_be_bytes([octets[4], octets[5]]),
                u16::from_be_bytes([octets[6], octets[7]]),
            )
        }
    })
}

fn validate_email(email: &str) -> bool {
    let mut parts = email.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else { return false };
    !local.is_empty() && local.len() <= 64 && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.') && email.len() <= 254
}

fn validate_password(password: &str) -> Result<(), ConnectError> {
    if password.len() < 12 || password.len() > 128 {
        return Err(ConnectError::invalid_argument("password must be between 12 and 128 bytes"));
    }
    if password.chars().any(char::is_control) {
        return Err(ConnectError::invalid_argument("password contains unsupported control characters"));
    }
    Ok(())
}

fn hash_password_sync(password: String) -> Result<String, String> {
    let mut salt_bytes = [0u8; 16];
    SystemRandom::new().fill(&mut salt_bytes).map_err(|_| "secure random generator unavailable")?;
    let salt = SaltString::encode_b64(&salt_bytes).map_err(|e| e.to_string())?;
    Argon2::default().hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string()).map_err(|e| e.to_string())
}

async fn hash_password(password: String, slots: Arc<tokio::sync::Semaphore>) -> Result<String, ConnectError> {
    let permit = slots.try_acquire_owned().map_err(|_| hausweis_service_runtime::unavailable_error("identity", "dependency operation"))?;
    tokio::task::spawn_blocking(move || { let _permit = permit; hash_password_sync(password) }).await
        .map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?
        .map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))
}

fn verify_password_sync(password: String, encoded: String) -> bool {
    let Ok(parsed) = PasswordHash::new(&encoded) else { return false };
    Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok()
}

fn dummy_password_hash() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| {
        let salt = SaltString::encode_b64(b"hausweis-dummy-salt-2026").expect("static salt is valid");
        Argon2::default().hash_password(b"not-a-real-account-password", &salt)
            .expect("static dummy password hash succeeds").to_string()
    })
}

async fn verify_password(password: String, encoded: String, slots: Arc<tokio::sync::Semaphore>) -> Result<bool, ConnectError> {
    let permit = slots.try_acquire_owned().map_err(|_| hausweis_service_runtime::unavailable_error("identity", "dependency operation"))?;
    tokio::task::spawn_blocking(move || { let _permit = permit; verify_password_sync(password, encoded) }).await
        .map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))
}

fn signing_key() -> Result<Ed25519KeyPair, String> {
    let der = if let Ok(path) = env::var("IDENTITY_ED25519_PKCS8_PATH") {
        std::fs::read(path).map_err(|e| format!("cannot read Identity signing key: {e}"))?
    } else {
        let encoded = env::var("IDENTITY_ED25519_PKCS8_BASE64").map_err(|_| "missing Identity signing key")?;
        STANDARD.decode(encoded).map_err(|e| format!("invalid PKCS#8 base64: {e}"))?
    };
    // OpenSSL genpkey emits PKCS#8 v1 (without the public key); ring's
    // maybe_unchecked parser accepts v1 and v2 and derives the public key for v1.
    Ed25519KeyPair::from_pkcs8_maybe_unchecked(&der).map_err(|_| "invalid Ed25519 PKCS#8 key".into())
}

pub fn jwks_document() -> Result<serde_json::Value, String> {
    let pair = signing_key()?;
    let kid = env::var("IDENTITY_JWT_KID").unwrap_or_else(|_| "hausweis-dev-1".into());
    Ok(serde_json::json!({"keys":[{"kty":"OKP","crv":"Ed25519","use":"sig","alg":"EdDSA","kid":kid,"x":URL_SAFE_NO_PAD.encode(pair.public_key().as_ref())}]}))
}

pub fn sign_access_token(subject: &str, issuer: &str, audience: &str, expires_at: u64) -> Result<String, String> {
    sign_access_token_with_session(subject, issuer, audience, expires_at, None)
}

fn sign_access_token_with_session(subject: &str, issuer: &str, audience: &str, expires_at: u64, session_id: Option<&str>) -> Result<String, String> {
    let pair = signing_key()?;
    let kid = env::var("IDENTITY_JWT_KID").unwrap_or_else(|_| "hausweis-dev-1".into());
    let header = serde_json::json!({"alg":"EdDSA","typ":"JWT","kid":kid});
    let mut claims = serde_json::json!({"sub":subject,"iss":issuer,"aud":audience,"exp":expires_at});
    if let Some(sid) = session_id { claims["sid"] = serde_json::Value::String(sid.to_owned()); }
    let header = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).map_err(|e| e.to_string())?);
    let claims = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).map_err(|e| e.to_string())?);
    let input = format!("{header}.{claims}");
    let signature = URL_SAFE_NO_PAD.encode(pair.sign(input.as_bytes()).as_ref());
    Ok(format!("{input}.{signature}"))
}

fn access_token(user_id: &str, session_id: &str) -> Result<(String, Timestamp), ConnectError> {
    let now = now_unix();
    let expires = now + ACCESS_TOKEN_TTL_SECS;
    let issuer = env::var("IDENTITY_JWT_ISSUER").unwrap_or_else(|_| "https://api.hausweis.local".into());
    let audience = env::var("IDENTITY_JWT_AUDIENCE").unwrap_or_else(|_| "hausweis-api".into());
    let token = sign_access_token_with_session(user_id, &issuer, &audience, expires, Some(session_id))
        .map_err(|_| hausweis_service_runtime::unavailable_error("identity", "dependency operation"))?;
    Ok((token, Timestamp::from_unix_secs(expires as i64)))
}

fn outbox_payload(user_id: &str) -> Vec<u8> {
    IdentityOutboxPayload { user_id: user_id.to_owned(), ..Default::default() }.encode_to_vec()
}

fn decrypt_replacement_refresh_token(envelope: &[u8]) -> Result<String, ConnectError> {
    if envelope.len() < 28 {
        return Err(hausweis_service_runtime::internal_error("identity", "internal operation"));
    }
    let path = env::var("IDENTITY_DELIVERY_ENCRYPTION_KEY_PATH")
        .map_err(|_| hausweis_service_runtime::unavailable_error("identity", "dependency operation"))?;
    let encoded = std::fs::read_to_string(path)
        .map_err(|_| hausweis_service_runtime::unavailable_error("identity", "dependency operation"))?;
    let key_bytes = STANDARD.decode(encoded.trim())
        .map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?;
    let key = LessSafeKey::new(UnboundKey::new(&aead::AES_256_GCM, &key_bytes)
        .map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?);
    let nonce = Nonce::try_assume_unique_for_key(&envelope[..12])
        .map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?;
    let mut ciphertext = envelope[12..].to_vec();
    let plaintext = key.open_in_place(nonce, Aad::empty(), &mut ciphertext)
        .map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?;
    String::from_utf8(plaintext.to_vec())
        .map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))
}

fn encrypt_notification_secret(token: &str) -> Result<Vec<u8>, ConnectError> {
    let path = env::var("IDENTITY_DELIVERY_ENCRYPTION_KEY_PATH").map_err(|_| hausweis_service_runtime::unavailable_error("identity", "dependency operation"))?;
    let encoded = std::fs::read_to_string(path).map_err(|_| hausweis_service_runtime::unavailable_error("identity", "dependency operation"))?;
    let key_bytes = STANDARD.decode(encoded.trim()).map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?;
    let key = LessSafeKey::new(UnboundKey::new(&aead::AES_256_GCM, &key_bytes).map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?);
    let mut nonce_bytes = [0u8; 12];
    SystemRandom::new().fill(&mut nonce_bytes).map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?;
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let mut ciphertext = token.as_bytes().to_vec();
    key.seal_in_place_append_tag(nonce, Aad::empty(), &mut ciphertext).map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?;
    let mut envelope = nonce_bytes.to_vec();
    envelope.extend_from_slice(&ciphertext);
    Ok(envelope)
}

async fn enqueue_notification_delivery(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, delivery_type: &str, user_id: Uuid, recipient: &str, display_name: &str, token: &str, expires_at: u64) -> Result<bool, ConnectError> {
    // Serialize capacity admission so concurrent requests cannot all observe
    // spare queue capacity and overshoot the global hard limit.
    sqlx::query("SELECT pg_advisory_xact_lock(734829104)")
        .execute(&mut **tx).await.map_err(|e| internal_db_error(e, "notification capacity lock"))?;
    let global_pending: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM identity_notification_deliveries WHERE submitted_at IS NULL AND dead_lettered_at IS NULL AND expires_at > now()"
    ).fetch_one(&mut **tx).await.map_err(|e| internal_db_error(e, "notification global capacity"))?;
    let account_pending: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM identity_notification_deliveries WHERE user_id=$1 AND submitted_at IS NULL AND dead_lettered_at IS NULL AND expires_at > now()"
    ).bind(user_id).fetch_one(&mut **tx).await
        .map_err(|e| internal_db_error(e, "notification account capacity"))?;
    if global_pending >= 10_000 || account_pending >= 3 {
        tracing::warn!(delivery_type, global_pending, account_pending, "Identity notification queue admission rejected at capacity");
        return Ok(false);
    }
    let encrypted_payload = encrypt_notification_secret(token)?;
    sqlx::query("INSERT INTO identity_notification_deliveries (id,delivery_type,user_id,recipient,display_name,encrypted_payload,expires_at) VALUES ($1,$2,$3,$4,$5,$6,to_timestamp($7))")
        .bind(Uuid::new_v4()).bind(delivery_type).bind(user_id).bind(recipient).bind(display_name).bind(encrypted_payload).bind(expires_at as i64)
        .execute(&mut **tx).await.map_err(|e| internal_db_error(e, "notification delivery insert"))?;
    Ok(true)
}

async fn enqueue_outbox(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    event_type: &str,
    payload: Vec<u8>,
) -> Result<(), ConnectError> {
    sqlx::query("INSERT INTO outbox_events (id, event_type, event_version, payload) VALUES ($1, $2, 1, $3)")
        .bind(Uuid::new_v4()).bind(event_type).bind(payload).execute(&mut **tx).await
        .map_err(|e| { tracing::error!(%e, "identity outbox insert failed"); hausweis_service_runtime::internal_error("identity", "internal operation") })?;
    Ok(())
}

fn internal_db_error(error: sqlx::Error, context: &'static str) -> ConnectError {
    hausweis_service_runtime::database_error(error, "identity", context)
}

#[derive(Clone)]
pub struct IdentityServiceImpl {
    pool: PgPool,
    argon2_slots: Arc<tokio::sync::Semaphore>,
}

impl IdentityServiceImpl {
    pub fn new(pool: PgPool) -> Self {
        let limit = env::var("ARGON2_MAX_CONCURRENCY").ok().and_then(|v| v.parse::<usize>().ok())
            .filter(|v| (1..=64).contains(v)).unwrap_or(4);
        // Precompute the timing-equalization hash at startup, not on the first login request.
        let _ = dummy_password_hash();
        Self { pool, argon2_slots: Arc::new(tokio::sync::Semaphore::new(limit)) }
    }

    async fn register(&self, email: String, display_name: String, client_ip: String) -> ServiceResult<RegisterResponse> {
        let email = email.trim().to_lowercase();
        let display_name = display_name.trim().to_owned();
        if !validate_email(&email) { return Err(ConnectError::invalid_argument("valid email is required")); }
        if display_name.is_empty() || display_name.len() > 120 { return Err(ConnectError::invalid_argument("display name must be between 1 and 120 bytes")); }
        if !self.allow_sensitive_request(1, &email, &client_ip).await? {
            return Response::ok(RegisterResponse {
                account_status: AccountStatus::ACCOUNT_STATUS_PENDING_VERIFICATION.into(),
                ..Default::default()
            });
        }

        // Registration is idempotent from the caller's perspective. Existing
        // pending or active accounts are never mutated by an unauthenticated
        // registration attempt, and all outcomes share the same response.
        let proposed_user_id = Uuid::new_v4();
        let password_hash = dummy_password_hash().to_owned();
        let mut tx = self.pool.begin().await.map_err(|e| internal_db_error(e, "register begin"))?;
        let inserted: Option<Uuid> = sqlx::query_scalar(
            "INSERT INTO accounts (id,email,email_normalized,password_hash,display_name,status) VALUES ($1,$2,$2,$3,$4,1) ON CONFLICT (email_normalized) DO NOTHING RETURNING id"
        )
            .bind(proposed_user_id).bind(&email).bind(&password_hash).bind(&display_name)
            .fetch_optional(&mut *tx).await
            .map_err(|e| internal_db_error(e, "register account"))?;

        if let Some(user_id) = inserted {
            let verification_token = random_token().map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?;
            let expires_at = now_unix() + VERIFICATION_TOKEN_TTL_HOURS as u64 * 3600;
            sqlx::query("INSERT INTO email_verification_tokens (id,user_id,token_hash,expires_at) VALUES ($1,$2,$3,to_timestamp($4))")
                .bind(Uuid::new_v4()).bind(user_id).bind(token_hash(&verification_token)).bind(expires_at as i64)
                .execute(&mut *tx).await.map_err(|e| internal_db_error(e, "register verification token"))?;
            if enqueue_notification_delivery(&mut tx, "email_verification", user_id, &email, &display_name, &verification_token, expires_at).await? {
                enqueue_outbox(&mut tx, "identity.email_verification.requested", outbox_payload(&user_id.to_string())).await?;
            } else {
                sqlx::query("UPDATE email_verification_tokens SET consumed_at=now() WHERE token_hash=$1")
                    .bind(token_hash(&verification_token)).execute(&mut *tx).await
                    .map_err(|e| internal_db_error(e, "discard unqueued verification token"))?;
            }
        }
        tx.commit().await.map_err(|e| internal_db_error(e, "register commit"))?;
        Response::ok(RegisterResponse {
            account_status: AccountStatus::ACCOUNT_STATUS_PENDING_VERIFICATION.into(),
            ..Default::default()
        })
    }

    async fn allow_sensitive_request(&self, request_type: i16, email: &str, client_ip: &str) -> Result<bool, ConnectError> {
        let email_fingerprint = email_rate_limit_fingerprint(email)?;
        let ip_fingerprint = ip_rate_limit_fingerprint(client_ip)?;
        let pair_fingerprint = pair_rate_limit_fingerprint(email, client_ip)?;
        let mut tx = self.pool.begin().await.map_err(|e| internal_db_error(e, "sensitive request throttle begin"))?;

        // Email gets a short cooldown only: it must never become a durable
        // account lockout primitive. IP and email/IP buckets cap queue creation.
        for (scope, fingerprint, window_seconds, max_requests, cooldown_seconds) in [
            (1_i16, &email_fingerprint, 86_400_i64, 0_i32, if request_type == 3 { 300_i64 } else { 60_i64 }),
            (2_i16, &ip_fingerprint, 3_600_i64, 20_i32, 0_i64),
            (3_i16, &pair_fingerprint, 3_600_i64, 3_i32, 0_i64),
        ] {
            let permitted: Option<i32> = sqlx::query_scalar(
                "INSERT INTO identity_sensitive_request_attempts (request_type,scope,fingerprint,requests,window_started_at,next_allowed_at) VALUES ($1,$2,$3,1,now(),CASE WHEN $2=1 THEN now()+make_interval(secs=>$6) ELSE NULL END) ON CONFLICT (request_type,scope,fingerprint) DO UPDATE SET requests=CASE WHEN identity_sensitive_request_attempts.window_started_at <= now()-make_interval(secs=>$4) THEN 1 ELSE identity_sensitive_request_attempts.requests+1 END, window_started_at=CASE WHEN identity_sensitive_request_attempts.window_started_at <= now()-make_interval(secs=>$4) THEN now() ELSE identity_sensitive_request_attempts.window_started_at END, next_allowed_at=CASE WHEN $2=1 THEN now()+make_interval(secs=>$6) ELSE NULL END WHERE ($2=1 AND (identity_sensitive_request_attempts.next_allowed_at IS NULL OR identity_sensitive_request_attempts.next_allowed_at<=now())) OR ($2<>1 AND (identity_sensitive_request_attempts.window_started_at <= now()-make_interval(secs=>$4) OR identity_sensitive_request_attempts.requests < $5)) RETURNING requests"
            )
                .bind(request_type).bind(scope).bind(fingerprint).bind(window_seconds).bind(max_requests).bind(cooldown_seconds)
                .fetch_optional(&mut *tx).await
                .map_err(|e| internal_db_error(e, "sensitive request throttle update"))?;
            if permitted.is_none() {
                tx.rollback().await.map_err(|e| internal_db_error(e, "sensitive request throttled rollback"))?;
                return Ok(false);
            }
        }
        tx.commit().await.map_err(|e| internal_db_error(e, "sensitive request throttle commit"))?;
        Ok(true)
    }

    async fn login(&self, email: String, password: String, client_ip: String) -> ServiceResult<LoginResponse> {
        let email = email.trim().to_lowercase();
        if email.len() > 254 { return Err(ConnectError::unauthenticated("invalid email or password")); }
        let email_fingerprint = email_rate_limit_fingerprint(&email)?;
        let ip_fingerprint = ip_rate_limit_fingerprint(&client_ip)?;
        let pair_fingerprint = pair_rate_limit_fingerprint(&email, &client_ip)?;
        let throttled: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM identity_auth_attempts WHERE scope=1 AND fingerprint=$1 AND next_allowed_at>now()) OR EXISTS(SELECT 1 FROM identity_auth_attempts WHERE scope=2 AND fingerprint=$2 AND locked_until>now()) OR EXISTS(SELECT 1 FROM identity_auth_attempts WHERE scope=3 AND fingerprint=$3 AND locked_until>now())"
        ).bind(&email_fingerprint).bind(&ip_fingerprint).bind(&pair_fingerprint).fetch_one(&self.pool).await
            .map_err(|e| internal_db_error(e, "login throttle lookup"))?;
        if throttled {
            return Err(ConnectError::unauthenticated("invalid email or password"));
        }
        let row = sqlx::query("SELECT id, password_hash, status FROM accounts WHERE email_normalized=$1")
            .bind(&email).fetch_optional(&self.pool).await
            .map_err(|e| internal_db_error(e, "login lookup"))?;
        let (user_id, password_hash, status) = match row {
            Some(row) => (
                Some(row.try_get::<Uuid, _>("id").map_err(|e| internal_db_error(e, "login user id"))?),
                row.try_get::<String, _>("password_hash").map_err(|e| internal_db_error(e, "login password hash"))?,
                row.try_get::<i16, _>("status").map_err(|e| internal_db_error(e, "login status"))?,
            ),
            None => (None, dummy_password_hash().to_owned(), 0),
        };
        // Capacity rejection happens before any failure is recorded. Only a
        // completed password verification can advance the per-email/IP backoff.
        let password_valid = verify_password(password, password_hash, self.argon2_slots.clone()).await?;
        if !password_valid || status != 2 {
            for (scope, fingerprint) in [
                (1_i16, &email_fingerprint),
                (2_i16, &ip_fingerprint),
                (3_i16, &pair_fingerprint),
            ] {
                sqlx::query(
                    "INSERT INTO identity_auth_attempts (scope,fingerprint,failed_attempts,window_started_at) VALUES ($1,$2,1,now()) ON CONFLICT (scope,fingerprint) DO UPDATE SET failed_attempts=CASE WHEN identity_auth_attempts.window_started_at <= now()-interval '15 minutes' THEN 1 ELSE identity_auth_attempts.failed_attempts+1 END, window_started_at=CASE WHEN identity_auth_attempts.window_started_at <= now()-interval '15 minutes' THEN now() ELSE identity_auth_attempts.window_started_at END, locked_until=CASE WHEN $1=2 AND (CASE WHEN identity_auth_attempts.window_started_at <= now()-interval '15 minutes' THEN 1 ELSE identity_auth_attempts.failed_attempts+1 END)>30 THEN now()+make_interval(secs=>LEAST(60,power(2,LEAST(6,(CASE WHEN identity_auth_attempts.window_started_at <= now()-interval '15 minutes' THEN 1 ELSE identity_auth_attempts.failed_attempts+1 END)-30))::integer)) WHEN $1=3 AND (CASE WHEN identity_auth_attempts.window_started_at <= now()-interval '15 minutes' THEN 1 ELSE identity_auth_attempts.failed_attempts+1 END)>5 THEN now()+make_interval(secs=>LEAST(60,power(2,LEAST(6,(CASE WHEN identity_auth_attempts.window_started_at <= now()-interval '15 minutes' THEN 1 ELSE identity_auth_attempts.failed_attempts+1 END)-5))::integer)) ELSE NULL END, next_allowed_at=CASE WHEN $1=1 AND (CASE WHEN identity_auth_attempts.window_started_at <= now()-interval '15 minutes' THEN 1 ELSE identity_auth_attempts.failed_attempts+1 END)>5 THEN now()+make_interval(secs=>LEAST(5,power(2,LEAST(3,(CASE WHEN identity_auth_attempts.window_started_at <= now()-interval '15 minutes' THEN 1 ELSE identity_auth_attempts.failed_attempts+1 END)-5))::integer)) ELSE NULL END"
                ).bind(scope).bind(fingerprint).execute(&self.pool).await
                    .map_err(|e| internal_db_error(e, "login failed-attempt backoff"))?;
            }
            return Err(ConnectError::unauthenticated("invalid email or password"));
        }
        let user_id = user_id.expect("active account lookup returns a user id");
        sqlx::query("DELETE FROM identity_auth_attempts WHERE (scope=1 AND fingerprint=$1) OR (scope=3 AND fingerprint=$2)")
            .bind(&email_fingerprint).bind(&pair_fingerprint).execute(&self.pool).await
            .map_err(|e| internal_db_error(e, "login throttle reset"))?;
        let session_id = Uuid::new_v4();
        let refresh_token = random_token().map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?;
        let family_expires_at = now_unix() + REFRESH_TOKEN_TTL_DAYS as u64 * 86_400;
        let (access_token, access_token_expires_at) = access_token(&user_id.to_string(), &session_id.to_string())?;
        let mut tx = self.pool.begin().await.map_err(|e| internal_db_error(e, "login session begin"))?;
        sqlx::query("INSERT INTO session_families (id,user_id,expires_at) VALUES ($1,$2,to_timestamp($3))")
            .bind(session_id).bind(user_id).bind(family_expires_at as i64)
            .execute(&mut *tx).await.map_err(|e| internal_db_error(e, "login create session family"))?;
        sqlx::query("INSERT INTO sessions (id,user_id,family_id,refresh_token_hash,expires_at) VALUES ($1,$2,$1,$3,to_timestamp($4))")
            .bind(session_id).bind(user_id).bind(token_hash(&refresh_token)).bind(family_expires_at as i64)
            .execute(&mut *tx).await.map_err(|e| internal_db_error(e, "login create session"))?;
        tx.commit().await.map_err(|e| internal_db_error(e, "login session commit"))?;
        Response::ok(LoginResponse {
            user_id: user_id.to_string(), access_token, refresh_token,
            access_token_expires_at: Some(access_token_expires_at).into(), ..Default::default()
        })
    }

    async fn refresh(&self, refresh_token: String) -> ServiceResult<RefreshSessionResponse> {
        if refresh_token.is_empty() || refresh_token.len() > 256 {
            return Err(ConnectError::unauthenticated("invalid refresh token"));
        }
        let mut tx = self.pool.begin().await.map_err(|e| internal_db_error(e, "refresh begin"))?;
        let row = sqlx::query(
            "SELECT s.id AS session_id,s.user_id,s.family_id,extract(epoch from f.expires_at)::bigint AS family_expires_at,(s.revoked_at IS NOT NULL) AS revoked,s.replaced_by_session_id,COALESCE(s.replaced_at >= now()-interval '15 seconds',false) AS within_grace,s.replacement_refresh_token_encrypted,f.revoked_at IS NOT NULL AS family_revoked,a.status FROM sessions s JOIN session_families f ON f.id=s.family_id JOIN accounts a ON a.id=s.user_id WHERE s.refresh_token_hash=$1 FOR UPDATE OF s,f"
        ).bind(token_hash(&refresh_token)).fetch_optional(&mut *tx).await
            .map_err(|e| internal_db_error(e, "refresh lookup"))?;
        let Some(row) = row else { return Err(ConnectError::unauthenticated("invalid refresh token")); };
        let old_id: Uuid = row.try_get("session_id").map_err(|e| internal_db_error(e, "refresh session id"))?;
        let user_id: Uuid = row.try_get("user_id").map_err(|e| internal_db_error(e, "refresh user id"))?;
        let family_id: Uuid = row.try_get("family_id").map_err(|e| internal_db_error(e, "refresh family id"))?;
        let family_expires_at: i64 = row.try_get("family_expires_at").map_err(|e| internal_db_error(e, "refresh family expiry"))?;
        let revoked: bool = row.try_get("revoked").map_err(|e| internal_db_error(e, "refresh revoked"))?;
        let replaced_by: Option<Uuid> = row.try_get("replaced_by_session_id").map_err(|e| internal_db_error(e, "refresh replacement"))?;
        let within_grace: bool = row.try_get("within_grace").map_err(|e| internal_db_error(e, "refresh grace window"))?;
        let replacement_envelope: Option<Vec<u8>> = row.try_get("replacement_refresh_token_encrypted").map_err(|e| internal_db_error(e, "refresh replacement envelope"))?;
        let family_revoked: bool = row.try_get("family_revoked").map_err(|e| internal_db_error(e, "refresh family revoked"))?;
        let status: i16 = row.try_get("status").map_err(|e| internal_db_error(e, "refresh account status"))?;

        if revoked {
            // A concurrent retry of the same refresh token is idempotent for a
            // short grace period: return the already-created successor token.
            if let (Some(new_id), Some(envelope)) = (replaced_by, replacement_envelope)
                && within_grace
                && !family_revoked
                && family_expires_at > now_unix() as i64
                && status == 2
            {
                let successor_exists: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM sessions WHERE id=$1 AND family_id=$2 AND revoked_at IS NULL AND expires_at>now())"
                ).bind(new_id).bind(family_id).fetch_one(&mut *tx).await
                    .map_err(|e| internal_db_error(e, "refresh successor lookup"))?;
                if successor_exists {
                        let same_refresh_token = decrypt_replacement_refresh_token(&envelope)?;
                        let (new_access_token, access_token_expires_at) = access_token(&user_id.to_string(), &new_id.to_string())?;
                        tx.commit().await.map_err(|e| internal_db_error(e, "refresh retry commit"))?;
                        return Response::ok(RefreshSessionResponse {
                            access_token: new_access_token,
                            refresh_token: same_refresh_token,
                            access_token_expires_at: Some(access_token_expires_at).into(),
                            ..Default::default()
                        });
                }
            }
            // A genuine replay revokes only the affected device/session family.
            sqlx::query("UPDATE session_families SET revoked_at=COALESCE(revoked_at,now()) WHERE id=$1")
                .bind(family_id).execute(&mut *tx).await
                .map_err(|e| internal_db_error(e, "refresh family replay revocation"))?;
            sqlx::query("UPDATE sessions SET revoked_at=COALESCE(revoked_at,now()),replacement_refresh_token_encrypted=NULL WHERE family_id=$1")
                .bind(family_id).execute(&mut *tx).await
                .map_err(|e| internal_db_error(e, "refresh family session revocation"))?;
            tx.commit().await.map_err(|e| internal_db_error(e, "refresh replay commit"))?;
            return Err(ConnectError::unauthenticated("invalid refresh token"));
        }
        if family_revoked || family_expires_at <= now_unix() as i64 || status != 2 {
            sqlx::query("UPDATE session_families SET revoked_at=COALESCE(revoked_at,now()) WHERE id=$1")
                .bind(family_id).execute(&mut *tx).await
                .map_err(|e| internal_db_error(e, "refresh inactive family"))?;
            tx.commit().await.map_err(|e| internal_db_error(e, "refresh inactive family commit"))?;
            return Err(ConnectError::unauthenticated("invalid refresh token"));
        }

        let new_id = Uuid::new_v4();
        let new_refresh = random_token().map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?;
        let encrypted_successor = encrypt_notification_secret(&new_refresh)?;
        sqlx::query("INSERT INTO sessions (id,user_id,family_id,refresh_token_hash,expires_at) VALUES ($1,$2,$3,$4,to_timestamp($5))")
            .bind(new_id).bind(user_id).bind(family_id).bind(token_hash(&new_refresh)).bind(family_expires_at)
            .execute(&mut *tx).await.map_err(|e| internal_db_error(e, "refresh create session"))?;
        sqlx::query("UPDATE sessions SET revoked_at=now(),replaced_by_session_id=$2,replaced_at=now(),replacement_refresh_token_encrypted=$3 WHERE id=$1")
            .bind(old_id).bind(new_id).bind(encrypted_successor).execute(&mut *tx).await
            .map_err(|e| internal_db_error(e, "refresh rotate old session"))?;
        let (new_access_token, access_token_expires_at) = access_token(&user_id.to_string(), &new_id.to_string())?;
        tx.commit().await.map_err(|e| internal_db_error(e, "refresh commit"))?;
        Response::ok(RefreshSessionResponse {
            access_token: new_access_token,
            refresh_token: new_refresh,
            access_token_expires_at: Some(access_token_expires_at).into(),
            ..Default::default()
        })
    }

    async fn logout(&self, refresh_token: String) -> ServiceResult<LogoutResponse> {
        if refresh_token.is_empty() || refresh_token.len() > 256 {
            return Response::ok(LogoutResponse { revoked: false, ..Default::default() });
        }
        let mut tx = self.pool.begin().await.map_err(|e| internal_db_error(e, "logout begin"))?;
        let family_id: Option<Uuid> = sqlx::query_scalar("SELECT family_id FROM sessions WHERE refresh_token_hash=$1")
            .bind(token_hash(&refresh_token)).fetch_optional(&mut *tx).await
            .map_err(|e| internal_db_error(e, "logout lookup"))?;
        let Some(family_id) = family_id else {
            tx.commit().await.map_err(|e| internal_db_error(e, "logout empty commit"))?;
            return Response::ok(LogoutResponse { revoked: false, ..Default::default() });
        };
        let result = sqlx::query("UPDATE session_families SET revoked_at=COALESCE(revoked_at,now()) WHERE id=$1 AND revoked_at IS NULL")
            .bind(family_id).execute(&mut *tx).await.map_err(|e| internal_db_error(e, "logout revoke family"))?;
        sqlx::query("UPDATE sessions SET revoked_at=COALESCE(revoked_at,now()),replacement_refresh_token_encrypted=NULL WHERE family_id=$1")
            .bind(family_id).execute(&mut *tx).await.map_err(|e| internal_db_error(e, "logout revoke sessions"))?;
        tx.commit().await.map_err(|e| internal_db_error(e, "logout commit"))?;
        Response::ok(LogoutResponse { revoked: result.rows_affected() > 0, ..Default::default() })
    }

    async fn resend_verification(&self, email: String, client_ip: String) -> ServiceResult<ResendVerificationResponse> {
        let normalized_email = email.trim().to_lowercase();
        // Keep the response indistinguishable for malformed, unknown, active and
        // throttled accounts so this endpoint cannot be used for enumeration.
        if !validate_email(&normalized_email) {
            return Response::ok(ResendVerificationResponse { accepted: true, ..Default::default() });
        }
        if !self.allow_sensitive_request(3, &normalized_email, &client_ip).await? {
            return Response::ok(ResendVerificationResponse { accepted: true, ..Default::default() });
        }
        let fingerprint = email_rate_limit_fingerprint(&normalized_email)?;
        let mut tx = self.pool.begin().await.map_err(|e| internal_db_error(e, "resend verification begin"))?;
        let permitted: Option<i32> = sqlx::query_scalar(
            "INSERT INTO identity_verification_resend_limits (email_fingerprint,requests,window_started_at,last_requested_at) VALUES ($1,1,now(),now()) ON CONFLICT (email_fingerprint) DO UPDATE SET requests=CASE WHEN identity_verification_resend_limits.window_started_at <= now()-interval '24 hours' THEN 1 ELSE identity_verification_resend_limits.requests+1 END, window_started_at=CASE WHEN identity_verification_resend_limits.window_started_at <= now()-interval '24 hours' THEN now() ELSE identity_verification_resend_limits.window_started_at END, last_requested_at=now() WHERE (identity_verification_resend_limits.window_started_at <= now()-interval '24 hours' OR identity_verification_resend_limits.requests < 5) AND (identity_verification_resend_limits.last_requested_at <= now()-interval '5 minutes' OR identity_verification_resend_limits.window_started_at <= now()-interval '24 hours') RETURNING requests"
        ).bind(&fingerprint).fetch_optional(&mut *tx).await
            .map_err(|e| internal_db_error(e, "resend verification throttle"))?;
        if permitted.is_none() {
            tx.commit().await.map_err(|e| internal_db_error(e, "resend throttled commit"))?;
            return Response::ok(ResendVerificationResponse { accepted: true, ..Default::default() });
        }
        let account = sqlx::query("SELECT id,email,display_name FROM accounts WHERE email_normalized=$1 AND status=1 FOR UPDATE")
            .bind(&normalized_email).fetch_optional(&mut *tx).await
            .map_err(|e| internal_db_error(e, "resend verification account lookup"))?;
        let Some(account) = account else {
            tx.commit().await.map_err(|e| internal_db_error(e, "resend unknown account commit"))?;
            return Response::ok(ResendVerificationResponse { accepted: true, ..Default::default() });
        };
        let user_id: Uuid = account.try_get("id").map_err(|e| internal_db_error(e, "resend user id"))?;
        let recipient: String = account.try_get("email").map_err(|e| internal_db_error(e, "resend recipient"))?;
        let display_name: String = account.try_get("display_name").map_err(|e| internal_db_error(e, "resend display name"))?;
        // Keep the pending account alive for at least as long as its newly issued token.
        sqlx::query("UPDATE accounts SET updated_at=now() WHERE id=$1 AND status=1")
            .bind(user_id).execute(&mut *tx).await
            .map_err(|e| internal_db_error(e, "refresh pending account expiry"))?;
        let token = random_token().map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?;
        let expires_at = now_unix() + VERIFICATION_TOKEN_TTL_HOURS as u64 * 3600;
        sqlx::query("UPDATE email_verification_tokens SET consumed_at=COALESCE(consumed_at,now()) WHERE user_id=$1 AND consumed_at IS NULL")
            .bind(user_id).execute(&mut *tx).await
            .map_err(|e| internal_db_error(e, "resend invalidate previous tokens"))?;
        sqlx::query("INSERT INTO email_verification_tokens (id,user_id,token_hash,expires_at) VALUES ($1,$2,$3,to_timestamp($4))")
            .bind(Uuid::new_v4()).bind(user_id).bind(token_hash(&token)).bind(expires_at as i64)
            .execute(&mut *tx).await.map_err(|e| internal_db_error(e, "resend create token"))?;
        // Replacing a verification token makes any older queued verification
        // message stale; discard those pending deliveries in the same transaction.
        sqlx::query("DELETE FROM identity_notification_deliveries WHERE user_id=$1 AND delivery_type='email_verification' AND submitted_at IS NULL AND delivered_at IS NULL")
            .bind(user_id).execute(&mut *tx).await
            .map_err(|e| internal_db_error(e, "replace pending verification deliveries"))?;
        if enqueue_notification_delivery(&mut tx, "email_verification", user_id, &recipient, &display_name, &token, expires_at).await? {
            enqueue_outbox(&mut tx, "identity.email_verification.requested", outbox_payload(&user_id.to_string())).await?;
        } else {
            sqlx::query("UPDATE email_verification_tokens SET consumed_at=now() WHERE token_hash=$1")
                .bind(token_hash(&token)).execute(&mut *tx).await
                .map_err(|e| internal_db_error(e, "discard unqueued verification token"))?;
        }
        tx.commit().await.map_err(|e| internal_db_error(e, "resend verification commit"))?;
        Response::ok(ResendVerificationResponse { accepted: true, ..Default::default() })
    }

    async fn verify_email(&self, token: String, password: String) -> ServiceResult<VerifyEmailResponse> {
        validate_password(&password)?;
        let token_digest = token_hash(&token);
        let token_exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM email_verification_tokens WHERE token_hash=$1 AND consumed_at IS NULL AND expires_at>now())")
            .bind(&token_digest).fetch_one(&self.pool).await.map_err(|e| internal_db_error(e, "verify email precheck"))?;
        if !token_exists { return Err(ConnectError::failed_precondition("verification token is invalid or expired")); }
        let password_hash = hash_password(password, self.argon2_slots.clone()).await?;
        let mut tx = self.pool.begin().await.map_err(|e| internal_db_error(e, "verify email begin"))?;
        let candidate = sqlx::query("SELECT id,user_id FROM email_verification_tokens WHERE token_hash=$1 AND consumed_at IS NULL AND expires_at>now()")
            .bind(&token_digest).fetch_optional(&mut *tx).await.map_err(|e| internal_db_error(e, "verify email candidate lookup"))?;
        let Some(candidate) = candidate else { return Err(ConnectError::failed_precondition("verification token is invalid or expired")); };
        let token_id: Uuid = candidate.try_get("id").map_err(|e| internal_db_error(e, "verify email token id"))?;
        let user_id: Uuid = candidate.try_get("user_id").map_err(|e| internal_db_error(e, "verify email user id"))?;
        // Account-first lock order matches pending-account replacement.
        let status: Option<i16> = sqlx::query_scalar("SELECT status FROM accounts WHERE id=$1 FOR UPDATE")
            .bind(user_id).fetch_optional(&mut *tx).await.map_err(|e| internal_db_error(e, "verify email account lock"))?;
        if status != Some(1) { return Err(ConnectError::failed_precondition("account cannot be activated")); }
        let locked = sqlx::query("SELECT id FROM email_verification_tokens WHERE id=$1 AND consumed_at IS NULL AND expires_at>now() FOR UPDATE")
            .bind(token_id).fetch_optional(&mut *tx).await.map_err(|e| internal_db_error(e, "verify email token lock"))?;
        if locked.is_none() { return Err(ConnectError::failed_precondition("verification token is invalid or expired")); }
        sqlx::query("UPDATE email_verification_tokens SET consumed_at=now() WHERE id=$1").bind(token_id).execute(&mut *tx).await
            .map_err(|e| internal_db_error(e, "verify email consume"))?;
        let activated = sqlx::query("UPDATE accounts SET password_hash=$2,status=2,email_verified_at=now(),updated_at=now() WHERE id=$1 AND status=1")
            .bind(user_id).bind(password_hash).execute(&mut *tx).await.map_err(|e| internal_db_error(e, "verify email activate"))?;
        if activated.rows_affected()!=1 { return Err(ConnectError::failed_precondition("account cannot be activated")); }
        enqueue_outbox(&mut tx, "identity.account.registered", outbox_payload(&user_id.to_string())).await?;
        enqueue_outbox(&mut tx, "identity.account.activated", outbox_payload(&user_id.to_string())).await?;
        tx.commit().await.map_err(|e| internal_db_error(e, "verify email commit"))?;
        Response::ok(VerifyEmailResponse { verified:true, ..Default::default() })
    }

    async fn request_password_reset(&self, email: String, client_ip: String) -> ServiceResult<RequestPasswordResetResponse> {
        let normalized = email.trim().to_lowercase();
        if !validate_email(&normalized) {
            return Response::ok(RequestPasswordResetResponse { accepted: true, ..Default::default() });
        }
        if !self.allow_sensitive_request(2, &normalized, &client_ip).await? {
            return Response::ok(RequestPasswordResetResponse { accepted: true, ..Default::default() });
        }

        let mut tx = self.pool.begin().await.map_err(|e| internal_db_error(e, "password reset begin"))?;
        let row = sqlx::query("SELECT id,email,display_name FROM accounts WHERE email_normalized=$1 AND status=2 FOR UPDATE")
            .bind(&normalized).fetch_optional(&mut *tx).await
            .map_err(|e| internal_db_error(e, "password reset lookup"))?;
        if let Some(row) = row {
            let user_id: Uuid = row.try_get("id").map_err(|e| internal_db_error(e, "password reset user id"))?;
            let recipient: String = row.try_get("email").map_err(|e| internal_db_error(e, "password reset email"))?;
            let display_name: String = row.try_get("display_name").map_err(|e| internal_db_error(e, "password reset display name"))?;
            let token = random_token().map_err(|_| hausweis_service_runtime::internal_error("identity", "internal operation"))?;
            let expires_at = now_unix() + RESET_TOKEN_TTL_MINUTES as u64 * 60;

            // Do not consume previous reset tokens here. Otherwise anyone who
            // knows an address could repeatedly invalidate the mailbox owner's
            // legitimate reset link. Multiple short-lived links may coexist.
            sqlx::query("INSERT INTO password_reset_tokens (id,user_id,token_hash,expires_at) VALUES ($1,$2,$3,now() + interval '30 minutes')")
                .bind(Uuid::new_v4()).bind(user_id).bind(token_hash(&token)).execute(&mut *tx).await
                .map_err(|e| internal_db_error(e, "password reset token"))?;
            if enqueue_notification_delivery(&mut tx, "password_reset", user_id, &recipient, &display_name, &token, expires_at).await? {
                enqueue_outbox(&mut tx, "identity.password_reset.requested", outbox_payload(&user_id.to_string())).await?;
            } else {
                sqlx::query("UPDATE password_reset_tokens SET consumed_at=now() WHERE token_hash=$1")
                    .bind(token_hash(&token)).execute(&mut *tx).await
                    .map_err(|e| internal_db_error(e, "discard unqueued password reset token"))?;
            }
        }
        tx.commit().await.map_err(|e| internal_db_error(e, "password reset commit"))?;
        Response::ok(RequestPasswordResetResponse { accepted: true, ..Default::default() })
    }

    async fn reset_password(&self, token: String, new_password: String) -> ServiceResult<ResetPasswordResponse> {
        validate_password(&new_password)?;
        let token_digest = token_hash(&token);
        let token_exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM password_reset_tokens WHERE token_hash=$1 AND consumed_at IS NULL AND expires_at>now())")
            .bind(&token_digest).fetch_one(&self.pool).await
            .map_err(|e| internal_db_error(e, "reset password precheck"))?;
        if !token_exists { return Err(ConnectError::failed_precondition("password reset token is invalid or expired")); }
        let new_hash = hash_password(new_password, self.argon2_slots.clone()).await?;
        let mut tx = self.pool.begin().await.map_err(|e| internal_db_error(e, "reset password begin"))?;
        let row = sqlx::query("SELECT id,user_id FROM password_reset_tokens WHERE token_hash=$1 AND consumed_at IS NULL AND expires_at>now() FOR UPDATE")
            .bind(token_digest).fetch_optional(&mut *tx).await.map_err(|e| internal_db_error(e, "reset password lookup"))?;
        let Some(row) = row else { return Err(ConnectError::failed_precondition("password reset token is invalid or expired")); };
        let token_id: Uuid = row.try_get("id").map_err(|e| internal_db_error(e, "reset token id"))?;
        let user_id: Uuid = row.try_get("user_id").map_err(|e| internal_db_error(e, "reset user id"))?;
        sqlx::query("UPDATE password_reset_tokens SET consumed_at=now() WHERE id=$1").bind(token_id).execute(&mut *tx).await
            .map_err(|e| internal_db_error(e, "reset consume"))?;
        sqlx::query("UPDATE accounts SET password_hash=$2,updated_at=now() WHERE id=$1").bind(user_id).bind(new_hash).execute(&mut *tx).await
            .map_err(|e| internal_db_error(e, "reset account password"))?;
        sqlx::query("UPDATE session_families SET revoked_at=COALESCE(revoked_at,now()) WHERE user_id=$1").bind(user_id).execute(&mut *tx).await
            .map_err(|e| internal_db_error(e, "reset revoke session families"))?;
        sqlx::query("UPDATE sessions SET revoked_at=COALESCE(revoked_at,now()),replacement_refresh_token_encrypted=NULL WHERE user_id=$1").bind(user_id).execute(&mut *tx).await
            .map_err(|e| internal_db_error(e, "reset revoke sessions"))?;
        tx.commit().await.map_err(|e| internal_db_error(e, "reset password commit"))?;
        Response::ok(ResetPasswordResponse { reset: true, ..Default::default() })
    }
}

#[allow(refining_impl_trait)]
impl IdentityService for IdentityServiceImpl {
    async fn register(&self, ctx: RequestContext, request: ServiceRequest<'_, RegisterRequest>) -> ServiceResult<RegisterResponse> {
        let client_ip = trusted_client_ip(&ctx)?;
        self.register(request.email.to_string(), request.display_name.to_string(), client_ip).await
    }
    async fn login(&self, ctx: RequestContext, request: ServiceRequest<'_, LoginRequest>) -> ServiceResult<LoginResponse> {
        // The gateway overwrites this header after applying its explicit trusted-proxy
        // allowlist. Reject missing or malformed values rather than sharing an "unknown" bucket.
        let client_ip = trusted_client_ip(&ctx)?;
        self.login(request.email.to_string(), request.password.to_string(), client_ip).await
    }
    async fn refresh_session(&self, _ctx: RequestContext, request: ServiceRequest<'_, RefreshSessionRequest>) -> ServiceResult<RefreshSessionResponse> {
        self.refresh(request.refresh_token.to_string()).await
    }
    async fn logout(&self, _ctx: RequestContext, request: ServiceRequest<'_, LogoutRequest>) -> ServiceResult<LogoutResponse> {
        self.logout(request.refresh_token.to_string()).await
    }
    async fn resend_verification(&self, ctx: RequestContext, request: ServiceRequest<'_, ResendVerificationRequest>) -> ServiceResult<ResendVerificationResponse> {
        let client_ip = trusted_client_ip(&ctx)?;
        self.resend_verification(request.email.to_string(), client_ip).await
    }
    async fn verify_email(&self, _ctx: RequestContext, request: ServiceRequest<'_, VerifyEmailRequest>) -> ServiceResult<VerifyEmailResponse> {
        self.verify_email(request.token.to_string(), request.password.to_string()).await
    }
    async fn request_password_reset(&self, ctx: RequestContext, request: ServiceRequest<'_, RequestPasswordResetRequest>) -> ServiceResult<RequestPasswordResetResponse> {
        let client_ip = trusted_client_ip(&ctx)?;
        self.request_password_reset(request.email.to_string(), client_ip).await
    }
    async fn reset_password(&self, _ctx: RequestContext, request: ServiceRequest<'_, ResetPasswordRequest>) -> ServiceResult<ResetPasswordResponse> {
        self.reset_password(request.token.to_string(), request.new_password.to_string()).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refresh_tokens_are_random_and_only_hashes_are_stored() {
        let a = random_token().unwrap();
        let b = random_token().unwrap();
        assert_ne!(a, b);
        assert_ne!(token_hash(&a), a.as_bytes());
        assert_eq!(token_hash(&a).len(), 32);
    }
    #[test]
    fn email_validation_rejects_malformed_addresses() {
        assert!(validate_email("person@example.com"));
        assert!(!validate_email("not-an-email"));
        assert!(!validate_email("@example.com"));
    }
    #[test]
    fn client_ip_is_canonicalized_and_ipv6_is_bucketed_by_64() {
        assert_eq!(canonical_client_ip("198.51.100.10").as_deref(), Some("198.51.100.10"));
        assert_eq!(canonical_client_ip("2001:db8:abcd:12::1").as_deref(), Some("2001:db8:abcd:12::/64"));
        assert_eq!(canonical_client_ip("2001:db8:abcd:12:ffff::1").as_deref(), Some("2001:db8:abcd:12::/64"));
        assert!(canonical_client_ip("198.51.100.10, 203.0.113.1").is_none());
        assert!(canonical_client_ip("not-an-ip").is_none());
    }
    #[test]
    fn password_policy_rejects_short_values() {
        assert!(validate_password("short").is_err());
        assert!(validate_password("a sufficiently long passphrase").is_ok());
    }
    #[test]
    fn argon2id_password_hashes_verify_without_storing_plaintext() {
        let password = "a sufficiently long passphrase".to_owned();
        let encoded = hash_password_sync(password.clone()).unwrap();
        assert_ne!(encoded, password);
        assert!(verify_password_sync(password, encoded.clone()));
        assert!(!verify_password_sync("a different passphrase".into(), encoded));
    }
}