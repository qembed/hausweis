# ADR-0007: HTTP API versioning и OpenAPI

- Статус: Принято

## Решение

Внешний и внутренний HTTP API используют REST/JSON и префикс `/api/v1`. Контракты описываются OpenAPI до интеграции потребителей. Breaking changes требуют новой major API version; additive compatible changes допускаются в текущей версии. Ошибки имеют единый envelope с code, safe message и request_id.

Используются cursor pagination, Idempotency-Key для повторяемых команд, UTC RFC 3339 и UUID/ULID как строки. Internal APIs доступны только в private network и требуют service identity.

## Последствия

- Клиенты и сервисы генерируют/проверяют типы из OpenAPI.
- Contract tests обязательны для межсервисных интеграций.
