# Domain event contracts

All domain events published through NATS JetStream are serialized as Protobuf. The canonical transport envelope is `hausweis.events.v1.EventEnvelope` in [proto/hausweis/events/v1/event_envelope.proto](../../proto/hausweis/events/v1/event_envelope.proto). Each event payload is a separately defined, versioned Protobuf message. NATS subjects use `hausweis.<event_type>.v<event_version>` (for example `hausweis.organization.membership.activated.v1`); the envelope's `event_type` itself never embeds the version suffix.

## Rust serialization

Backend publishers and consumers use the shared `hausweis-proto` crate. Serialize the envelope with `hausweis_proto::encode_message(&envelope)`; decode received JetStream payload bytes with `hausweis_proto::decode_message::<EventEnvelope>(&payload)`. Event-specific payload bytes are encoded and decoded with the same generic helpers. The crate contains no NATS client dependency: broker connection, acknowledgements, retries and Outbox/Inbox transactions remain in the messaging adapter.

## Rules

- `event_id` is a globally unique UUID used for Inbox deduplication.
- `event_type` is a stable past-tense fact name; payload schema is versioned independently through `event_version`.
- `producer` is a stable deployable identifier such as `organization-service`, not a process name or arbitrary domain noun.
- `tenant_id` is the tenant boundary when applicable; empty string means not applicable.
- `subject_type` and `subject_id` identify the primary aggregate/resource.
- `correlation_id` joins a complete business interaction. `causation_id` identifies the immediate command/event that caused this fact.
- `traceparent` carries W3C trace context.
- `payload` contains serialized event-specific Protobuf, never a database row dump or JSON object.
- Producers write Outbox rows in the same transaction as domain state. Consumers persist Inbox/deduplication and business effects transactionally where possible.
- Delivery is at-least-once. Consumers must be idempotent and use bounded retries with quarantine/DLQ handling.
- NATS carries facts and independent reactions. Temporal orchestrates durable multi-step business processes; do not implement the same process in both mechanisms.

## Compatibility

- Never reuse field numbers. Reserve deleted field numbers and names.
- Additive optional fields are preferred; incompatible payload changes require a new event version/type.
- Buf lint and wire-compatibility checks run in CI.
