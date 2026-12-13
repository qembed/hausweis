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
| Verified actor context; запрет подмены actor headers | Проверить передачу context до handler и anti-spoof покрытие | Service runtime + каждый доменный сервис | Integration test: поддельные actor headers не меняют verified subject |
| Request-id и tracing propagation | Не подтверждено полностью | Platform / service runtime | Edge-to-handler integration test; request-id присутствует в ответе и trace |
| Deadline, cancellation и body limits на edge и в runtime | Не подтверждено полностью | Platform / service runtime | Тесты oversized body, deadline propagation, timeout и cancellation |
| Единый Connect error mapping без утечки внутренних деталей | Не подтверждено полностью; правила закреплены в baseline | Service runtime + владельцы RPC | Contract tests на каждый класс ошибок; отсутствие SQL/stack/secret в ответах |
| Redaction Authorization, Cookie, секретов и чувствительных payloads | Не подтверждено | Platform / service runtime | Проверка захваченных log events на отсутствие секретов и raw sensitive payloads |
| Health/readiness с минимальным раскрытием | Есть замечание: CheckReadiness может раскрывать текст ошибки БД | Владельцы сервисов / service runtime | Тест, что SQL error, connection string, адреса и stack trace не попадают в публичный ответ |
| Public/internal listener isolation и default-deny routing | Не подтверждено полностью; Compose network isolation сама по себе не доказывает границу | Platform / deployment | Deployment tests: internal RPC недоступен снаружи; unknown method не маршрутизируется |
| Descriptor-driven public RPC allowlist; запрет случайной публикации | Следующий этап: PR #26 использует явные per-service path lists; Protobuf options и generated manifest ещё не реализованы | Platform / Protobuf tooling | CI проверяет generated manifest, отсутствие internal methods в public routes и fail-closed для неизвестных options |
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

## Последнее изменение\n\n- PR #26: [security: enforce default-deny ConnectRPC exposure](https://github.com/qembed/hausweis/pull/26). Runtime и NGINX изменены; тесты добавлены, но до получения CI/deployment evidence статусы не считаются закрытыми.\n\n## Границы этого реестра

- Строки со статусом «Проверить» не означают, что проблема подтверждена; это явно обозначенные точки аудита.
- Наличие инфраструктурного компонента не считается доказательством выполнения security control без негативных тестов.
- До закрытия обязательных пунктов service runtime baseline новые RPC не публикуются на public listener.
- SPA/frontend implementation и frontend-specific token storage здесь намеренно не оцениваются: это отдельная работа и отдельная зона ответственности.
- Изменение статуса допускается только со ссылкой на PR/commit и тест или deployment evidence.
