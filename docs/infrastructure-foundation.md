# hAusWeis — Infrastructure Foundation (Phase 1)

## 1. Цель и критерии завершения

Создать воспроизводимую базу для независимо развёртываемых Rust-сервисов. Результат: разработчик клонирует репозиторий, одной командой поднимает локальную инфраструктуру, собирает сервисные skeletons, выполняет миграции и тесты, проверяет health/telemetry и корректно останавливает окружение.

В этой фазе не реализуем бизнес endpoints Identity/Organization/ACL. Не внедряем Kubernetes, service mesh, Redis или multi-region без измеренной необходимости. Object storage добавляется, если загрузка документов входит в первый вертикальный срез.

## 2. Начальная структура репозитория

~~~text
hausweis/
├── services/
│   ├── identity/
│   ├── organization/
│   └── access-control/
├── gateway/
├── frontend/
│   ├── customer-spa/
│   ├── contractor-spa/
│   └── global-admin-spa/
├── crates/
│   ├── config/
│   ├── observability/
│   ├── messaging/
│   ├── auth-context/
│   └── api-types/
├── contracts/
│   ├── openapi/
│   └── events/
├── infrastructure/
│   ├── compose/
│   ├── postgres/
│   ├── nats/
│   └── observability/
├── docs/
└── assets/
~~~

Backend сервисы и инфраструктурные crates входят в Cargo workspace. WASM SPA могут иметь отдельные build profiles/workspace настройки, если их зависимости осложняют server builds.

## 3. Локальная инфраструктура

### PostgreSQL

Один локальный кластер, но три изолированные базы и runtime roles:
- identity_db / identity_app;
- organization_db / organization_app;
- access_db / access_app.

Runtime users не superuser и не schema owner. Для миграций — отдельные controlled credentials. Сервис выполняет только собственные миграции. Инициализация должна быть повторяемой. В Git коммитится только .env.example с безопасными placeholders.

### NATS JetStream

- JetStream включён явно.
- Stream subjects, retention, storage и max-age задаются конфигурацией.
- Durable consumers с explicit ack и bounded redelivery.
- Локальные данные disposable; описать reset procedure.
- До внедрения Outbox не считать прямую публикацию из HTTP handler атомарной с DB transaction.
- Метрики consumer lag/retry и quarantine/DLQ convention обязательны.

### Object storage

Отложить, если upload не входит в первый сквозной сценарий. При подключении: приватный bucket, presigned upload/download, checksum, size/type validation. Bucket credentials никогда не попадают в browser.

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
- auth-context — verified actor/subject/scope claims, но не бизнес-политики;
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
| INF-02 | Service template | Axum skeleton запускается и отдаёт health |
| INF-03 | PostgreSQL Compose | Три DB и отдельные runtime roles |
| INF-04 | SQLx migrations | Каждый сервис мигрирует только свою БД |
| INF-05 | NATS JetStream | Воспроизводимая stream/consumer config + smoke test |
| INF-06 | Config crate | Missing/invalid config даёт fail-fast |
| INF-07 | Observability crate | JSON logs, trace context, metrics |
| INF-08 | CI | fmt/lint/test/migration/build required |
| INF-09 | Developer guide | Одна команда start, одна команда stop |
| INF-10 | ADR | DB isolation, broker, service boundaries, auth reviewed |

## 9. Порядок выполнения

1. Проверить и закрепить фактический Rust toolchain/target.
2. Создать workspace и минимальный service skeleton, убедиться что он собирается.
3. Добавить PostgreSQL Compose, DBs и роли.
4. Подключить SQLx migrations и migration smoke test.
5. Добавить NATS JetStream и publish/consume integration test.
6. Добавить typed config и graceful shutdown.
7. Добавить structured logs, tracing, health и metrics.
8. Добавить CI и local developer guide.
9. После этого переходить к бизнес-логике Identity Service.

## 11. Зафиксированные версии (проверка на 2026-12-11)

| Компонент | Версия | Примечание |
|---|---:|---|
| Rust stable toolchain | 1.100.1 | Закреплена в `rust-toolchain.toml`; stable, не beta/nightly |
| PostgreSQL | 18.7 | Последний patch поддерживаемой ветки 18 на дату проверки; выбран как консервативная общая версия для бизнес-БД и будущей Temporal persistence |
| NATS Server | 2.15.3 | Последний опубликованный stable релиз на дату проверки |
| Temporal Server | 1.32.3 | Зафиксирован кандидат образа self-hosted сервера; конфигурацию persistence и UI необходимо интеграционно проверить перед включением в Compose |
| Docker Compose | Compose Specification | Не фиксируется версия Docker Desktop/Engine внутри проекта; команда проверяет совместимый Compose v2+ |

PostgreSQL 19.0 уже выпущен и поддерживается upstream. Однако это новый major-релиз, и до подтверждения совместимости Temporal persistence и используемых миграционных инструментов не делаем его общей версией кластера. Повышение до 19 оформляется отдельным обновлением после интеграционных тестов. Для приложения это не ограничивает переход на 19 позднее.

Точные образы и настройки находятся в `infrastructure/versions.env` и `infrastructure/compose/docker-compose.yml`. Не использовать плавающие теги `latest`.

Rust crate dependencies в корневом `Cargo.toml` пока задают совместимые semver ranges; точный транзитивный граф должен быть зафиксирован `Cargo.lock` после первого реального build/test прохода. Не считать версии crate полностью закреплёнными до появления и проверки lockfile.

## 10. Оркестрация и взаимодействие сервисов — зафиксированное решение

### 10.1. Оркестрация инфраструктуры

**Начальный этап: Docker Compose.** Он используется для локальной разработки, интеграционных тестов и первого простого развёртывания.

**Следующий этап: Kubernetes по эксплуатационной необходимости.** Переход оправдан при измеримых требованиях к нескольким узлам, высокой доступности, автоматическому масштабированию, rollout/rollback или изоляции окружений. Не вводить Kubernetes и service mesh преждевременно.

Каждый контейнер Kubernetes-friendly с первого дня: конфигурация через environment/config, secrets вне образов, stateless application instances, liveness/readiness endpoints, graceful shutdown, корректная обработка SIGTERM и явные resource limits.

### 10.2. Оркестрация взаимодействия сервисов

- Синхронный request/response: REST/JSON через Axum и API Gateway.
- Асинхронные доменные события и фоновые сообщения: NATS JetStream.
- Надёжная публикация: Transactional Outbox.
- Надёжная обработка: Inbox/idempotency, explicit ack, bounded retries и DLQ/quarantine convention.
- Корреляция: correlation_id и causation_id проходят через HTTP, события, логи и traces.
- Брокер не является источником истины; источник истины — БД сервиса-владельца.

NATS JetStream — транспорт сообщений, а не workflow engine. Сложные длительные бизнес-процессы не следует строить как набор неявных взаимных подписок.

### 10.3. Долгие бизнес-процессы

Temporal принят как **платформа оркестрации длительных бизнес-workflow** для процессов длительностью от часов до месяцев, которым нужны durable state, таймеры, ожидание внешних сигналов, retry policies, компенсации и наблюдаемый ход выполнения.

Temporal входит в целевую инфраструктурную архитектуру hAusWeis. На первом техническом шаге поднимаем self-hosted Temporal в локальном Compose и проверяем доступность сервера и Web UI. Первый production workflow реализуем после появления конкретного доменного сценария и определения его владельца.

Temporal управляет последовательностью шагов, durable timers, ожиданием сигналов, retry и восстановлением исполнения. Он не заменяет доменные сервисы, их БД или NATS как общий событийный транспорт. Доменные данные и бизнес-инварианты остаются у сервисов-владельцев; в истории workflow храним только данные, необходимые для оркестрации. Activities вызывают доменные API/порты и должны быть идемпотентными. Workflow-код должен быть детерминированным.

Для первой итерации выбираем self-hosted deployment. Temporal persistence — отдельная инфраструктурная ответственность, не одна из бизнес-БД identity/organization/access. Секреты и настройки подключения задаются через environment/config; версии образов фиксируются, а обновления выполняются осознанно.

### 10.4. Зафиксированная матрица технологий

| Задача | Решение | Статус |
|---|---|---|
| Локальная инфраструктура и первый deploy | Docker Compose | Принято |
| Оркестрация контейнеров в масштабе | Kubernetes | Позднее, по необходимости |
| Синхронные запросы | Axum REST/JSON | Принято |
| Асинхронные события | NATS JetStream | Принято |
| Надёжная публикация/обработка | Outbox + Inbox + idempotency | Обязательно |
| Долгие workflow | Temporal self-hosted | Принято; первый workflow — после доменного сценария |
| Метрики и трассировка | Prometheus + OpenTelemetry | Принято |
| Дашборды | Grafana | Принято |

### 10.5. Что не добавляем в первую итерацию

- Kubernetes и service mesh;
- Реализацию конкретных бизнес-workflow до появления согласованного сценария;
- Redis без подтверждённого cache/session/rate-limit use case;
- отдельный оркестратор для каждого сервиса;
- распределённые транзакции и синхронные каскады вызовов между доменами.

Решения пересматриваются через ADR при появлении конкретных эксплуатационных или продуктовых требований.

