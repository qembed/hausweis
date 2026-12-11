# hAusWeis — Infrastructure Foundation (Phase 1)

## 1. Цель и критерии завершения

Создать воспроизводимую базу для независимо развёртываемых Rust-сервисов. Результат: разработчик клонирует репозиторий, одной командой поднимает локальную инфраструктуру, собирает сервисные skeletons, выполняет миграции и тесты, проверяет health/telemetry и корректно останавливает окружение.

Organization и Access Control с первого дня остаются отдельными deployable-сервисами с собственными БД, ролями, миграциями и CI. Temporal включён в локальную инфраструктуру немедленно: PostgreSQL persistence, server, UI, Rust SDK worker foundation. Бизнес-workflow добавляется вместе с первым доменным сценарием. Kubernetes/service mesh и Redis не добавляются без измеренной необходимости; S3-compatible Object Storage вводится на этапе Document Service и первого upload vertical slice.

## 2. Начальная структура репозитория

~~~text
hausweis/
├── services/
│   ├── identity/
│   ├── organization/
│   ├── access-control/
│   └── workflow-worker/
├── infrastructure/nginx/
├── frontend/
│   ├── customer-spa/
│   ├── contractor-spa/
│   └── global-admin-spa/
├── crates/
│   ├── hausweis-proto/   # shared generated messages; native + WASM
│   ├── hausweis-rpc/     # generated ConnectRPC contracts façade
│   ├── config/
│   ├── observability/
│   ├── messaging/
│   ├── hausweis-auth-context/
│   └── api-types/
├── proto/
│   ├── hausweis/transport/v1/
│   ├── hausweis/events/v1/
│   ├── hausweis/infrastructure/v1/
│   ├── hausweis/identity/v1/
│   └── buf.yaml
├── contracts/
│   └── external/  # OpenAPI/JSON only for third-party boundaries
├── infrastructure/
│   ├── compose/
│   ├── postgres/
│   ├── nats/
│   ├── temporal/
│   └── observability/
├── docs/
└── assets/
~~~

Backend сервисы и инфраструктурные crates входят в Cargo workspace. WASM SPA могут иметь отдельные build profiles/workspace настройки, если их зависимости осложняют server builds.

## 3. Контракты и генерация Protobuf

`proto/` — единый источник истины для внутренних API, WebSocket frames, NATS events и бизнес-payload Temporal. Контракты используют package names с major version (`...v1`), не переиспользуют номера полей и проходят `buf lint` + `buf breaking` в CI.

- `hausweis-proto` генерирует общие Buffa message types, zero-copy views и ConnectRPC service bindings из всех прикладных `.proto`; crate остаётся пригодным для `wasm32-unknown-unknown`.
- `hausweis-rpc` — тонкий compatibility façade над общими ConnectRPC contracts, сгенерированными в `hausweis-proto`.
- Generated Rust output создаётся Cargo build scripts в `OUT_DIR`, не коммитится и не редактируется вручную. CI каждый раз генерирует и компилирует его из актуального `proto/`.
- Axum обслуживает HTTP и монтирует ConnectRPC router на одном listener; Centrifugo обслуживает Realtime WebSocket. ConnectRPC runtime не включает server networking в WASM contract crate.
- Temporal's own service protocol не заменяется нашими контрактами.

Внешние REST/JSON/OpenAPI схемы допустимы только для интеграций с провайдерами, которые требуют JSON; они не являются внутренним контрактным источником.

## 4. Локальная инфраструктура

### PostgreSQL

Бизнес-БД используют PostgreSQL 18.7 cluster с отдельными базами и runtime/migrator roles:
- identity_db / identity_app + identity_migrator;
- organization_db / organization_app + organization_migrator;
- access_db / access_app + access_migrator.

Temporal persistence вынесена в отдельный PostgreSQL 16.16 cluster: temporal и temporal_visibility / temporal_app + temporal_migrator. PostgreSQL 16.16 выбран потому, что Temporal указывает PostgreSQL 13–16 в матрице регулярно тестируемых версий; PostgreSQL 18 не заявлен в этой матрице на дату фиксации.

Для каждой БД выполняется REVOKE CONNECT, CREATE и TEMPORARY FROM PUBLIC; соответствующие права выдаются только runtime и migration ролям владельца. Public schema закрыта от PUBLIC; runtime role получает USAGE и DML/default sequence grants, но не CREATE/DDL. Migration role — владелец своей БД. Temporal использует отдельные базы и версионированный schema bootstrap через temporalio/admin-tools той же версии, что и server. Скрипты запускаются только на пустом volume; изменение .env не является ротацией существующих паролей.

### NATS JetStream

- JetStream включён явно.
- Stream subjects, retention, storage и max-age задаются конфигурацией.
- Durable consumers с explicit ack и bounded redelivery.
- Локальные данные disposable; описать reset procedure.
- До внедрения Outbox не считать прямую публикацию из HTTP handler атомарной с DB transaction.
- Метрики consumer lag/retry и quarantine/DLQ convention обязательны.

### Object storage

S3-compatible Object Storage — продуктовая зависимость Document Service, но не обязательный контейнер базового infrastructure bootstrap до появления первого upload vertical slice. При включении: приватные buckets, presigned upload/download, checksum, ограничения размера и MIME, malware scanning/quarantine, lifecycle/versioning. Bucket credentials никогда не попадают в browser.

### Observability

- Structured JSON logs в stdout.
- OpenTelemetry traces и W3C trace context.
- Prometheus metrics endpoint на сервис.
- Trace/log correlation.
- Не логировать пароли, токены, auth headers, документы и чувствительные персональные данные.

## 4. Rust service template

Каждый сервис — независимый binary и Docker image.

~~~text
src/
  main.rs
  config.rs
  transport/http/
    routes.rs
    errors.rs
    extractors.rs
  application/
    commands/
    queries/
    ports.rs
  domain/
    model.rs
    errors.rs
    events.rs
  infrastructure/
    postgres/
    messaging/
  telemetry.rs
migrations/
tests/
~~~

Dependency direction:

~~~text
transport (Axum) -> application (use cases) -> domain (pure)
infrastructure (SQLx/NATS/crypto) -> application ports + domain
~~~

Конвенции:
- Tokio runtime, Axum router, SQLx pool.
- Typed config; fail fast при отсутствующих или некорректных secrets.
- Graceful shutdown по SIGTERM/SIGINT.
- Explicit DB pool bounds и connect/query timeouts.
- /health/live не зависит от внешних сервисов.
- /health/ready проверяет только обязательные для обслуживания зависимости.
- /metrics закрыт от публичного доступа.
- Typed application errors → стабильные HTTP error codes.
- HTTP DTO, domain entities и persistence records разделены.
- Общие crates не содержат чужих доменных сущностей.

## 5. Границы shared crates

Разрешённые технические crates:
- config — typed environment parsing/validation;
- observability — tracing, request IDs, metrics conventions;
- messaging — event envelope и generic outbox/NATS primitives;
- hausweis-auth-context — verified actor/subject/scope claims, но не бизнес-политики;
- api-types — стабильные технические primitives.

Доменные модели и payload конкретного сервиса остаются у владельца; публичные схемы событий хранятся в contracts/events. Shared crate не должен превращать микросервисы в distributed monolith.

## 6. CI pipeline

На каждый PR:
1. cargo fmt --all -- --check;
2. cargo clippy --workspace --all-targets -- -D warnings;
3. cargo test --workspace;
4. migration validation и integration tests на ephemeral PostgreSQL;
5. contract/schema compatibility validation;
6. Docker build изменённых сервисов;
7. dependency audit и secret scan.

Для frontend:
- cargo check --target wasm32-unknown-unknown;
- native tests pure rules;
- browser smoke test после появления SPA shell.

Закрепить Rust toolchain и crate versions. Кэшировать Cargo registry/build artifacts по lockfile/toolchain/target.

## 7. Config и secrets

Typed config struct на сервис; никаких scattered env::var. Разделить required/optional settings; валидировать URLs, ports, key lengths и environment mode при старте. .env.example содержит только имена и placeholders. Production secrets — через secret manager, не в Git и не в Docker image. До public launch определить signing-key и DB credential rotation.

## 8. Первый backlog

| ID | Задача | Критерий приёмки |
|---|---|---|
| INF-01 | Pin Rust toolchain и workspace | cargo check из чистого clone |
| INF-02 | Service template | Axum HTTP + ConnectRPC skeleton запускается; RuntimeService отвечает на readiness RPC |
| INF-02b | Shared Protobuf runtime | `hausweis-proto` собирается native и wasm32; `hausweis-rpc` генерирует backend client/server stubs из общего IDL |
| INF-02a | MVP service deployables | Identity, Organization и Access Control имеют отдельные binaries/images, конфигурацию, DB roles, migrations, health endpoints и CI jobs; Organization и ACL не объединяются |
| INF-03 | PostgreSQL Compose | Три business DB на PostgreSQL 18.7, отдельный Temporal PostgreSQL 16.16 cluster с двумя DB; scoped runtime/migrator roles, REVOKE CONNECT/CREATE/TEMP FROM PUBLIC |
| INF-03a | Temporal Server + UI | Version-matched server/admin-tools, schema bootstrap, idempotent default namespace registration, healthcheck, UI доступна локально |
| INF-03b | Rust workflow-worker | Worker подключается к Temporal и регистрирует smoke workflow |
| INF-04 | SQLx migrations | Каждый сервис мигрирует только свою БД |
| INF-05 | NATS JetStream | Воспроизводимая stream/consumer config + smoke test |
| INF-06 | Config crate | Missing/invalid config даёт fail-fast |
| INF-07 | Observability crate | JSON logs, trace context, metrics |
| INF-08 | CI | fmt/lint/test/migration/build required |
| INF-09 | Developer guide | Одна команда start, одна команда stop |
| INF-10 | ADR | DB isolation, broker, service boundaries, auth reviewed |
| INF-11 | Grafana dashboards (planned) | Add only after Prometheus metrics and OTel Collector are deployed; provision versioned dashboards |
| INF-12 | S3-compatible Object Storage (planned) | Private buckets, presigned upload/download, checksum, type/size validation, malware quarantine and lifecycle policy |

## 9. Порядок выполнения

1. Проверить и закрепить фактический Rust toolchain/target.
2. Создать workspace и минимальный service template, убедиться что он собирается.
3. Создать отдельные deployable skeletons Identity, Organization и Access Control; проверить независимые сборки/images и отсутствие общей доменной модели.
4. Добавить PostgreSQL Compose, DBs и роли.
5. Подключить SQLx migrations и migration smoke test отдельно для каждого сервиса.
6. Добавить NATS JetStream и publish/consume integration test.
7. Добавить typed config и graceful shutdown.
8. Добавить structured logs, tracing, health и metrics.
9. Добавить CI и local developer guide.
10. После этого переходить к бизнес-логике Identity Service.

## 11. Зафиксированные версии (проверка на 2026-12-11)

| Компонент | Версия | Примечание |
|---|---:|---|
| Rust stable toolchain | 1.100.1 | Закреплена в `rust-toolchain.toml`; stable, не beta/nightly |
| PostgreSQL (business) | 18.7 | Последний patch поддерживаемой ветки 18; бизнес-БД |
| PostgreSQL (Temporal) | 16.16 | Текущий patch ветки 16, входящей в матрицу регулярно тестируемых Temporal версий |
| NATS Server | 2.15.3 | Последний опубликованный stable релиз на дату проверки |
| Temporal Server | 1.32.3 | Поддерживаемый `temporalio/server`, PostgreSQL persistence |
| Temporal admin-tools | 1.32.3 | Совпадает с server для schema setup/migrations |
| Temporal Rust SDK | 1.4.0 | Последний stable GA релиз на 2026-12-11; все SDK crates закреплены одной точной версией |
| Axum | 0.8.9 | Exact workspace dependency pin |
| Buffa / buffa-types | 0.9.2 | Shared Protobuf message runtime, views and code generation |
| ConnectRPC / connectrpc-build | 0.9.1 / 0.9.0 | Connect transport and generated service bindings |
| Tokio | 1.54.1 | Exact workspace dependency pin |
| SQLx | 0.9.1 | Exact workspace dependency pin |
| Serde / serde_json | 1.0.229 / 1.0.157 | Exact workspace dependency pins |
| tracing / tracing-subscriber | 0.1.44 / 0.3.23 | Exact workspace dependency pins |
| uuid / futures | 1.29.3 / 0.3.34 | Exact workspace dependency pins |
| Temporal UI | 2.60.1 | Локальный Web UI |
| Docker Compose | 5.7.0 | Рекомендуемая версия CLI; минимум v2.24.0 для нескольких --env-file |

PostgreSQL 19.0 уже выпущен и поддерживается upstream. Бизнес-кластер остаётся на 18.7. Temporal persistence пока использует отдельный PostgreSQL 16.16: документация Temporal перечисляет PostgreSQL 13–16 как версии, регулярно тестируемые перед выпуском, и указывает PostgreSQL 12+ как поддерживаемый диапазон. PostgreSQL 18 не заявлен в текущей тестовой матрице Temporal, поэтому не объединяем эти кластеры до отдельной квалификации.

Точные образы и настройки находятся в `infrastructure/versions.env` и `infrastructure/compose/docker-compose.yml`. Не использовать плавающие теги `latest`. Для Temporal использовать `temporalio/server` и `temporalio/admin-tools`; образ `temporalio/auto-setup` deprecated и запрещён для нового стека.

Rust crate dependencies в корневом `Cargo.toml` закреплены точными версиями (`=...`), а `Cargo.lock` уже закоммичен. CI и локальные сборки должны использовать `--locked`; обновление dependency graph выполняется отдельным осознанным изменением с проверкой `cargo test --workspace` и сборки worker.

## 10. Оркестрация и взаимодействие сервисов — зафиксированное решение

### 10.1. Оркестрация инфраструктуры

**Начальный этап: Docker Compose.** Он используется для локальной разработки, интеграционных тестов и первого простого развёртывания.

**Следующий этап: Kubernetes по эксплуатационной необходимости.** Переход оправдан при измеримых требованиях к нескольким узлам, высокой доступности, автоматическому масштабированию, rollout/rollback или изоляции окружений. Не вводить Kubernetes и service mesh преждевременно.

Каждый контейнер Kubernetes-friendly с первого дня: конфигурация через environment/config, secrets вне образов, stateless application instances, liveness/readiness endpoints, graceful shutdown, корректная обработка SIGTERM и явные resource limits.

### 10.2. Оркестрация взаимодействия сервисов

- Синхронный request/response между backend-сервисами: ConnectRPC + Protobuf. Browser ↔ Gateway RPC: ConnectRPC over HTTP + Protobuf; Realtime: Centrifugo WebSocket.
- Асинхронные доменные события и фоновые сообщения: NATS JetStream.
- Надёжная публикация: Transactional Outbox.
- Надёжная обработка: Inbox/idempotency, explicit ack, bounded retries и DLQ/quarantine convention.
- Корреляция: correlation_id и causation_id проходят через HTTP, события, логи и traces.
- Брокер не является источником истины; источник истины — БД сервиса-владельца.

NATS JetStream — транспорт сообщений, а не workflow engine. Сложные длительные бизнес-процессы не следует строить как набор неявных взаимных подписок.

### 10.3. Долгие бизнес-процессы

Temporal принят как **платформа оркестрации длительных бизнес-workflow** для процессов длительностью от часов до месяцев, которым нужны durable state, таймеры, ожидание внешних сигналов, retry policies, компенсации и наблюдаемый ход выполнения.

Temporal входит в стартовый локальный Compose и уже имеет Rust worker foundation. Запускаются self-hosted Server, PostgreSQL persistence (отдельные temporal и temporal_visibility DB), schema bootstrap, default namespace registration, Web UI и worker. Worker регистрирует детерминированный infrastructure smoke workflow с durable timer. Первый продуктовый workflow — приглашение исполнителя: NATS доставляет событие Outbox, worker запускает InvitationWorkflow с детерминированным workflow_id, workflow ожидает принятия/отклонения через Signal, а Activities вызывают Organization и Access Control API. До готовности этих API в worker остаётся инфраструктурный smoke workflow; доменные сервисы всё равно остаются владельцами состояния приглашения и прав.

Temporal управляет последовательностью шагов, durable timers, ожиданием сигналов, retry и восстановлением исполнения. Он не заменяет доменные сервисы, их БД или NATS как общий событийный транспорт. Доменные данные и бизнес-инварианты остаются у сервисов-владельцев; в истории workflow храним только данные, необходимые для оркестрации. Activities вызывают доменные API/порты и должны быть идемпотентными. Workflow-код должен быть детерминированным.

Для первой итерации выбираем self-hosted deployment. Temporal persistence — отдельная инфраструктурная ответственность, не одна из бизнес-БД identity/organization/access. Секреты и настройки подключения задаются через environment/config; версии образов фиксируются, а обновления выполняются осознанно.

### 10.4. Зафиксированная матрица технологий

| Задача | Решение | Статус |
|---|---|---|
| Локальная инфраструктура и первый deploy | Docker Compose | Принято |
| Оркестрация контейнеров в масштабе | Kubernetes | Позднее, по необходимости |
| Синхронные запросы | ConnectRPC + Protobuf | Принято |
| Асинхронные события | NATS JetStream | Принято |
| Надёжная публикация/обработка | Outbox + Inbox + idempotency | Обязательно |
| Долгие workflow | Temporal self-hosted + Rust SDK | Включён в Compose; worker foundation реализован |
| Метрики и трассировка | Prometheus + OpenTelemetry | Принято; конфигурация/экспортеры вводятся по мере подключения сервисов |
| Дашборды | Grafana | Planned; не входит в текущий Compose до появления dashboards/metrics stack |

### 10.5. Что не добавляем в первую итерацию

- Kubernetes и service mesh;
- Реализацию конкретных бизнес-workflow до появления согласованного доменного сценария (инфраструктурный smoke workflow уже включён);
- Redis без подтверждённого cache/session/rate-limit use case;
- отдельный оркестратор для каждого сервиса;
- распределённые транзакции и синхронные каскады вызовов между доменами.

Решения пересматриваются через ADR при появлении конкретных эксплуатационных или продуктовых требований.



## 12. Уточнения архитектуры и фактический состав Compose

### Статусы технологий

- **enabled** — реально присутствует в Compose и имеет проверяемую конфигурацию;
- **adopted** — архитектурно принято, но ещё не обязательно развёрнуто;
- **planned** — предусмотрено roadmap, не считается работающей частью текущей инфраструктуры.

На текущем этапе enabled: PostgreSQL, NATS JetStream, Temporal Server, Temporal UI, Temporal schema bootstrap и Rust workflow-worker. Grafana и Prometheus stack остаются planned до добавления конфигурации и дашбордов. Redis не принят как обязательная зависимость. Object Storage planned для Document Service/upload vertical slice.

### Authentication hot path

NGINX маршрутизирует edge traffic; каждый защищённый сервис локально проверяет JWT с помощью `hausweis-auth-context`. На текущем baseline JWKS snapshot поставляется через deployment configuration; online refresh/cache и автоматическая ротация ключей остаются следующим security increment. Identity не вызывается на каждом запросе. ACL decision cache использует `policy_version`; изменения политик публикуются как события для invalidation. Для чувствительных действий и немедленного отзыва допускается online decision. Локальные проверки resource ownership/state обязательны независимо от Gateway и ACL.

### NATS / Temporal boundary

NATS — транспорт доменных событий, независимых реакций и Outbox delivery. Temporal — durable orchestration для процессов с ожиданием, таймерами, координацией шагов, retry и компенсациями. Один бизнес-процесс не должен одновременно оркестрироваться NATS choreography и Temporal. Activities идемпотентны и вызывают API/ports владельцев доменных данных.

### Realtime

Активные WebSocket connections и эфемерные subscriptions принадлежат памяти Realtime instances. Durable offsets принадлежат JetStream consumers. В PostgreSQL остаются только долговременные уведомления, если они являются продуктовой функцией Notification Service.
