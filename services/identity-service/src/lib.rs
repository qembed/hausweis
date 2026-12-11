use sqlx::PgPool;
pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}

/// Publish only the public half of the Ed25519 signing key as a JWKS document.
fn signing_key() -> Result<ring::signature::Ed25519KeyPair, String> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let der = if let Ok(path) = std::env::var("IDENTITY_ED25519_PKCS8_PATH") {
        std::fs::read(path).map_err(|e| format!("cannot read Identity signing key: {e}"))?
    } else {
        let encoded = std::env::var("IDENTITY_ED25519_PKCS8_BASE64").map_err(|_| "missing Identity signing key")?;
        STANDARD.decode(encoded).map_err(|e| format!("invalid PKCS#8 base64: {e}"))?
    };
    ring::signature::Ed25519KeyPair::from_pkcs8(&der).map_err(|_| "invalid Ed25519 PKCS#8 key".into())
}

pub fn jwks_document() -> Result<serde_json::Value, String> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use ring::signature::KeyPair;
    let pair = signing_key()?;
    let kid = std::env::var("IDENTITY_JWT_KID").unwrap_or_else(|_| "hausweis-dev-1".into());
    Ok(serde_json::json!({"keys":[{"kty":"OKP","crv":"Ed25519","use":"sig","alg":"EdDSA","kid":kid,"x":URL_SAFE_NO_PAD.encode(pair.public_key().as_ref())}]}))
}

/// Sign a short-lived EdDSA access token. Refresh/session lifecycle remains owned by Identity use cases.
pub fn sign_access_token(subject: &str, issuer: &str, audience: &str, expires_at: u64) -> Result<String, String> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    let pair = signing_key()?;
    let kid = std::env::var("IDENTITY_JWT_KID").unwrap_or_else(|_| "hausweis-dev-1".into());
    let header = serde_json::json!({"alg":"EdDSA","typ":"JWT","kid":kid});
    let claims = serde_json::json!({"sub":subject,"iss":issuer,"aud":audience,"exp":expires_at});
    let header = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).map_err(|e| e.to_string())?);
    let claims = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).map_err(|e| e.to_string())?);
    let input = format!("{header}.{claims}");
    let signature = URL_SAFE_NO_PAD.encode(pair.sign(input.as_bytes()).as_ref());
    Ok(format!("{input}.{signature}"))
}
