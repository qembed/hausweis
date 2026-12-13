use std::{env, error::Error, fs, ops::Range, sync::Arc, time::Duration};

use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::StatusCode,
    routing::get,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chrono::{NaiveDateTime, Utc};
use hausweis_notification_provider::{
    EmailMessage, EmailProvider, ProviderError, ProviderErrorKind,
    unisender_go::UnisenderGoEmailProvider,
};
use md5::{Digest, Md5};
use ring::aead::{self, Aad, LessSafeKey, Nonce, UnboundKey};
use serde_json::Value;
use sqlx::{FromRow, PgPool, postgres::PgPoolOptions};
use tokio::net::TcpListener;
use tracing::{error, info, warn};
use uuid::Uuid;

const MAX_ATTEMPTS: i32 = 10;
const POLL_INTERVAL: Duration = Duration::from_secs(2);
const MAX_BACKOFF: Duration = Duration::from_secs(60 * 60);
const MAX_WEBHOOK_BODY_BYTES: usize = 1024 * 1024;

#[derive(Debug, FromRow)]
struct Delivery {
    id: Uuid,
    delivery_type: String,
    recipient: String,
    display_name: String,
    encrypted_payload: Vec<u8>,
    attempt_count: i32,
}

struct MailConfig {
    from_email: String,
    from_name: Option<String>,
    public_base_url: String,
    verification_path: String,
    password_reset_path: String,
}

struct WebhookState {
    pool: PgPool,
    api_key: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .json()
        .init();

    let mode = env::var("NOTIFICATION_PROVIDER").unwrap_or_else(|_| "disabled".to_owned());
    if mode == "disabled" {
        warn!("Notification Worker is disabled; encrypted deliveries remain queued");
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    }
    if mode != "unisender-go" {
        return Err("NOTIFICATION_PROVIDER must be disabled or unisender-go".into());
    }

    let api_key_path = required_env("UNISENDER_GO_API_KEY_FILE")?;
    let api_key = fs::read_to_string(api_key_path)?.trim().to_owned();
    if api_key.is_empty() {
        return Err("Unisender Go API-key secret is empty".into());
    }
    let from_email = required_env("UNISENDER_GO_FROM_EMAIL")?;
    let from_name = env::var("UNISENDER_GO_FROM_NAME")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let provider =
        UnisenderGoEmailProvider::new(api_key.clone(), from_email.clone(), from_name.clone())
            .map_err(|_| "Unisender Go provider configuration is invalid")?;

    let encryption_key_path = required_env("IDENTITY_DELIVERY_ENCRYPTION_KEY_PATH")?;
    let encoded_key = fs::read_to_string(encryption_key_path)?;
    let encryption_key = STANDARD.decode(encoded_key.trim())?;
    if encryption_key.len() != 32 {
        return Err("Identity delivery encryption key must decode to 32 bytes".into());
    }

    let config = MailConfig {
        from_email,
        from_name,
        public_base_url: required_env("IDENTITY_PUBLIC_BASE_URL")?,
        verification_path: env::var("IDENTITY_VERIFICATION_PATH")
            .unwrap_or_else(|_| "/verify-email".to_owned()),
        password_reset_path: env::var("IDENTITY_PASSWORD_RESET_PATH")
            .unwrap_or_else(|_| "/reset-password".to_owned()),
    };
    let local_http = config.public_base_url == "http://localhost"
        || config.public_base_url.starts_with("http://localhost:")
        || config.public_base_url == "http://127.0.0.1"
        || config.public_base_url.starts_with("http://127.0.0.1:");
    if !config.public_base_url.starts_with("https://") && !local_http {
        return Err(
            "IDENTITY_PUBLIC_BASE_URL must use HTTPS (HTTP is allowed only for localhost)".into(),
        );
    }

    let database_url = required_env("IDENTITY_NOTIFICATION_DATABASE_URL")?;
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&database_url)
        .await?;
    sqlx::query("SELECT 1").execute(&pool).await?;

    let http_addr =
        env::var("NOTIFICATION_HTTP_ADDR").unwrap_or_else(|_| "0.0.0.0:8081".to_owned());
    let listener = TcpListener::bind(&http_addr).await?;
    let webhook_state = Arc::new(WebhookState {
        pool: pool.clone(),
        api_key,
    });
    let app = Router::new()
        .route(
            "/webhooks/unisender-go",
            get(webhook_probe).post(webhook_handler),
        )
        .layer(DefaultBodyLimit::max(MAX_WEBHOOK_BODY_BYTES))
        .with_state(webhook_state);
    tokio::spawn(async move {
        if let Err(err) = axum::serve(listener, app).await {
            error!(error = %err, "notification webhook HTTP server stopped");
        }
    });

    info!(
        http_addr,
        "Notification Worker started with Unisender Go provider and webhook endpoint"
    );
    loop {
        match claim_delivery(&pool).await {
            Ok(Some(delivery)) => {
                if let Err(err) =
                    process_delivery(&pool, &provider, &encryption_key, &config, delivery).await
                {
                    error!(error = %err, "notification delivery processing failed");
                }
            }
            Ok(None) => tokio::time::sleep(POLL_INTERVAL).await,
            Err(err) => {
                error!(error = %err, "notification queue poll failed");
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }
}

fn required_env(name: &str) -> Result<String, Box<dyn Error>> {
    let value = env::var(name)?;
    if value.trim().is_empty() {
        return Err(format!("{name} must not be empty").into());
    }
    Ok(value)
}

async fn claim_delivery(pool: &PgPool) -> Result<Option<Delivery>, sqlx::Error> {
    sqlx::query(
        "UPDATE identity_notification_deliveries SET dead_lettered_at=now(), locked_until=NULL, encrypted_payload=decode('', 'hex'), last_error_code='delivery_expired' WHERE submitted_at IS NULL AND dead_lettered_at IS NULL AND expires_at <= now()",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "UPDATE identity_notification_deliveries SET dead_lettered_at=now(), locked_until=NULL, encrypted_payload=decode('', 'hex'), last_error_code='max_attempts_exceeded' WHERE submitted_at IS NULL AND dead_lettered_at IS NULL AND attempt_count >= $1 AND (locked_until IS NULL OR locked_until < now())",
    )
    .bind(MAX_ATTEMPTS)
    .execute(pool)
    .await?;

    sqlx::query_as::<_, Delivery>(
        r#"
        WITH candidate AS (
            SELECT id
            FROM identity_notification_deliveries
            WHERE submitted_at IS NULL
              AND dead_lettered_at IS NULL
              AND expires_at > now()
              AND next_attempt_at <= now()
              AND (locked_until IS NULL OR locked_until < now())
              AND attempt_count < $1
            ORDER BY next_attempt_at, created_at
            LIMIT 1
            FOR UPDATE SKIP LOCKED
        )
        UPDATE identity_notification_deliveries AS delivery
        SET attempt_count = delivery.attempt_count + 1,
            locked_until = now() + interval '60 seconds'
        FROM candidate
        WHERE delivery.id = candidate.id
        RETURNING delivery.id, delivery.delivery_type, delivery.recipient,
                  delivery.display_name, delivery.encrypted_payload,
                  delivery.attempt_count
        "#,
    )
    .bind(MAX_ATTEMPTS)
    .fetch_optional(pool)
    .await
}

async fn process_delivery(
    pool: &PgPool,
    provider: &dyn EmailProvider,
    encryption_key: &[u8],
    config: &MailConfig,
    delivery: Delivery,
) -> Result<(), Box<dyn Error>> {
    let token = match decrypt_token(encryption_key, &delivery.encrypted_payload) {
        Ok(token) => token,
        Err(()) => {
            dead_letter(pool, delivery.id, "payload_decryption_failed").await?;
            warn!(delivery_id = %delivery.id, "notification payload could not be decrypted");
            return Ok(());
        }
    };

    let (path, subject, action) = match delivery.delivery_type.as_str() {
        "email_verification" => (
            &config.verification_path,
            "Подтвердите адрес электронной почты",
            "подтвердить адрес электронной почты",
        ),
        "password_reset" => (
            &config.password_reset_path,
            "Сброс пароля hAusWeis",
            "сбросить пароль",
        ),
        _ => {
            dead_letter(pool, delivery.id, "unsupported_delivery_type").await?;
            return Ok(());
        }
    };

    let link = format!(
        "{}{}?token={}",
        config.public_base_url.trim_end_matches('/'),
        normalized_path(path),
        token
    );
    let safe_name = html_escape(&delivery.display_name);
    let safe_link = html_escape(&link);
    let text_body = format!(
        "Здравствуйте, {}! Чтобы {}, перейдите по ссылке: {}\n\nЕсли вы не запрашивали это действие, просто проигнорируйте письмо.",
        delivery.display_name, action, link
    );
    let html_body = format!(
        "<p>Здравствуйте, {safe_name}!</p><p>Чтобы {action}, перейдите по <a href=\"{safe_link}\">этой ссылке</a>.</p><p>Если вы не запрашивали это действие, просто проигнорируйте письмо.</p>"
    );
    let message = EmailMessage {
        idempotency_key: delivery.id.to_string(),
        from: config.from_email.clone(),
        from_name: config.from_name.clone(),
        to: delivery.recipient,
        subject: subject.to_owned(),
        text_body: Some(text_body),
        html_body: Some(html_body),
    };

    match provider.send(&message).await {
        Ok(receipt) => {
            sqlx::query(
                "UPDATE identity_notification_deliveries SET submitted_at=now(), locked_until=NULL, encrypted_payload=decode('', 'hex'), provider_reference=$2, last_error_code=NULL WHERE id=$1",
            )
            .bind(delivery.id)
            .bind(receipt.provider_reference)
            .execute(pool)
            .await?;
            info!(delivery_id = %delivery.id, "notification accepted by provider");
        }
        Err(error) => {
            handle_provider_error(pool, delivery.id, delivery.attempt_count, error).await?;
        }
    }
    Ok(())
}

fn normalized_path(path: &str) -> String {
    if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    }
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn decrypt_token(key_bytes: &[u8], envelope: &[u8]) -> Result<String, ()> {
    if key_bytes.len() != 32 || envelope.len() < 28 {
        return Err(());
    }
    let key = LessSafeKey::new(UnboundKey::new(&aead::AES_256_GCM, key_bytes).map_err(|_| ())?);
    let nonce = Nonce::try_assume_unique_for_key(&envelope[..12]).map_err(|_| ())?;
    let mut ciphertext = envelope[12..].to_vec();
    let plaintext = key
        .open_in_place(nonce, Aad::empty(), &mut ciphertext)
        .map_err(|_| ())?;
    String::from_utf8(plaintext.to_vec()).map_err(|_| ())
}

async fn handle_provider_error(
    pool: &PgPool,
    id: Uuid,
    attempt_count: i32,
    error: ProviderError,
) -> Result<(), sqlx::Error> {
    let code = error.code.as_deref().unwrap_or("provider_error");
    let retry_after = match &error.kind {
        ProviderErrorKind::Transient { retry_after }
        | ProviderErrorKind::RateLimited { retry_after } => *retry_after,
        ProviderErrorKind::Permanent
        | ProviderErrorKind::Configuration
        | ProviderErrorKind::NotConfigured => None,
    };
    let permanent = matches!(error.kind, ProviderErrorKind::Permanent);
    if permanent || attempt_count >= MAX_ATTEMPTS {
        dead_letter(pool, id, code).await?;
        warn!(delivery_id = %id, error_code = code, "notification moved to dead letter");
        return Ok(());
    }

    let exponent = (attempt_count - 1).clamp(0, 12) as u32;
    let exponential = Duration::from_secs(2u64.saturating_pow(exponent)).min(MAX_BACKOFF);
    let delay = retry_after
        .unwrap_or(exponential)
        .max(Duration::from_secs(1));
    let delay_secs = delay.as_secs().min(i64::MAX as u64) as i64;
    sqlx::query(
        "UPDATE identity_notification_deliveries SET next_attempt_at=now() + ($2::double precision * interval '1 second'), locked_until=NULL, last_error_code=$3 WHERE id=$1",
    )
    .bind(id)
    .bind(delay_secs as f64)
    .bind(code)
    .execute(pool)
    .await?;
    warn!(delivery_id = %id, error_code = code, retry_after_seconds = delay_secs, "notification send will be retried");
    Ok(())
}

async fn dead_letter(pool: &PgPool, id: Uuid, code: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE identity_notification_deliveries SET dead_lettered_at=now(), locked_until=NULL, encrypted_payload=decode('', 'hex'), last_error_code=$2 WHERE id=$1",
    )
    .bind(id)
    .bind(code)
    .execute(pool)
    .await?;
    Ok(())
}

async fn webhook_probe() -> StatusCode {
    StatusCode::OK
}

async fn webhook_handler(State(state): State<Arc<WebhookState>>, body: Bytes) -> StatusCode {
    let Some(payload) = authenticate_webhook(&body, &state.api_key) else {
        return StatusCode::UNAUTHORIZED;
    };
    match apply_webhook_events(&state.pool, &payload).await {
        Ok(()) => StatusCode::OK,
        Err(err) => {
            error!(error = %err, "could not persist Unisender Go webhook events");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}

fn authenticate_webhook(body: &[u8], api_key: &str) -> Option<Value> {
    let payload: Value = serde_json::from_slice(body).ok()?;
    let supplied_auth = payload.get("auth")?.as_str()?;
    let auth_range = top_level_auth_value_range(body)?;
    let replacement = serde_json::to_vec(api_key).ok()?;

    let mut signed_body = Vec::with_capacity(body.len() + replacement.len());
    signed_body.extend_from_slice(&body[..auth_range.start]);
    signed_body.extend_from_slice(&replacement);
    signed_body.extend_from_slice(&body[auth_range.end..]);

    let digest = Md5::digest(&signed_body);
    let expected = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let supplied = supplied_auth.to_ascii_lowercase();
    if constant_time_eq(supplied.as_bytes(), expected.as_bytes()) {
        Some(payload)
    } else {
        None
    }
}

fn top_level_auth_value_range(body: &[u8]) -> Option<Range<usize>> {
    let mut depth = 0usize;
    let mut index = 0usize;
    let mut found = None;

    while index < body.len() {
        match body[index] {
            b'{' => {
                depth += 1;
                index += 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                index += 1;
            }
            b'"' => {
                let key_start = index;
                let key_end = json_string_end(body, key_start)?;
                if depth == 1
                    && serde_json::from_slice::<String>(&body[key_start..key_end])
                        .ok()?
                        .as_str()
                        == "auth"
                {
                    let mut value_start = key_end;
                    skip_json_whitespace(body, &mut value_start);
                    if body.get(value_start) != Some(&b':') {
                        return None;
                    }
                    value_start += 1;
                    skip_json_whitespace(body, &mut value_start);
                    if body.get(value_start) != Some(&b'"') {
                        return None;
                    }
                    let value_end = json_string_end(body, value_start)?;
                    if found.is_some() {
                        return None;
                    }
                    found = Some(value_start..value_end);
                }
                index = key_end;
            }
            _ => index += 1,
        }
    }
    found
}

fn json_string_end(body: &[u8], start: usize) -> Option<usize> {
    if body.get(start) != Some(&b'"') {
        return None;
    }
    let mut index = start + 1;
    let mut escaped = false;
    while index < body.len() {
        let byte = body[index];
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            return Some(index + 1);
        }
        index += 1;
    }
    None
}

fn skip_json_whitespace(body: &[u8], index: &mut usize) {
    while body.get(*index).is_some_and(u8::is_ascii_whitespace) {
        *index += 1;
    }
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right)
        .fold(0u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

async fn apply_webhook_events(pool: &PgPool, payload: &Value) -> Result<(), sqlx::Error> {
    let Some(users) = payload.get("events_by_user").and_then(Value::as_array) else {
        return Ok(());
    };

    for user in users {
        let Some(events) = user.get("events").and_then(Value::as_array) else {
            continue;
        };
        for event in events {
            let event_name = event.get("event_name").and_then(Value::as_str);
            if event_name == Some("transactional_spam_block") {
                warn!("Unisender Go reported a transactional SMTP spam block");
                continue;
            }
            if event_name != Some("transactional_email_status") {
                continue;
            }
            let Some(data) = event.get("event_data") else {
                continue;
            };
            let Some(job_id) = data.get("job_id").and_then(Value::as_str) else {
                continue;
            };
            let Some(email) = data.get("email").and_then(Value::as_str) else {
                continue;
            };
            let Some(status) = data.get("status").and_then(Value::as_str) else {
                continue;
            };
            if !matches!(
                status,
                "accepted"
                    | "sent"
                    | "delivered"
                    | "opened"
                    | "clicked"
                    | "unsubscribed"
                    | "subscribed"
                    | "soft_bounced"
                    | "hard_bounced"
                    | "spam"
            ) {
                continue;
            }
            let event_at = data
                .get("event_time")
                .and_then(Value::as_str)
                .and_then(|value| NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S").ok())
                .map(|value| value.and_utc())
                .unwrap_or_else(Utc::now);
            let delivery_id = data
                .get("metadata")
                .and_then(|metadata| metadata.get("hausweis_delivery_id"))
                .and_then(Value::as_str)
                .and_then(|value| Uuid::parse_str(value).ok());

            let delivered_status = matches!(
                status,
                "delivered" | "opened" | "clicked" | "unsubscribed" | "subscribed" | "spam"
            );
            let query = r#"
                UPDATE identity_notification_deliveries
                SET provider_reference = COALESCE(provider_reference, $3),
                    provider_status = $4,
                    provider_status_at = $5,
                    submitted_at = COALESCE(submitted_at, $5),
                    delivered_at = CASE
                        WHEN $6 THEN COALESCE(delivered_at, $5)
                        ELSE delivered_at
                    END
                WHERE lower(recipient) = lower($2)
                  AND (provider_status_at IS NULL OR provider_status_at <= $5)
                  AND (
                    ($1::uuid IS NOT NULL AND id = $1)
                    OR ($1::uuid IS NULL AND provider_reference = $3)
                  )
            "#;
            sqlx::query(query)
                .bind(delivery_id)
                .bind(email)
                .bind(job_id)
                .bind(status)
                .bind(event_at)
                .bind(delivered_status)
                .execute(pool)
                .await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_escapes_untrusted_display_names() {
        assert_eq!(
            html_escape("<admin & \"user\">"),
            "&lt;admin &amp; &quot;user&quot;&gt;"
        );
    }

    #[test]
    fn path_is_normalized() {
        assert_eq!(normalized_path("verify"), "/verify");
        assert_eq!(normalized_path("/verify"), "/verify");
    }

    #[test]
    fn authenticates_raw_webhook_body_with_auth_replaced_by_api_key() {
        let api_key = "private-test-key";
        let signed_body = format!(
            r#"{{"auth":{},"events_by_user":[]}}"#,
            serde_json::to_string(api_key).unwrap()
        );
        let digest = Md5::digest(signed_body.as_bytes());
        let signature = digest
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let callback = format!(r#"{{"auth":"{signature}","events_by_user":[]}}"#);
        assert!(authenticate_webhook(callback.as_bytes(), api_key).is_some());
        assert!(authenticate_webhook(callback.as_bytes(), "wrong-key").is_none());
    }
}
