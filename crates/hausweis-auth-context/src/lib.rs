use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use ring::signature::{UnparsedPublicKey, ED25519};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedActorContext {
    pub subject: String, pub issuer: String, pub audience: String,
    pub expires_at: u64, pub key_id: String, pub tenant_id: Option<String>,
    pub session_id: Option<String>, pub policy_version: Option<u64>,
}
#[derive(Clone)]
pub struct JwtVerifier { issuer: String, audience: String, keys: HashMap<String, Vec<u8>> }
#[derive(Deserialize)]
struct Jwks { keys: Vec<Jwk> }
#[derive(Deserialize)]
struct Jwk { kid: String, kty: String, crv: String, x: String, alg: Option<String>, #[serde(rename="use")] use_: Option<String> }
#[derive(Deserialize)]
struct Header { alg: String, kid: String, typ: Option<String> }
#[derive(Deserialize)]
struct Claims { sub: String, iss: String, aud: Audience, exp: u64, nbf: Option<u64>, tenant_id: Option<String>, sid: Option<String>, policy_version: Option<u64> }
#[derive(Deserialize)]
#[serde(untagged)]
enum Audience { One(String), Many(Vec<String>) }
impl Audience { fn has(&self, v: &str) -> bool { match self { Self::One(x) => x == v, Self::Many(xs) => xs.iter().any(|x| x == v) } } }

impl JwtVerifier {
    pub fn from_jwks_json(json: &str, issuer: impl Into<String>, audience: impl Into<String>) -> Result<Self,String> {
        let doc: Jwks = serde_json::from_str(json).map_err(|e| format!("invalid JWKS: {e}"))?;
        let mut keys = HashMap::new();
        for k in doc.keys {
            if k.kty != "OKP" || k.crv != "Ed25519" || k.alg.as_deref().is_some_and(|v| v != "EdDSA") || k.use_.as_deref().is_some_and(|v| v != "sig") { continue; }
            let raw = URL_SAFE_NO_PAD.decode(k.x).map_err(|e| format!("invalid JWK x: {e}"))?;
            if raw.len() != 32 { return Err("Ed25519 public key must be 32 bytes".into()); }
            if keys.insert(k.kid, raw).is_some() { return Err("duplicate JWK kid".into()); }
        }
        if keys.is_empty() { return Err("no supported Ed25519 signing keys".into()); }
        Ok(Self { issuer: issuer.into(), audience: audience.into(), keys })
    }
    pub fn verify(&self, token: &str, now: u64) -> Result<VerifiedActorContext,String> {
        let mut p = token.split('.');
        let (Some(h),Some(c),Some(s),None) = (p.next(),p.next(),p.next(),p.next()) else { return Err("malformed JWT".into()) };
        let header: Header = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(h).map_err(|_|"bad JWT header encoding")?).map_err(|_|"bad JWT header")?;
        if header.alg != "EdDSA" || header.typ.as_deref().is_some_and(|v| v != "JWT") { return Err("unsupported JWT algorithm/type".into()); }
        let key = self.keys.get(&header.kid).ok_or("unknown JWT kid")?;
        let sig = URL_SAFE_NO_PAD.decode(s).map_err(|_|"bad JWT signature encoding")?;
        UnparsedPublicKey::new(&ED25519,key).verify(format!("{h}.{c}").as_bytes(),&sig).map_err(|_|"invalid JWT signature")?;
        let claims: Claims = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(c).map_err(|_|"bad JWT claims encoding")?).map_err(|_|"bad JWT claims")?;
        if claims.iss != self.issuer { return Err("invalid issuer".into()); }
        if !claims.aud.has(&self.audience) { return Err("invalid audience".into()); }
        if claims.exp <= now { return Err("JWT expired".into()); }
        if claims.nbf.is_some_and(|v| v > now) { return Err("JWT not active".into()); }
        if claims.sub.is_empty() { return Err("empty subject".into()); }
        Ok(VerifiedActorContext { subject: claims.sub, issuer: claims.iss, audience: self.audience.clone(), expires_at: claims.exp, key_id: header.kid, tenant_id: claims.tenant_id, session_id: claims.sid, policy_version: claims.policy_version })
    }
}

#[cfg(test)]
mod tests {
 use super::*;
 use ring::{rand::SystemRandom,signature::{Ed25519KeyPair,KeyPair}};
 use serde_json::json;
 #[test] fn verifies_ed25519_jwt_and_claims() {
  let pk=Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
  let kp=Ed25519KeyPair::from_pkcs8(pk.as_ref()).unwrap();
  let enc=|b:&[u8]|URL_SAFE_NO_PAD.encode(b);
  let jwks=json!({"keys":[{"kty":"OKP","crv":"Ed25519","alg":"EdDSA","use":"sig","kid":"k1","x":enc(kp.public_key().as_ref())}]}).to_string();
  let v=JwtVerifier::from_jwks_json(&jwks,"issuer","api").unwrap();
  let h=enc(br#"{"alg":"EdDSA","typ":"JWT","kid":"k1"}"#);
  let c=enc(json!({"sub":"u1","iss":"issuer","aud":"api","exp":2000,"nbf":1000,"tenant_id":"org1"}).to_string().as_bytes());
  let msg=format!("{h}.{c}"); let token=format!("{msg}.{}",enc(kp.sign(msg.as_bytes()).as_ref()));
  assert_eq!(v.verify(&token,1500).unwrap().subject,"u1");
  assert!(v.verify(&token,2001).is_err());
  assert!(JwtVerifier::from_jwks_json(&jwks,"issuer","wrong").unwrap().verify(&token,1500).is_err());
 }
}
