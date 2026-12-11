# Domain event contracts

All domain events published through NATS JetStream use the canonical envelope in [event-envelope.v1.schema.json](./event-envelope.v1.schema.json). NATS subjects use `hausweis.<event_type>.v<event_version>` (for example `hausweis.organization.membership.activated.v1`); the envelope's `event_type` itself never embeds the version suffix.

## Rules

- `event_id` is a globally unique UUID used for Inbox deduplication.
- `event_type` is a stable past-tense fact name; the payload schema is versioned independently through `event_version`.
- `producer` is a stable deployable identifier such as `organization-service`, not a process name or arbitrary domain noun.
- `tenant_id` is the tenant boundary when applicable; use null for platform-wide facts.
- `subject` always identifies the primary aggregate/resource as `{type,id}`. Do not add competing envelope fields such as `passport_id` or `subject_id`.
- `correlation_id` joins a complete business interaction. `causation_id` identifies the immediate command/event that caused this fact and is null only for an originating event.
- `payload` contains the event-specific public contract, never a database row dump.
- Producers write Outbox rows in the same transaction as domain state. Consumers persist Inbox/deduplication and business effects transactionally where possible.
- Delivery is at-least-once. Consumers must be idempotent and use bounded retries with quarantine/DLQ handling.
- NATS carries facts and independent reactions. Temporal orchestrates durable multi-step business processes; do not implement the same process in both mechanisms.

## Example

```json
{
  "event_id": "d2719b45-2f21-4a2d-8f5a-58dfe2e2e8a4",
  "event_type": "organization.membership.activated",
  "event_version": 1,
  "occurred_at": "2026-12-11T12:00:00Z",
  "producer": "organization-service",
  "tenant_id": "a9d11d68-47d1-4f4b-8b3c-bb6b32a5d19f",
  "subject": { "type": "membership", "id": "8c2f35b9-7b6f-4f2d-8e10-3a4f9d1c7b10" },
  "correlation_id": "2e9b5b40-5a0e-4e8d-a1f0-98b0e8c43f0a",
  "causation_id": "e37b49a2-1c54-4bdb-b7a4-4d0d5f7c8e11",
  "payload": {
    "organization_id": "a9d11d68-47d1-4f4b-8b3c-bb6b32a5d19f",
    "user_id": "c1b2a3d4-e5f6-47a8-9012-3456789abcde"
  }
}
```

Every new event type must add its own payload schema and contract tests before a consumer depends on it.
