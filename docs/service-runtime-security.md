# Service runtime security baseline

Нормативный baseline в поддержку [ADR-0024](adr/0024-edge-and-service-runtime-security.md), уточняющего архитектурное решение ADR-0023.

**Правило публикации:** новые RPC можно разрабатывать и тестировать до выполнения baseline, но нельзя экспонировать на public listener. Исключение возможно только через отдельное документированное решение с владельцем, сроком действия и компенсирующими мерами. Фактическое состояние требований отслеживается в [security baseline status matrix](security-baseline-status.md).

## Listener model

- Public listener: только RPC, явно разрешённые Protobuf policy, плюс минимальные health/readiness endpoints.
- Internal listener: внутренние RPC; bind только на private interface/network. Не публиковать через ingress, host port или public load balancer.
- Временное использование одного listener допустимо только при отсутствии internal RPC и при default-deny routing. Разделение должно быть реализовано до появления первого internal-only метода.
- Сетевая изоляция internal listener — необходимая временная граница, но не замена workload authentication.

## Request lifecycle

1. Edge назначает/валидирует request-id и передаёт его downstream. Runtime повторно проверяет формат `x-request-id`; некорректное значение заменяется случайным UUID. Request ID не является credential и не используется для авторизации.
2. Runtime помещает типизированный `RequestId` в HTTP extensions, возвращает `x-request-id` в ответе и оборачивает полный request lifecycle в `http.request` tracing span с request-id, method, path и итоговым status. Query string не включается в span, чтобы не записывать потенциально чувствительные параметры.
3. Runtime ограничивает размер входящего HTTP body значением 1 MiB. Это применяется ко всем маршрутам, включая ConnectRPC.
4. Runtime задаёт максимальный request deadline 30 секунд. Connect-клиент может передать `Connect-Timeout-Ms`, чтобы запросить более короткий срок; runtime никогда не увеличивает свой максимум. По истечении срока downstream future отменяется, а клиент получает HTTP 504 с Connect error code `deadline_exceeded`. Отмена при разрыве клиентского соединения зависит также от поведения нижележащего HTTP/Connect stack и проверяется deployment/integration тестами.
5. Runtime допускает только точные пути, которые сервис объявил как public или protected (default deny); любой другой путь получает 404 до аутентификации и не доходит до ConnectRPC router. Объявленные protected-методы и runtime-методы требуют bearer token: runtime проверяет его и формирует verified user context. Public-методы JWT не требуют. Метод, который реализован, но не объявлен сервисом, не маршрутизируется.
6. Для internal calls отдельно проверяется workload identity (целевой механизм — mTLS).
7. Доменный handler выполняет resource-level authorization и бизнес-валидацию.
8. RPC handlers используют shared error-mapping helpers для безопасных `INTERNAL`/`UNAVAILABLE`; ConnectRPC сериализует возвращённый `ConnectError` в стандартный envelope.
9. Structured logs содержат request-id, service, method, outcome и latency, но не bearer token, cookies, secret values или raw sensitive payloads.

## Error mapping

| Ситуация | Connect code |
|---|---|
| Нет/невалидный токен | UNAUTHENTICATED |
| Нет права на ресурс/операцию | PERMISSION_DENIED |
| Ресурс отсутствует или его существование нельзя раскрывать | NOT_FOUND |
| Ошибка входных данных | INVALID_ARGUMENT |
| Конфликт уникальности/уже существующий ресурс | ALREADY_EXISTS |
| Нарушен предварительный инвариант/переход состояния | FAILED_PRECONDITION |
| Превышен лимит | RESOURCE_EXHAUSTED |
| Deadline истёк | DEADLINE_EXCEEDED |
| Временная зависимость недоступна | UNAVAILABLE |
| Неожиданная внутренняя ошибка | INTERNAL с безопасным сообщением |

Для каждого RPC контракт должен однозначно определить, что считается конфликтом уникальности, а что — нарушением предварительного условия. Нельзя выбирать code ситуативно для одного и того же класса ошибок.

Shared runtime предоставляет `internal_error`, `database_error` и `unavailable_error`: неожиданные ошибки получают стабильное безопасное сообщение (`INTERNAL` / `internal server error`), временные сбои зависимостей — `UNAVAILABLE` / `service temporarily unavailable`. В логах остаются только статические service/operation labels; raw SQLx/provider error не включается в этот общий путь. Identity, Organization и House Passport используют эти helpers для инфраструктурных и внутренних ошибок. Доменные коды (`INVALID_ARGUMENT`, `NOT_FOUND`, `PERMISSION_DENIED`, `ALREADY_EXISTS`, `FAILED_PRECONDITION`, `ABORTED`, `RESOURCE_EXHAUSTED`) выставляются на уровне RPC там, где известна бизнес-семантика.

## Required tests

- отсутствие токена, malformed token, неверные signature/issuer/audience, expiry;
- verified actor context не может быть подменён входящими actor headers;
- unknown RPC и internal-only RPC не доступны через public listener;
- internal listener не привязан к публичному интерфейсу в deployment tests;
- request-id сохраняется сквозь edge/runtime, доступен handler через `RequestContext::extensions()`, попадает в response header и tracing span;
- Authorization/Cookie/secret поля redacted в логах;
- ошибки не раскрывают SQL, stack traces или секреты;
- runtime ограничивает body до 1 MiB и deadline до 30 секунд; edge-level body/deadline limits также обязательны и проверяются отдельно;
- domain ACL тестируется независимо от факта валидного JWT;
- readiness/health не раскрывают connection strings, SQL errors, внутренние адреса или stack traces.
