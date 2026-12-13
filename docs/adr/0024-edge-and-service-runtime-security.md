# ADR-0024: Edge policy и security baseline сервисного runtime

- **Статус:** Принято
- **Дата:** 2026-12-14
- **Уточняет:** [ADR-0023](./0023-browser-connectrpc-direct.md)
- **Область:** NGINX edge, public/internal RPC, общий service runtime, межсервисная идентичность

## Контекст

ADR-0023 закрепляет прямой ConnectRPC-доступ браузера к backend через NGINX и отсутствие отдельного application Gateway/BFF. Это решение не отменяет общих обязанностей edge и сервисного runtime. Без единого baseline разные сервисы могут по-разному обрабатывать request-id, deadlines, ошибки, логи, публичную экспозицию RPC и внутренние вызовы.

Этот ADR не меняет транспортную архитектуру и не вводит Gateway. Он уточняет, как должны быть распределены инфраструктурные и сервисные обязанности и какие условия обязательны до публикации RPC.

## Решение

1. NGINX остаётся edge reverse proxy. Он отвечает за TLS termination, routing, CORS allowlist, базовые сетевые лимиты/timeouts, request-id и безопасные edge logs. Он не выполняет доменную авторизацию.
2. Общий `hausweis-service-runtime` (либо эквивалентный общий слой, прошедший архитектурную проверку) обеспечивает единый request lifecycle, verified user context, deadline/cancellation propagation, Connect error mapping и redaction.
3. Public и internal RPC разделяются по экспозиции. Internal-only методы не публикуются через ingress, host ports или public load balancer. Неизвестные методы запрещены по умолчанию.
4. Публичный allowlist должен быть основан на явной Protobuf service/method policy. Генерация edge routes должна завершаться ошибкой при неизвестной, конфликтующей или неполной политике.
5. User identity и workload identity являются разными утверждениями. Валидный пользовательский JWT не аутентифицирует вызывающий сервис. Для межсервисных вызовов целевой механизм — mTLS с проверкой workload identity.
6. Передача пользовательского контекста между сервисами не должна основываться на доверенных actor headers. Механизм делегирования должен сохранять исходного субъекта и ограничивать audience/permissions вызываемого сервиса.
7. До реализации обязательных мер из `docs/service-runtime-security.md` новый RPC может разрабатываться и тестироваться, но не должен публиковаться на public listener. Исключения требуют отдельного документированного решения с владельцем, сроком и компенсирующими мерами.

## Разделение ответственности

### NGINX edge

- TLS termination и upstream routing по полному ConnectRPC method path.
- CORS с явным allowlist origins, methods и headers; wildcard origin с credentials запрещён.
- Request-id: валидировать входящий ID по принятой политике либо создавать новый; передавать upstream и возвращать клиенту.
- Доверять forwarded headers только от известных proxy/load-balancer hops.
- Ограничивать body/header size, соединения, частоту запросов и длительность соединений.
- Использовать default-deny для неизвестных host/path/method.
- Не записывать Authorization, Cookie, Set-Cookie, секреты и чувствительные payloads в access/error logs.

### Service runtime

- Проверять JWT signature, issuer, audience, expiry и допустимые claims.
- Формировать неизменяемый verified user context; не принимать actor identity из пользовательских headers.
- Создавать tracing context, распространять request-id и deadline, корректно обрабатывать cancellation.
- Преобразовывать внутренние ошибки в безопасные Connect error codes.
- Редактировать секреты и чувствительные персональные данные в structured logs.
- Предоставлять health/readiness без раскрытия внутренних ошибок и конфигурации.
- Применять fail-closed defaults при отсутствии auth configuration или неизвестной policy.

Runtime аутентифицирует пользователя, но не заменяет доменную авторизацию: ownership, membership, ACL, roles и permissions проверяются доменным сервисом.

### Public и internal RPC

- Public listener принимает только явно разрешённые RPC и минимальные health/readiness endpoints.
- Internal listener привязывается к private interface/network и не публикуется через ingress или host ports.
- До появления internal-only RPC допустим один listener только при default-deny routing и отсутствии внутренних методов.
- Изоляция сети — временная мера, а не полноценная workload authentication.
- Protobuf descriptors/options являются источником истины для public/internal method policy; непомеченный метод не считается публичным.

### Межсервисная идентичность и делегирование

- Workload identity подтверждает сервис-вызыватель; user identity определяет пользователя, от имени которого выполняется действие.
- Целевой механизм workload authentication — mTLS с проверкой service identity (SPIFFE-compatible реализация допустима).
- Пользовательский JWT нельзя безусловно пересылать между сервисами как универсальное полномочие.
- Для синхронного делегирования требуется service-specific audience и ограниченный набор permissions.
- Для асинхронных workflows инициатор фиксируется как проверенный подписанный контекст; worker действует со своей workload identity и ограниченной delegation policy. Истечение пользовательской сессии не должно превращаться в бессрочное пользовательское полномочие.

## Error semantics

Единые правила и обязательные негативные тесты определены в [service runtime security baseline](../service-runtime-security.md). Для конфликтов состояния необходимо выбрать детерминированное правило между `ALREADY_EXISTS` и `FAILED_PRECONDITION`; оно должно быть закреплено контрактом конкретного RPC.

Для анонимных запросов ответы не должны раскрывать существование защищённых ресурсов. Для ресурсов, недоступных текущему субъекту, предпочтителен `NOT_FOUND`, если раскрытие существования ресурса не является частью публичного контракта.

## Последствия и обязательства

- Отдельный Gateway/BFF и WebSocket-to-Connect adapter не создаются.
- До публикации новых public RPC должны выполняться требования baseline и соответствующие тесты.
- Требования, статус реализации, владелец и доказательство проверки ведутся в [security baseline status matrix](../security-baseline-status.md).
- Descriptor-driven public method policy, workload identity, безопасное делегирование и изоляция internal RPC являются отдельными задачами реализации, а не автоматически выполненными свойствами архитектурного решения.
- Любое изменение public/internal exposure policy требует security review.

## Условия пересмотра

Пересмотреть решение следует при появлении публичного партнёрского API, интеграционных ключей/квот, существенно отличающихся клиентских платформ или устойчивой потребности в клиентской композиции/кэшировании. Пересмотр не означает автоматическое создание единого Gateway: специализированный BFF допустим только при отдельном ADR.
