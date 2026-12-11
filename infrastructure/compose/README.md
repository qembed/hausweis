# Local infrastructure

This Compose stack exposes the NGINX API Gateway on 127.0.0.1:8088; Identity, Organization and Access Control listen only on the private Compose network. Centrifugo remains a separate Realtime endpoint on 127.0.0.1:8000. Generate a fresh Ed25519 PKCS#8 key and matching JWKS before starting the stack; see [NGINX and Identity setup](../nginx/README.md).\n\nThis Compose stack contains PostgreSQL 18.7 for business data, a separate PostgreSQL 16.16 cluster for Temporal, NATS JetStream and self-hosted Temporal with PostgreSQL persistence and Temporal UI. See [DEVELOPMENT.md](./DEVELOPMENT.md) for startup, reset and operational notes.

The stack is intentionally local-only: published ports bind to 127.0.0.1. Production requires managed secrets, TLS/mTLS, backups, restore drills, monitoring and a highly available persistence design.
