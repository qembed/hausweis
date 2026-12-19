# hAusWeis — проектный Roadmap

Живой план верхнего уровня. Технические решения и точные контракты фиксируются в ADR и профильной документации.

## Принципы
- Вертикальные сценарии доводим от интерфейса до PostgreSQL и событий.
- Protobuf — единый формат; ConnectRPC over HTTP(S) для обычных API, Centrifugo/WebSocket для realtime.
- SPA — Rust/WASM + Dominator + FRP; Rollup + @wasm-tool/rollup-plugin-rust для сборки. До готовности backend-контрактов допускается только mock-only каркас.
- Отдельного application Gateway/BFF нет: NGINX отвечает за edge policy, общий `hausweis-service-runtime` — за сервисный security baseline, доменные сервисы — за ACL и бизнес-авторизацию. См. [ADR-0023](docs/adr/0023-browser-connectrpc-direct.md) и [ADR-0024](docs/adr/0024-edge-and-service-runtime-security.md).
- Temporal OSS отвечает за durable workflows; PostgreSQL — основное транзакционное хранилище.
- Написание и локальное тестирование RPC не означает разрешение на его публикацию. Public RPC допускается экспонировать только после выполнения security gate из ADR-0024 и [матрицы baseline](docs/security-baseline-status.md).

## Ближайшая последовательность
1. Завершить аудит и унификацию Connect error mapping во всех RPC-сервисах.
2. Добавить contract tests для каждого публичного RPC: успешные сценарии, validation, authentication/authorization, domain errors и safe infrastructure errors.
3. Проверить public RPC exposure против security gate; не публиковать незавершённые методы.

## Этапы
| Этап | Содержание | Состояние |
|---|---|---|
| 0. Архитектурный фундамент | ADR, Rust workspace, Protobuf, ConnectRPC, PostgreSQL, NATS, Redis/Centrifugo, Temporal, CI | Частично реализован |
| 1. Identity и безопасность | Регистрация/вход, сессии, verified actor context, authorization, security tests | В работе |
| 2. Организации — backend contract | OrganizationService RPC, auth, ошибки, миграции, outbox/events, integration tests | В работе; CreateOrganization — первый непубликуемый до security gate срез |
| 3. SPA foundation | Rust/WASM + Dominator, FRP state/signals, routing, shell, mock-only API boundary | Каркас |
| 4. Сквозной сценарий организации | CreateOrganization UI → ConnectRPC → service → PostgreSQL/outbox; browser tests | После этапов 1–2 и прохождения security gate |
| 5. Организации и участники | Get/Update, ListMembers, InviteMember, AcceptInvitation, RevokeInvitation | Запланировано |
| 6. Access Control | Roles, permissions, bindings, policy evaluation | Запланировано |
| 7. House Passport | Профиль, паспорт пользователя, документы и доменные процессы | Запланировано |
| 8. Notifications | Worker, provider adapters (в т.ч. Unisender Go), templates, webhooks | Базовая инфраструктура в main; интеграция требует конфигурации |
| 9. Realtime | Centrifugo, subscriptions, presence/events, reconnect and authorization | Запланировано |
| 10. Durable workflows | Temporal workflows/activities, retries, compensation, visibility | Инфраструктурная основа; доменные workflows впереди |
| 11. Production readiness | Observability, backups, load/security tests, deployment, secrets, SPF/DKIM/DMARC при появлении домена | Запланировано |

## SPA — план реализации

Подробное техническое задание: [docs/frontend/spa-foundation.md](docs/frontend/spa-foundation.md).

| Подэтап | Содержание | Критерий завершения |
|---|---|---|
| 3.1. Foundation | Shell, authoritative state, FRP conventions, routing, 404, design tokens, responsive layout | Навигация и shell работают; derived state не дублируется |
| 3.2. Organizations mock | Frontend API port, локальный mock provider, list/create/detail | Сквозной демонстрационный сценарий работает без сети |
| 3.3. Quality | Unit tests, smoke/integration tests, доступность, production build | Основные сценарии покрыты проверками; сборка воспроизводима |
| 3.4. Integration readiness | Документированная привязка frontend port к будущим RPC, error mapping, точка подключения generated bindings | Определена граница подключения без преждевременного сетевого клиента |
| 3.5. Backend integration | Protobuf/ConnectRPC adapter и реальный сценарий Organizations | Только после стабилизации backend-контракта и прохождения security gates |

До выполнения этапов 3.1–3.4 SPA остаётся mock-only. В рамках этих этапов запрещены временный REST/JSON API, реальные сетевые вызовы и самостоятельное изобретение frontend-контрактов вместо Protobuf.

**FRP gate для каждого подэтапа:** authoritative facts → pure signal derivations → signal-bound DOM; эффекты изолированы от views и имеют lifecycle/error handling; imperative DOM mutation и mirrored derived state не допускаются.

## Ближайшая последовательность

1. Реализовать и проверить обязательный service runtime security baseline (request-id/tracing propagation — частично реализовано; body/deadline — runtime реализован, edge/deployment tests остаются; единый Connect error mapping — частично реализован, нужны contract tests и аудит всех RPC); до этого не экспонировать новые public RPC.
2. Зафиксировать полный OrganizationService contract: методы, request/response, auth, validation, error mapping, idempotency и event semantics.
3. Довести CreateOrganization до полноценного backend-среза с integration/negative tests; публикация — только после security gate.
4. Проверить public/internal RPC isolation, Protobuf exposure policy и edge routing на fail-closed поведение.
5. Держать SPA shell в mock-only режиме до стабилизации backend-контрактов.
6. После стабилизации контракта подключить сгенерированные Protobuf/ConnectRPC bindings и реализовать первый настоящий браузерный вертикальный сценарий.
7. Обновлять статусы и ссылки Roadmap по фактическим завершённым срезам.

## Definition of Done

- Protobuf-контракт согласован и проверен на совместимость.
- Авторизация выполняется backend по verified context; клиент не передаёт доверенные actor IDs.
- Транзакция, ограничения БД и outbox проверены тестами.
- SPA использует FRP: facts → pure derivations → signal-bound DOM; нет mirrored derived state и imperative DOM.
- Async effects имеют владельца, timeout/cancellation policy и явную обработку ошибок.
- Public/internal RPC разделены, публичный allowlist проверяется по Protobuf descriptors, неизвестные методы запрещены.
- Межсервисная workload identity не смешивается с user identity; mTLS/эквивалентная проверяемая workload authentication включается до широкого межсервисного взаимодействия.
- Есть backend и browser/client integration tests, включая негативные сценарии.
- Документация, ADR и Roadmap отражают фактическое состояние.
