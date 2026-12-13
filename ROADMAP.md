# hAusWeis — проектный Roadmap

Живой план верхнего уровня. Технические решения и точные контракты фиксируются в ADR и профильной документации.

## Принципы
- Вертикальные сценарии доводим от интерфейса до PostgreSQL и событий.
- Protobuf — единый формат; ConnectRPC over HTTP(S) для обычных API, Centrifugo/WebSocket для realtime.
- SPA — Rust/WASM + Dominator + FRP; Rollup + @wasm-tool/rollup-plugin-rust для сборки. До готовности backend-контрактов допускается только mock-only каркас.
- Temporal OSS отвечает за durable workflows; PostgreSQL — основное транзакционное хранилище.

## Этапы
| Этап | Содержание | Состояние |
|---|---|---|
| 0. Архитектурный фундамент | ADR, Rust workspace, Protobuf, ConnectRPC, PostgreSQL, NATS, Redis/Centrifugo, Temporal, CI | Частично реализован |
| 1. Identity и безопасность | Регистрация/вход, сессии, verified actor context, authorization, security tests | В работе |
| 2. Организации — backend contract | OrganizationService RPC, auth, ошибки, миграции, outbox/events, integration tests | В работе; CreateOrganization — первый срез |
| 3. SPA foundation | Rust/WASM + Dominator, FRP state/signals, routing, shell, mock-only API boundary | Каркас |
| 4. Сквозной сценарий организации | CreateOrganization UI → ConnectRPC → service → PostgreSQL/outbox; browser tests | После этапа 2 |
| 5. Организации и участники | Get/Update, ListMembers, InviteMember, AcceptInvitation, RevokeInvitation | Запланировано |
| 6. Access Control | Roles, permissions, bindings, policy evaluation | Запланировано |
| 7. House Passport | Профиль, паспорт пользователя, документы и доменные процессы | Запланировано |
| 8. Notifications | Worker, provider adapters (в т.ч. Unisender Go), templates, webhooks | Базовая инфраструктура в main; интеграция требует конфигурации |
| 9. Realtime | Centrifugo, subscriptions, presence/events, reconnect and authorization | Запланировано |
| 10. Durable workflows | Temporal workflows/activities, retries, compensation, visibility | Инфраструктурная основа; доменные workflows впереди |
| 11. Production readiness | Observability, backups, load/security tests, deployment, secrets, SPF/DKIM/DMARC при появлении домена | Запланировано |

## Ближайшая последовательность
1. Довести CreateOrganization RPC до компилируемого и проверяемого backend-среза.
2. Зафиксировать полный OrganizationService contract: методы, request/response, auth, validation, error mapping, idempotency и event semantics.
3. Держать SPA shell в mock-only режиме; не подменять контракт случайными DTO.
4. После стабилизации контракта подключить сгенерированные Protobuf/ConnectRPC bindings и реализовать первый настоящий браузерный вертикальный сценарий.
5. Обновлять статусы и ссылки Roadmap по фактическим завершённым срезам.

## Definition of Done
- Protobuf-контракт согласован и проверен на совместимость.
- Авторизация выполняется backend по verified context; клиент не передаёт доверенные actor IDs.
- Транзакция, ограничения БД и outbox проверены тестами.
- SPA использует FRP: facts → pure derivations → signal-bound DOM; нет mirrored derived state и imperative DOM.
- Async effects имеют владельца, timeout/cancellation policy и явную обработку ошибок.
- Есть backend и browser/client integration tests, включая негативные сценарии.
- Документация, ADR и Roadmap отражают фактическое состояние.
