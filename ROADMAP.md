# hAusWeis — проектный Roadmap

Живой план верхнего уровня. Продуктовые границы фиксируются в [Product Vision](docs/product/product-vision.md), технические решения — в ADR и профильной документации.

## Продуктовые решения

- Основная аудитория: частный заказчик (owner journey); компании и специалисты — участники исполнения.
- Первый рынок: Латвия.
- Контроль качества: risk-based inspection с обязательными нормативными контрольными точками и эскалацией независимому специалисту.
- Платежи/escrow: вне платформы в MVP.
- House Passport: каноническая запись управляется платформой hAusWeis; заказчик имеет доступ, экспорт и контролируемую передачу. См. [ADR-0025](docs/adr/0025-platform-managed-house-passport.md).
- MVP: собственный проект и загрузка документации, участок, план этапов, назначение исполнителей, evidence, AI-assisted review, экспертная эскалация, замечания/повторная проверка и House Passport. Полноценные marketplaces и in-platform payments — позже.

## Архитектурные принципы

- Вертикальные сценарии доводим от Protobuf-контракта до PostgreSQL, событий, workflow и проверок.
- Protobuf — единый формат; ConnectRPC over HTTP(S) для обычных API, Centrifugo/WebSocket для realtime.
- SPA — Rust/WASM + Dominator + FRP; Rollup + @wasm-tool/rollup-plugin-rust. До готовности backend-контрактов допускается только mock-only каркас.
- Отдельного application Gateway/BFF нет: NGINX отвечает за edge policy, общий hausweis-service-runtime — за service security baseline, доменные сервисы — за ACL и бизнес-авторизацию. См. ADR-0023 и ADR-0024.
- Temporal OSS отвечает за durable workflows; PostgreSQL — основное транзакционное хранилище; NATS JetStream — события/outbox; Redis + Centrifugo — realtime; S3-compatible object storage — файлы.
- Не создавать отдельный deployable для каждого доменного контекста без обоснованной автономной ответственности и владения данными.
- Новые public RPC допускаются только после security gate из ADR-0024 и матрицы baseline.

## Ближайшая техническая последовательность

1. Завершить аудит Connect error mapping и contract tests всех уже опубликованных public RPC.
2. Завершить runtime/edge security baseline и default-deny/public RPC consistency.
3. Стабилизировать существующие Identity, Organization и House Passport backend contracts.
4. Не менять SPA в рамках backend/product documentation work; frontend остаётся зоной ответственности владельца проекта.

## Продуктово-архитектурные этапы

| Этап | Результат | Зависимости / критерий выхода | Состояние |
|---|---|---|---|
| P0. Product definition | Product Vision, MVP scope, ADR-0025, glossary, pilot hypotheses | Зафиксированы owner / Latvia / risk-based / no-payments / platform-managed passport | Документация подготовлена |
| P1. Latvia compliance foundation | Реестр нормативных источников, редакций, применимости и экспертных владельцев; legal/data governance review | Проверены источники, ответственность и ограничения AI; определены обязательные проверки | Source Register v0.1 подготовлен; требуется экспертная проверка применимости и требований |
| P2. Construction Project foundation | Проект строительства, участок, owner context, immutable Project Baseline, audit/outbox и ConnectRPC | Protobuf, PostgreSQL, owner-scoped RPC, contract/integration CI | Реализовано: PR #45 merged; см. [Construction Project Service Foundation v0.1](docs/architecture/construction-project-service-foundation-v0.1.md) |
| P3. Project documents & evidence | Upload собственного проекта, immutable versions, metadata, object storage, provenance и scoped access | MIME/size validation, quarantine + malware scanning, short-lived URLs, SHA-256, audit/outbox, integration CI | P3.1 persistence/domain foundation в реализации: PostgreSQL schema, immutable version/audit records, upload lifecycle model и unit/DB migration CI; storage adapter и RPC handlers ещё не реализованы |
| P4. Construction planning | Шаблоны этапов, зависимости, checkpoints, обязательные evidence и версия плана | Пилотный тип дома и согласованный stage catalogue | Stage Catalogue v0.1 и Pilot House Profile v0.1 подготовлены; требуется экспертная валидация |
| P5. Contractor participation | Профили/специализации, приглашение на этап, scope, сроки, contract records, scoped ACL | Organization/Identity integration; payments остаются вне платформы | Запланировано |
| P6. Quality & risk engine | Deterministic checks, risk model v1, AI-assisted findings с provenance и rule/model version | Экспертно проверенный ruleset; тестовый набор; human override audit | Risk Matrix v1 подготовлена; требуется экспертная калибровка и Latvian compliance validation |
| P7. Technical supervision | Назначение независимого специалиста, заключения, conflict-of-interest controls | Квалификационные критерии и процесс независимого назначения | Запланировано |
| P8. Correction & acceptance workflow | Замечания, сроки, evidence устранения, повторная проверка, решение о приёмке | Temporal workflows, идемпотентность, cancellation/retry, audit | Запланировано |
| P9. House Passport MVP | Каноническая история, материалы, исполнители, проверки, гарантии, export | Provenance, append-only events, access/export/retention policy | Запланировано |
| P10. Latvia pilot | Ограниченный пилот на одном типе дома/наборе этапов и реальных специалистах | Подтверждённый Pilot House Profile, экспертно утверждённые checks, end-to-end acceptance criteria, security/privacy review, operational support | Запланировано |
| P11. Marketplace expansion | Полный каталог архитектурных проектов и contractor discovery/offers | Доказанная ликвидность спроса/предложения, лицензии проектов, trust/safety | После MVP |
| P12. Payments & lifecycle services | In-platform billing/escrow и эксплуатация дома | Отдельный legal, payments-provider и risk assessment | Отложено |

## Архитектурные спецификации

- [SPA API Contract Foundation v0.1](docs/architecture/spa-api-contract-foundation-v0.1.md) — исходный каталог Protobuf/ConnectRPC API и readiness-модель.\n- [Frontend API Integration Contract v1.0](docs/architecture/frontend-api-integration-contract-v1.0.md) — RPC request/response field handoff, подтверждённые backend semantics, retry/error behavior и явные readiness gaps; не меняет SPA.
- [ADR-0026: Object Storage for Project Documents and Evidence](docs/adr/0026-object-storage-for-project-documents-and-evidence.md) — provider-neutral S3-compatible storage, private quarantine/clean namespaces, short-lived upload/download capabilities, malware scanning, integrity, retention and EU residency gates.
- [Project Documents Service Specification v0.1](docs/architecture/project-documents-service-specification-v0.1.md) — P3.1 domain model, RPC surface, upload lifecycle, authorization, persistence, scanning and test plan.

## Продуктовые спецификации

- [Construction Stage Catalogue v0.1](docs/product/construction-stage-catalogue.md) — жизненный цикл дома, этапы ST-00…ST-16, checkpoints, hold points, evidence и правила приёмки.
- [Stage Risk Matrix v1](docs/product/stage-risk-matrix-v1.md) — L×S×D risk scoring, R1/R2/R3, override-триггеры, abstention и обязательная экспертная эскалация.
- [Latvian Compliance Source Register v0.1](docs/product/latvian-compliance-source-register-v0.1.md) — начальный каталог официальных нормативных источников, BIS, применимости и процесса версионирования требований.
- [Pilot House Profile v0.1](docs/product/pilot-house-profile-v0.1.md) — предлагаемый baseline индивидуального дома для первого пилота, ограничения scope, инженерные гипотезы и критерии экспертной валидации.
- [Pilot Checkpoint & Evidence Matrix v0.1](docs/product/pilot-checkpoint-evidence-matrix-v0.1.md) — пилотные контрольные события PH-00…PH-14, evidence provenance, Hold Point policy, роли reviewers и AI abstention.
- [Construction Requirements Traceability Model v0.1](docs/product/construction-requirements-traceability-model-v0.1.md) — цепочка source edition/provision → requirement → applicability → project rule → checkpoint/evidence → authorized decision → Passport event.
- [Construction Domain Data Ownership & Event Model v0.1](docs/product/construction-domain-data-ownership-event-model-v0.1.md) — владельцы канонических данных, агрегаты, event envelope, каталог событий и House Passport projection.

## Доменные контексты (логические границы)

| Контекст | Ответственность |
|---|---|
| Identity / Organization / Access Control | Личность, компании, membership и scoped permissions |
| House Passport | Каноническая запись и жизненный цикл паспорта |
| Construction Project | Участок, строительный проект, участники и связи |
| Project Catalog | Каталог, авторы, лицензии и версии архитектурных проектов |
| Contractor Registry | Профили, специализации и подтверждённые квалификации |
| Construction Planning | Этапы, зависимости, checkpoints и версии плана |
| Contract Records | Scope, сроки, стоимость и договорные документы без движения денег |
| Evidence & Documents | Файлы, metadata, provenance, версии и retention |
| Quality & Inspection | Risk assessment, rulesets, AI findings, замечания и приёмка |
| Technical Supervision | Независимые специалисты и экспертные заключения |
| Workflow / Notifications | Долгоживущие процессы и уведомления |

Это логические bounded contexts, а не автоматическое решение о количестве микросервисов. Сервисы выделяются по владельцу данных и автономной бизнес-ответственности.

## Существующие платформенные этапы

| Этап | Содержание | Состояние |
|---|---|---|
| 0. Архитектурный фундамент | ADR, Rust workspace, Protobuf, ConnectRPC, PostgreSQL, NATS, Redis/Centrifugo, Temporal, CI | Частично реализован |
| 1. Identity и безопасность | Регистрация/вход, сессии, verified actor context, authorization, security tests | В работе |
| 2. Организации — backend contract | OrganizationService RPC, auth, ошибки, миграции, outbox/events, integration tests | В работе |
| 3. SPA foundation | Rust/WASM + Dominator, FRP state/signals, routing, shell, mock-only API boundary | Каркас; не изменять в рамках текущей работы |
| 4. Сквозной сценарий организации | CreateOrganization UI → ConnectRPC → service → PostgreSQL/outbox; browser tests | После backend security gates; SPA реализует владелец frontend |
| 5. Organizations & membership | Get/Update, ListMembers, InviteMember, AcceptInvitation, RevokeInvitation | Запланировано |
| 6. Access Control | Roles, permissions, bindings, policy evaluation | Запланировано |
| 7. House Passport backend | Существующий профиль/паспорт, расширение под platform-managed record semantics | Частично реализован; требуется продуктовая сверка |
| 8. Notifications | Worker, provider adapters (в т.ч. Unisender Go), templates, webhooks | Базовая инфраструктура в main; интеграция требует конфигурации |
| 9. Realtime | Centrifugo, subscriptions, presence/events, reconnect and authorization | Запланировано |
| 10. Durable workflows | Temporal workflows/activities, retries, compensation, visibility | Инфраструктурная основа; доменные workflows впереди |
| 11. Production readiness | Observability, backups, load/security tests, deployment, secrets, SPF/DKIM/DMARC при появлении домена | Запланировано |

## SPA — границы ответственности

Подробное техническое задание: [docs/frontend/spa-foundation.md](docs/frontend/spa-foundation.md).

- SPA не изменяется в рамках данного продуктового и backend roadmap.
- До стабилизации backend contracts SPA остаётся mock-only.
- FRP gate: authoritative facts → pure signal derivations → signal-bound DOM; без mirrored derived state и imperative DOM mutation.
- Реализация frontend и подключение реальных RPC выполняются владельцем SPA после готовности backend contracts.

## Definition of Done

- Protobuf contract согласован, совместим и покрыт contract tests.
- Авторизация основана на verified actor context; actor IDs из тела запроса не считаются доверенными.
- Доступ к каждому проекту, этапу, evidence и паспорту проверяется на backend по scoped ACL.
- Записи и события имеют provenance, audit и версионирование.
- Файлы доступны только через авторизованный механизм; чувствительные данные не попадают в логи.
- AI findings содержат ссылки на доказательства, версии модели/ruleset и ограничения; AI не подменяет экспертное заключение.
- Обязательные по закону проверки не могут быть пропущены risk score.
- Долгие процессы устойчивы к retry, duplicate delivery и worker restart.
- House Passport экспортируем и не допускает незаметного переписывания истории.
- SPA не изменяется без отдельного поручения владельца frontend.
- Документация отражает фактически реализованное состояние; наличие плана не считается реализацией.
