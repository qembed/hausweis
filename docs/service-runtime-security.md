# Service runtime security baseline

Нормативное приложение к ADR-0023. Все новые Rust services обязаны использовать этот baseline до публикации endpoints.

## Listener model

- Public listener: только RPC, явно разрешённые Protobuf policy, плюс минимальные health/readiness endpoints.
- Internal listener: внутренние RPC; bind только на private interface/network. Не публиковать через ingress, host port или public load balancer.
- Временное использование одного listener допустимо только при отсутствии internal RPC и при default-deny routing. Разделение должно быть реализовано до появления первого internal-only метода.

## Request lifecycle

1. Edge назначает/валидирует request-id и передаёт его downstream.
2. Runtime создаёт tracing span и ограничивает deadline.
3. Runtime проверяет bearer token и формирует verified user context.
4. Для internal calls отдельно проверяется workload identity (целевой механизм — mTLS).
5. Доменный handler выполняет resource-level authorization и бизнес-валидацию.
6. Runtime преобразует ошибки в единый Connect error envelope и удаляет внутренние детали.
7. Structured logs содержат request-id, service, method, outcome и latency, но не bearer token, cookies, secret values или raw sensitive payloads.

## Error mapping

| Ситуация | Connect code |
|---|---|
| Нет/невалидный токен | UNAUTHENTICATED |
| Нет права на ресурс/операцию | PERMISSION_DENIED |
| Ресурс отсутствует | NOT_FOUND |
| Ошибка входных данных | INVALID_ARGUMENT |
| Конфликт состояния/дубликат | ALREADY_EXISTS или FAILED_PRECONDITION |
| Превышен лимит | RESOURCE_EXHAUSTED |
| Deadline истёк | DEADLINE_EXCEEDED |
| Временная зависимость недоступна | UNAVAILABLE |
| Неожиданная внутренняя ошибка | INTERNAL с безопасным сообщением |

## Required tests

- отсутствие токена, malformed token, неверные signature/issuer/audience, expiry;
- verified actor context не может быть подменён входящими actor headers;
- unknown RPC и internal-only RPC не доступны через public listener;
- internal listener не привязан к публичному интерфейсу в deployment tests;
- request-id сохраняется сквозь edge/runtime и попадает в ответ;
- Authorization/Cookie/secret поля redacted в логах;
- ошибки не раскрывают SQL, stack traces или секреты;
- body/deadline limits применяются и на edge, и в runtime;
- domain ACL тестируется независимо от факта валидного JWT.
