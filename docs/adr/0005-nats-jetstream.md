# ADR-0005: NATS JetStream как транспорт доменных событий

- Статус: Принято

## Решение

Использовать NATS JetStream для асинхронного транспорта доменных событий, durable consumers, replay в пределах retention и фоновых реакций. Event contracts версионируются в `contracts/events`; все сообщения используют единый envelope v1. NATS subject: `hausweis.<event_type>.v<event_version>`; version suffix belongs to the subject, not to the envelope's `event_type`.

Публикация через Transactional Outbox, обработка через Inbox/deduplication, explicit ack, bounded retries и quarantine/DLQ. Delivery semantics — at-least-once, exactly-once не обещается. Событие — факт, не команда и не ORM dump.

NATS не является workflow engine и не заменяет Temporal для долгих координируемых процессов.

## Последствия

- Брокер не является источником истины для доменных данных.
- Consumers обязаны быть идемпотентными.
- Stream retention, replication, max age и backup задаются отдельно перед production.
