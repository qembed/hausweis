# Security baseline — status matrix

Матрица связывает требования ADR-0024 и `service-runtime-security.md` с текущим состоянием, ответственностью и доказательствами. Это рабочий реестр, а не утверждение о прохождении проверок.

**Статусы**
- **Частично** — часть механизма присутствует, но полный набор требований/тестов не подтверждён.
- **Не подтверждено** — по текущему review нет достаточного доказательства реализации и тестирования.
- **Запланировано** — требуется отдельная реализация.
- **Проверить** — нужен целевой аудит текущего кода и deployment-конфигурации.

| Требование | Текущий статус по review | Ответственный | Обязательное доказательство / тест |
|---|---|---|---|
| JWT signature, issuer, audience, expiry; fail-closed при ошибке конфигурации | Частично; базовая JWT-проверка уже присутствует, полный набор негативных тестов перепроверить | Identity / service runtime | Unit tests для отсутствующего/искажённого токена, signature, issuer, audience, expiry и отсутствующей конфигурации |
| Verified actor context; запрет подмены actor headers | Частично подтверждено в service runtime; PR #30 проверяет, что actor берётся только из валидного JWT, а поддельные actor headers игнорируются | Service runtime + каждый доменный сервис | Negative tests: spoofed `x-actor-id`/`x-user-id` не меняют verified subject; без Bearer JWT запрос получает 401. ConnectRPC 0.9.1 переносит HTTP extensions в `RequestContext`; доменные handlers читают `VerifiedActorContext` из extensions |
| Request-id и tracing propagation | Частично реализовано в shared runtime: входящий `x-request-id` принимается только при безопасном формате (иначе генерируется UUID), значение доступно через request extensions, возвращается в response header и включается в `http.request` span вместе с method/path/status. Нужна отдельная проверка NGINX edge policy и production exporter | Platform / service runtime | Runtime middleware tests проверяют передачу ID в handler extension, response header и замену некорректного ID; tracing span содержит тот же ID. Отдельно проверить edge overwrite/forwarding и экспорт trace в deployment |
| Deadline, cancellation и body limits в runtime | Реализовано на runtime уровне: HTTP body ограничен 1 MiB; запросы ограничены 30 секундами, `Connect-Timeout-Ms` может только уменьшить deadline. По истечении времени downstream future отменяется, клиент получает 504 / `deadline_exceeded`. Edge-level limits/timeouts и реальная клиентская disconnect propagation остаются отдельной проверкой | Platform / service runtime | Unit tests: oversized body получает 413; короткий deadline получает 504 и Drop guard подтверждает отмену handler future. Deployment tests для NGINX и клиентского disconnect ещё нужны |
| Единый Connect error mapping без утечки внутренних деталей | Частично реализовано: shared runtime helpers дают безопасные `INTERNAL`/`UNAVAILABLE`; Identity, Organization и House Passport используют их для внутренних/DB/dependency failures. Полный RPC contract coverage и аудит остальных сервисов ещё нужны | Service runtime + владельцы RPC | Contract tests на каждый класс ошибок; отсутствие SQL/stack/secret в ответах; проверить все доменные handlers и сериализованный Connect envelope |
| Redaction Authorization, Cookie, секретов и чувствительных payloads | Не подтверждено | Platform / service runtime | Проверка захваченных log events на отсутствие секретов и raw sensitive payloads |
| Health/readiness с минимальным раскрытием | Исправлено в service runtime: клиент получает обобщённый `UNAVAILABLE` (`service temporarily unavailable`); подробности SQLx не включаются в общий публичный error mapping | Service runtime | Unit test проверяет отсутствие PostgreSQL URL, hostname и port в публичной ошибке; backend CI PR #28 прошёл |
| Public/internal listener isolation и default-deny routing | Частично: default-deny на двух уровнях. NGINX (`nginx.conf` и `nginx.tls.conf`) публикует только точные `location =` для 14 методов, CI проверяет их число, exact-match и совпадение списков. Runtime отвечает 404 на любой необъявленный путь до аутентификации (unit-тесты). Раздельный internal listener и deployment tests внешней недоступности internal RPC не подтверждены. В CI реально выполняются только `nginx -t`, статический разбор конфигов и запрос неизвестного метода к Identity напрямую, без NGINX | Platform / deployment | Deployment tests: internal RPC недоступен снаружи; unknown method не маршрутизируется |
| Descriptor-driven public RPC allowlist; запрет случайной публикации | Частично: списки методов объявляются вручную в каждом сервисе (`run_with_routes_and_connect_method_policies`) и в NGINX; их согласованность проверяется только статически. Protobuf options и generated manifest не реализованы | Platform / Protobuf tooling | CI проверяет generated manifest, отсутствие internal methods в public routes и fail-closed для неизвестных options |
| Workload identity для service-to-service | Целевой механизм mTLS; реализация не подтверждена | Platform / service runtime | Negative tests на недоверенную workload identity и разрешённые service-to-service method scopes |
| Делегирование user context между сервисами | Не определено полностью; forwarding пользовательского JWT без audience restriction недопустим | Identity / platform / владельцы сервисов | Тесты service-specific audience, ограниченных permissions и запрета spoofed actor context |
| Делегирование в Temporal workflows после expiry пользовательской сессии | Запланировано; нужен подписанный initiator context и delegation ceiling | Workflow platform / владельцы workflows | Тесты подписи initiator, workload identity worker, истечения/ограничения delegation |
| Actor-level quotas для чувствительных операций | Не подтверждено; текущих IP limits недостаточно | Владельцы доменных сервисов | Тесты лимитов по verified actor для CreateOrganization, CreatePassport и иных чувствительных операций |
| Enumeration-safe ответы и единая семантика ALREADY_EXISTS / FAILED_PRECONDITION | Частично описано в baseline; требуется закрепить в контрактах RPC | Владельцы Protobuf contracts / сервисов | Contract tests для anonymous/foreign resource и конфликтов уникальности/состояния |
| Outbox publisher/relay и inbox consumers | Не подтверждено для полного event delivery path | Messaging / владельцы сервисов | Integration test: committed outbox event доставляется, повторная доставка идемпотентна, consumer checkpoint сохраняется |
| Закрытие и защита публичных security-sensitive endpoints (включая reset_password) | Проверить; в review отмечен потенциально открытый reset_password | Identity | Auth/abuse tests, enumeration checks, rate limits и negative tests на доступ без требуемого proof |
| JWKS rotation и key rollover | Запланировано / проверить фактическую реализацию | Identity | Тесты overlap старого/нового ключа, неизвестного kid, истечения и удаления старого ключа |
| Разделение миграционной и runtime DB identities | Не подтверждено; миграции при старте используют общий pool по имеющимся данным review | Database / platform | Deployment test: runtime DB role не имеет DDL; migrator credentials не доступны runtime |
| Centrifugo authorization и subscription boundaries | Проверить отдельным review | Realtime / domain owners | Negative tests на unauthorized channel subscribe/publish и ограничения client token |
| Security review при изменении public/internal exposure | Запланировано | Maintainers / security reviewers | CODEOWNERS или обязательная review policy для Protobuf exposure options и edge routing manifest |

## Границы этого реестра

- Строки со статусом «Проверить» не означают, что проблема подтверждена; это явно обозначенные точки аудита.
- Наличие инфраструктурного компонента не считается доказательством выполнения security control без негативных тестов.
- До закрытия обязательных пунктов service runtime baseline новые RPC не публикуются на public listener.
- SPA/frontend implementation и frontend-specific token storage здесь намеренно не оцениваются: это отдельная работа и отдельная зона ответственности.
- Изменение статуса допускается только со ссылкой на PR/commit и тест или deployment evidence.


## ConnectRPC error mapping audit

The shared runtime mapping (`internal_error`, `unavailable_error`, `database_error`) is used by Identity, Organization, and House Passport services. House Passport's remaining internal failures now use the shared safe `INTERNAL` mapping. Access Control currently exposes no RPC handlers; its crate contains migration support only. Public RPC contract tests remain a separate follow-up and are not considered complete by this audit.
