# Centrifugo Realtime

The local Compose stack runs Centrifugo v6 with the Redis engine. Redis is dedicated to Centrifugo's distributed PUB/SUB, presence and bounded channel history. It is not the hAusWeis event store.

## Topology

```text
Domain services
  └─ PostgreSQL transaction + Outbox
       └─ NATS JetStream (durable Protobuf EventEnvelope)
            └─ Rust Realtime Publisher Worker
                 └─ Centrifugo Server API (binary Protobuf payload)
                      ├─ Redis Engine (fan-out + bounded recovery history)
                      └─ Rust/WASM centrifuge-client SDK
```

Centrifugo must not be configured with its NATS broker. The NATS integration is at-most-once Pub/Sub and does not consume JetStream. The worker is the explicit bridge from durable JetStream to Centrifugo.

## Local development

1. Copy `.env.example` to `.env` and replace the local API key placeholder.
2. Start the stack with `docker compose --env-file .env --env-file infrastructure/versions.env -f infrastructure/compose/docker-compose.yml up -d`.
3. Centrifugo WebSocket endpoint: `ws://localhost:8000/connection/websocket`.
4. Centrifugo server API is internal to the Compose network; do not expose it publicly.

## Authentication and rollout gates

Compose points Centrifugo at the Identity JWKS URL `/.well-known/jwks.json`. The Identity JWKS endpoint is now implemented and returns the public Ed25519 signing key. Token-issuing Connect handlers, ACL-backed subscription-token issuance, automated key rotation and active revocation are not yet implemented. Authenticated browser subscriptions must remain disabled until those flows are implemented and tested.

The namespace list and history limits are initial defaults, not a substitute for authorization. Subscription JWTs must be issued only after ACL authorization for the exact channel. Browser clients must not be allowed to publish business events directly.

## Delivery semantics

- JetStream is the durable source and retains its own stream retention policy.
- Centrifugo Redis history is bounded to 100 publications / 300 seconds per channel.
- Publisher acknowledges JetStream only after Centrifugo reports success.
- A crash between Centrifugo publish and JetStream ack can redeliver the same event. Publish with `EventEnvelope.event_id` as idempotency key and make clients idempotent.
- If Centrifugo recovery reports that the requested position is no longer available, the client reloads authoritative state from the domain API.

The Rust Publisher Worker and browser adapter are deliberately separate deliverables; do not treat this infrastructure-only baseline as an end-to-end Realtime implementation.
