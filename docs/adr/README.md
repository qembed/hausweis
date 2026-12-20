# Architecture Decision Records

| ADR | Decision | Status |
|---|---|---|
| [0001](./0001-microservice-boundaries.md) | Доменные границы и независимо развёртываемые сервисы | Принято |
| [0002](./0002-authentication-jwt.md) | JWT authentication и локальная проверка | Принято |
| [0003](./0003-authorization-acl.md) | RBAC и resource-based authorization через ACL | Принято |
| [0004](./0004-postgresql-database-per-service.md) | PostgreSQL database-per-service и роли | Принято |
| [0005](./0005-nats-jetstream.md) | NATS JetStream | Принято |
| [0006](./0006-outbox-inbox-saga.md) | Outbox, Inbox и правила межсервисных процессов | Принято |
| [0007](./0007-api-versioning-openapi.md) | HTTP API versioning и OpenAPI | Принято |
| [0008](./0008-realtime-websocket-messagepack.md) | Realtime WebSocket/MessagePack | Заменено ADR-0014 |
| [0009](./0009-object-storage-documents.md) | S3-compatible Object Storage и Document Service | Принято; внедрение по этапу |
| [0010](./0010-audit-retention.md) | Аудит и retention | Принято |
| [0011](./0011-frontend-dominator-frp.md) | Dominator + FRP | Принято |
| [0012](./0012-deployment-observability-dr.md) | Deployment, observability и DR | Принято |
| [0013](./0013-temporal-workflow-orchestration.md) | Temporal Durable Execution | Принято; инфраструктура включена |
| [0014](./0014-protobuf-contract-standard.md) | Protobuf как единый внутренний контрактный стандарт | Принято |
| [0015](./0015-protobuf-rust-runtime.md) | Rust Protobuf runtime и разделение message/gRPC crates | Заменено ADR-0018 |
| [0016](./0016-domain-service-runtime.md) | Независимый runtime доменных сервисов | Принято |
| [0017](./0017-centrifugo-realtime.md) | Centrifugo + Redis для Realtime fan-out и recovery | Принято |
| [0018](./0018-connectrpc-buffa.md) | ConnectRPC + Buffa как RPC и Protobuf runtime | Принято |
| [0019](./0019-nginx-api-gateway.md) | NGINX API Gateway | Заменено ADR-0023; NGINX остаётся edge reverse proxy |
| [0020](./0020-auth-context-and-jwks.md) | Общий auth-context и Ed25519 JWKS | Принято |
| [0021](./0021-customer-owned-house-passport.md) | Клиент-человек, независимость от Organization и делегирование доступа | Принято; уточнено ADR-0025 |
| [0022](./0022-house-passport-service.md) | House Passport aggregate, ownership и API | Принято; семантика паспорта уточнена ADR-0025 |
| [0023](./0023-browser-connectrpc-direct.md) | Прямой ConnectRPC-доступ браузера к backend; без отдельного Gateway | Принято |
| [0024](./0024-edge-and-service-runtime-security.md) | Edge policy и security baseline сервисного runtime | Принято; уточняет ADR-0023 |
| [0025](./0025-platform-managed-house-passport.md) | Platform-managed House Passport и risk-based construction assurance | Принято |

Номера ADR стабильны и не переиспользуются. Изменение принятого решения оформляется новым ADR, а не переписыванием истории.
