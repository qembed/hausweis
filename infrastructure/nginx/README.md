# NGINX Gateway

The local Compose profile publishes only `127.0.0.1:8088`. Backend service ports are private to the Compose network. Centrifugo remains a separate Realtime endpoint.

## Local Identity signing key

Create a new Ed25519 key for each local environment; do not copy keys between environments:

```sh
openssl genpkey -algorithm ED25519 -out identity-ed25519.pem
openssl pkcs8 -topk8 -nocrypt -in identity-ed25519.pem -outform DER -out identity-ed25519.pk8
openssl pkey -in identity-ed25519.pem -pubout -outform DER | tail -c 32 | base64 | tr '+/' '-_' | tr -d '=\n'
```

Set `IDENTITY_ED25519_PKCS8_FILE` to the absolute path of `identity-ed25519.pk8`; Compose mounts it as a secret into Identity. Put the second output into the JWK `x` field of `IDENTITY_JWKS_JSON`, using the same `kid` as `IDENTITY_JWT_KID`. Set `IDENTITY_JWT_ISSUER` and `IDENTITY_JWT_AUDIENCE` consistently across Identity and services. Keep the private key only in a local secret file or secret manager.

The sample Compose profile uses HTTP for local development. Production must mount a TLS-enabled NGINX configuration and certificates from the platform secret manager; never commit certificates or private keys. The gateway forwards the original Authorization header and does not synthesize trusted actor headers.
