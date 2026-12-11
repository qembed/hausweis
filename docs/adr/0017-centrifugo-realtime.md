# ADR-0017: Centrifugo + Redis для Realtime fan-out и recovery

- **Статус:** Принято
- **Дата:** 2026-12-12

## Контекст

hAusWeis needs scalable browser realtime subscriptions without implementing and maintaining a custom WebSocket broker.

## Решение

1. **Centrifugo** is the dedicated Realtime delivery service. It owns client connections, channel subscriptions, reconnect handling, presence and bounded publication history.
2. **Redis Engine** is enabled for Centrifugo from the start. Redis distributes publications between Centrifugo nodes and stores their bounded channel history/presence. Redis is not a business database or durable event log.
3. **NATS JetStream remains the durable business event bus.** Domain services publish Protobuf EventEnvelope messages to JetStream using the Outbox pattern. A separate Rust Realtime Publisher Worker consumes JetStream, authorizes/maps events to Centrifugo channels and publishes binary payloads through Centrifugo's server API.
4. **Do not configure Centrifugo's NATS broker.** Its NATS integration is ordinary at-most-once Pub/Sub and does not provide JetStream semantics. It also does not replace the Redis engine needed for channel recovery.
5. **Protobuf remains the application payload format.** The Centrifugo client wire protocol is Centrifugo's own protocol. The business payload carried by each publication is the original serialized Protobuf bytes; the HTTP server API uses its documented base64 binary field, or the gRPC API may carry raw bytes.
6. **Browser client:** use the official Rust `centrifuge-client` SDK (Tokio + browser/WASM target) behind a small hAusWeis adapter. The SDK handles transport framing, reconnect and subscription recovery; application payload decoding remains Protobuf.
7. **Authorization:** Identity/Access Control issue short-lived connection and per-channel subscription JWTs only after ACL checks. Browser code must never construct arbitrary authorized channels. Centrifugo validates tokens against the configured Identity JWKS endpoint. ACL revocation must actively disconnect/unsubscribe affected sessions or be bounded by short token lifetime and refresh; JWT expiry alone does not revoke an already established subscription immediately.
8. **Idempotency:** Publisher Worker acknowledges a JetStream message only after Centrifugo confirms publication. Redelivery is expected. Use the stable EventEnvelope.event_id as Centrifugo idempotency key and keep consumer/client handling idempotent.
9. **Channel naming:** `user:{id}`, `org:{id}`, `project:{id}`, `construction:{id}`, `document:{id}`, `workflow:{id}`. Channel routing is server-side policy, not client input.
10. **Source of truth:** PostgreSQL domain state remains authoritative. Centrifugo history is a short recovery cache (initially 100 publications / 300 seconds per channel); if the recovery window is exceeded, clients reload current state through the domain API.

## Consequences

- Realtime delivery is a separately deployable concern; domain services do not own WebSocket sessions.
- Redis is a required runtime dependency for horizontal Centrifugo scaling and recovery.
- JetStream retains durable events and replay responsibility; Redis retains only the recent client-facing publication window.
- At-least-once delivery across JetStream → Centrifugo is intentional; stable event IDs and idempotency keys protect against duplicate publication.
- Identity JWKS, token issuance/revocation RPCs, the Rust publisher worker and the WASM adapter are implementation work that must be completed and integration-tested before enabling authenticated production traffic.

## References

- https://centrifugal.dev/docs/server/engines
- https://centrifugal.dev/docs/server/server_api
- https://centrifugal.dev/docs/server/server_sdks
