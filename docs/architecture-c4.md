# hAusWeis — C4 architecture baseline

**Статус:** архитектурная база MVP.  
**Стиль:** domain-oriented microservices, event-driven integration.  
**Backend:** Rust, Tokio, Axum, SQLx, PostgreSQL. **Contracts/serialization:** Protocol Buffers (Protobuf) from shared `.proto` sources. **Internal RPC:** ConnectRPC. **Messaging:** NATS JetStream + Protobuf events. **Realtime:** ConnectRPC over HTTP for RPC; Centrifugo WebSocket for Realtimes. **Frontend:** три Rust/WASM SPA на Dominator + futures-signals (FRP).

## 1. Архитектурные решения

1. Каждый сервис — независимый deployable с собственным доменом, API, миграциями, данными и CI-проверками.
2. Начинаем с малого набора MVP-сервисов. Целевая карта из implementation-plan.md — roadmap, не список сервисов для одновременного запуска.
3. PostgreSQL на старте может быть одним кластером, но у каждого сервиса отдельная БД, runtime-role, миграции и backup boundary. Никаких межсервисных SQL JOIN.
4. ConnectRPC + Protobuf — синхронные вызовы между backend-сервисами; NATS JetStream + Protobuf — асинхронные события; Temporal — durable orchestration долгих бизнес-процессов. Публичные HTTP/JSON endpoints допускаются только как внешняя boundary-интеграция.
5. События публикуются через Transactional Outbox; потребители используют Inbox/idempotency.
6. NGINX Gateway отвечает за TLS termination, routing и edge limits, но не заменяет локальную JWT verification и ACL в сервисах. Identity публикует Ed25519 JWKS; сервисы используют общий hausweis-auth-context.
7. Каждый сервис проверяет доступ к принадлежащим ему ресурсам. UUID не является доказательством доступа.
8. WebSocket — канал доставки, а не источник истины. Ephemeral connections/subscriptions живут в памяти Realtime; durable offsets принадлежат JetStream, долговременные уведомления — Notification DB.
9. Сначала Docker Compose и CI. Kubernetes/service mesh — только при обоснованной эксплуатационной потребности.
10. Frontend — отдельные SPA с собственными route/state; общими остаются визуальные токены, компоненты нижнего уровня и контракты.

## 2. C4 Level 1 — System Context

~~~mermaid
flowchart LR
  Customer[Клиент / владелец дома]
  OrgAdmin[Администратор компании или ИП]
  Worker[Сотрудник / специалист]
  PlatformAdmin[Общий администратор]
  H((hAusWeis))
  Mail[Email / Push provider]
  Registry[Кадастровые и картографические источники]
  Files[(S3 object storage)]

  Customer -->|Паспорт дома, участок, проект, ход работ| H
  OrgAdmin -->|Организация, сотрудники, назначения| H
  Worker -->|Работы, отчёты, документы| H
  PlatformAdmin -->|Модерация и справочники| H
  H <--> Mail
  H <--> Registry
  H <--> Files
~~~

**Границы доверия:** клиент; организация; сотрудник с назначением; platform admin; внешние провайдеры. Внешние данные и загружаемые файлы считаются недоверенными до проверки.

## 3. C4 Level 2 — Containers

~~~mermaid
flowchart TB
  subgraph Browser[Браузер]
    C[Customer SPA<br/>Rust WASM · Dominator · FRP]
    O[Contractor Portal SPA<br/>Rust WASM · Dominator · FRP]
    A[Global Admin SPA<br/>Rust WASM · Dominator · FRP]
  end
  GW[NGINX API Gateway]
  I[Identity Service]
  ORG[Organization Service]
  ACL[Access Control Service]
  HP[House Passport Service]
  LAND[Land Registry Service]
  PROJ[Project Service]
  CON[Construction Service]
  DOC[Document Service]
  RT[Centrifugo<br/>Realtime WebSocket + Protobuf payload]
  RPW[Realtime Publisher Worker<br/>NATS JetStream → Centrifugo]
  TW[Temporal Workflow Worker<br/>Rust SDK]
  TS[Temporal Server]
  NOT[Notification Service]
  AUD[Audit Service]
  N[(NATS JetStream)]
  DB[(PostgreSQL cluster<br/>separate DB per service)]
  S3[(Object Storage)]
  OTEL[OpenTelemetry Collector]

  C --> GW
  O --> GW
  A --> GW
  C <-->|WebSocket / Protobuf| RT
  O <-->|WebSocket / Protobuf| RT
  A <-->|WebSocket / Protobuf| RT
  GW -->|ConnectRPC / Protobuf| I
  GW -->|ConnectRPC / Protobuf| ORG
  GW -->|ConnectRPC / Protobuf| ACL
  GW -->|ConnectRPC / Protobuf| HP
  GW -->|ConnectRPC / Protobuf| LAND
  GW -->|ConnectRPC / Protobuf| PROJ
  GW -->|ConnectRPC / Protobuf| CON
  GW -->|ConnectRPC / Protobuf| DOC
  I --- DB
  ORG --- DB
  ACL --- DB
  HP --- DB
  LAND --- DB
  PROJ --- DB
  CON --- DB
  DOC --- DB
  NOT --- DB
  TW --> TS
  TW <--> N
  TS --- TDB[(Temporal PostgreSQL DBs)]
  AUD --- DB
  I <--> N
  ORG <--> N
  ACL <--> N
  HP <--> N
  LAND <--> N
  PROJ <--> N
  CON <--> N
  DOC <--> N
  N --> RPW
  RPW --> RT
  NOT <--> N
  AUD <--> N
  DOC --> S3
  NOT -->|Email / Push| OTEL
  I -. telemetry .-> OTEL
  ORG -. telemetry .-> OTEL
  HP -. telemetry .-> OTEL
~~~

Схема — целевая карта. **Целевой MVP deployable set:** Identity, Organization, Access Control, NGINX Gateway, NATS, бизнес PostgreSQL, отдельный Temporal PostgreSQL, Temporal Server, Temporal UI и Rust Workflow Worker. Organization и Access Control с первого дня проектируются и выпускаются как отдельные процессы/images, с собственными БД, runtime/migrator ролями, миграциями и CI; объединять их в один deployable запрещено. Текущий Compose поднимает инфраструктурный слой и Temporal worker; образы доменных сервисов подключаются по мере готовности их skeletons. Structured stdout logs и health endpoints обязательны. OpenTelemetry Collector/Prometheus подключаются по отдельному observability backlog; Grafana имеет статус planned до появления метрик и дашбордов. Temporal persistence (`temporal`, `temporal_visibility`) изолирована от бизнес-БД. House Passport добавляется следующим продуктовым сервисом; остальные домены вводятся вертикальными срезами.

## 4. MVP deployables и ответственность

| Deployable | Ответственность | Данные |
|---|---|---|
| identity-service | Учётные записи, credentials, сессии, refresh rotation | identity_db |
| organization-service | Компания/ИП, membership, invitations, employee profiles | organization_db |
| access-control-service | Permission catalog, scoped role bindings, delegation policies | access_db |
| nginx-gateway | TLS termination, ConnectRPC routing, rate limits, request IDs | Нет бизнес-БД |
| nats | Durable event transport | JetStream storage |
| postgres-business | PostgreSQL 18.7 cluster для Identity, Organization и ACL | Отдельные business DB |
| temporal-postgres | PostgreSQL 16.16 cluster для Temporal persistence | temporal, temporal_visibility |
| temporal-server | Durable workflow execution, timers, history, visibility | temporal-postgres |
| workflow-worker | Rust SDK worker, Activities и Workflows | Нет бизнес-БД |
| customer-spa | Клиентский опыт | Нет авторитетных бизнес-данных |
| contractor-spa | Компания и сотрудники | Нет авторитетных бизнес-данных |
| global-admin-spa | Модерация платформы | Нет авторитетных бизнес-данных |

## 5. C4 Level 3 — сервисы MVP

### Identity Service
~~~mermaid
flowchart TB
  HTTP[Axum transport] --> UC[Application use cases]
  UC --> Domain[User · Credential · Session]
  UC --> Ports[Repository / Hasher / Token signer ports]
  Ports --> PG[(identity_db)]
  UC --> Outbox[(Outbox)]
~~~
Владеет регистрацией, подтверждением email, login/logout, Argon2id password hashes, восстановлением доступа, сессиями, refresh rotation/revocation и состоянием блокировки аккаунта. Не владеет membership и паспортными правами.

### Organization Service
~~~mermaid
flowchart TB
  HTTP[Axum transport] --> UC[Application use cases]
  UC --> Domain[Organization · Membership · Invitation · EmployeeProfile]
  UC --> Ports[Repository ports]
  Ports --> PG[(organization_db)]
  UC --> Outbox[(Outbox)]
~~~
Владеет компаниями и ИП, членством, приглашениями, рабочими профилями и управлением сотрудниками. Членство в организации само по себе не даёт доступ ко всем паспортам клиентов.

### Access Control Service
~~~mermaid
flowchart TB
  API[Authorization decision API] --> Policy[Policy evaluator]
  Policy --> Bindings[Scoped role bindings]
  Policy --> Catalog[Permission catalog]
  Bindings --> DB[(access_db)]
  Catalog --> DB
~~~
Владеет платформенными, организационными, паспортными и task scopes; ролевыми назначениями, permissions и правилами делегирования. Domain service обязан применять решение к собственному ресурсу и его состоянию.

## 6. C4 Level 4 — критические сценарии

### Регистрация и организация
~~~mermaid
sequenceDiagram
  actor User
  participant SPA
  participant ID as Identity
  participant N as NATS
  participant ORG as Organization
  User->>SPA: Регистрация
  SPA->>GW: WebSocket ClientFrame: Register
  GW->>ID: ConnectRPC Register
  ID->>ID: Validate + hash + persist
  ID->>N: identity.user.registered via outbox
  ID-->>SPA: Registration result
  User->>SPA: Создать компанию/ИП
  SPA->>GW: WebSocket ClientFrame: CreateOrganization
  GW->>ORG: ConnectRPC CreateOrganization
  ORG->>ORG: Organization + owner membership
  ORG->>N: organization.created via outbox
  ORG-->>SPA: Organization summary
~~~

### Приглашение сотрудника
~~~mermaid
sequenceDiagram
  actor Admin as Администратор организации
  actor Employee as Сотрудник
  participant ORG as Organization
  participant N as NATS JetStream
  participant TW as Temporal Worker
  participant T as Temporal Server
  participant ACL as Access Control
  Admin->>ORG: Создать приглашение
  ORG->>ORG: Pending invitation + Outbox
  ORG->>N: organization.invitation.created
  N-->>TW: Event delivered
  TW->>T: Start InvitationWorkflow (stable workflow_id)
  T-->>TW: Workflow accepted
  ORG-->>Employee: Email / invite link
  Employee->>ORG: Принять приглашение
  ORG->>N: organization.invitation.accepted via Outbox
  N-->>TW: Event delivered
  TW->>T: Signal InvitationWorkflow
  T->>TW: Schedule next Activity
  TW->>ORG: Validate membership / employee assignment
  TW->>ACL: Create scoped role binding (idempotency key)
  ACL->>ACL: Validate delegation ceiling
  ACL-->>TW: Role binding result
  TW->>ORG: Mark invitation workflow completed
  ORG-->>Admin: Result / status
~~~

### Авторизация запроса
~~~mermaid
sequenceDiagram
  actor User
  participant GW as Gateway
  participant S as Domain service
  participant JWKS as Provisioned JWKS snapshot / auth-context
  participant ACL as Access Control
  User->>GW: Request + access JWT
  GW->>GW: Verify signature, iss, aud, exp
  GW->>S: Forward + trace context
  S->>JWKS: Verify JWT locally (cached public keys)
  JWKS-->>S: Verified actor + coarse scoped claims
  S->>S: Check local resource ownership/state
  S->>ACL: Decision API only on cache miss / sensitive action
  ACL-->>S: Decision + policy_version
  S->>S: Cache decision by policy_version; execute
  S-->>User: Result
~~~

## 7. Межсервисные контракты

### Protobuf и транспорт
- Единый источник внутренних контрактов: proto/**/*.proto, с package major version.
- Frontend ↔ Gateway/Realtime: ConnectRPC over HTTP for RPC; Centrifugo WebSocket for Realtime.
- Gateway ↔ backend services: ConnectRPC + Protobuf; внутренний REST/JSON не используется.
- NATS JetStream: Protobuf EventEnvelope и типизированные Protobuf payload messages.
- JSON/OpenAPI допускаются только на внешних интеграционных границах, если этого требует провайдер.
- Rust-код генерируется из общих .proto для backend и WASM; generated code не редактируется вручную.

### WebSocket envelope
hausweis.transport.v1.ClientFrame / ServerFrame: message_id, request_id, correlation_id, message_type, protocol_version, payload. Одна binary frame содержит одно envelope. Handshake/authentication, heartbeat, reconnect/resume, multiplexing, cancellation, payload limits и backpressure являются частью transport specification.

### NATS event envelope
hausweis.events.v1.EventEnvelope: event_id, event_type, event_version, occurred_at, producer, tenant_id, subject_type, subject_id, correlation_id, causation_id, traceparent, payload. Outbox фиксируется в одной транзакции с доменным изменением; consumers дедуплицируют по event_id, применяют bounded retries и quarantine/DLQ.

### Совместимость
Buf lint и wire-compatibility checks обязательны в CI. Номера полей не переиспользуются; удалённые номера/имена резервируются. Temporal service protocol остаётся собственным протоколом Temporal; бизнес Workflow/Activity payloads — отдельные типизированные и версионируемые Protobuf messages с учётом replay истории.

## 8. Data ownership

- identity_db, organization_db, access_db создаются отдельно; у каждого сервиса отдельная runtime роль. Temporal использует отдельный PostgreSQL 16.16 cluster с temporal и temporal_visibility.
- Только владелец сервиса выполняет миграции своей БД.
- Нет cross-database foreign keys и прямого чтения чужих таблиц.
- Межсервисные ссылки — opaque IDs, проверяемые через API/events.
- Read models строятся из событий и могут быть пересозданы; они не являются владельцами исходных данных.
- Для длительных многошаговых процессов с таймерами, ожиданием человека, retry и компенсациями используется Temporal Workflow. NATS остаётся транспортом событий и независимых реакций; один бизнес-процесс не должен одновременно оркестрироваться Temporal и NATS choreography.
- Temporal хранит execution history и orchestration state; доменные сущности и бизнес-инварианты остаются в БД сервисов-владельцев. Temporal persistence использует отдельные БД temporal и temporal_visibility.
- Realtime не хранит connections, subscriptions или delivery offsets в PostgreSQL: активные соединения и эфемерные подписки — в памяти процесса, durable offsets — в JetStream. Долговременные пользовательские уведомления принадлежат Notification Service.

Примечание к схеме: стрелка NGINX → Identity обозначает маршрутизацию публичных Identity API (регистрация, login, refresh и т. п.), а не синхронную проверку токена при каждом запросе. NGINX не проверяет JWT; проверка выполняется локально в каждом защищённом backend service. Realtime Publisher Worker читает NATS JetStream и публикует в Centrifugo; Centrifugo не подключается к NATS broker напрямую.

## 9. Security baseline

TLS на ingress; service identity внутри сети; Argon2id; короткоживущие access JWT; refresh rotation и reuse detection; MFA для platform admin и настоятельно рекомендуется для organization admin; rate limits на login/reset/invitation; CORS allowlist; CSRF защита при cookie auth. NGINX не проверяет JWT. Каждый защищённый backend service проверяет JWT через общий hausweis-auth-context; текущий deployment baseline передаёт JWKS snapshot через конфигурацию, online refresh/cache будет следующим security increment; Identity не находится на hot path каждого запроса. ACL предоставляет версионируемые decisions: сервисы кэшируют решения по policy_version, но для чувствительных операций выполняют актуальную проверку. Каждый сервис независимо проверяет actor/scope/resource и состояние своего ресурса. Авторизуется каждая WebSocket subscription; секреты не попадают в логи; privilege grants, moderation и membership changes аудируются.

## 10. Observability

В HTTP, событиях и фоновых задачах распространяются trace_id и correlation_id. Сервисы предоставляют /health/live, /health/ready и приватный /metrics. Минимальные метрики: HTTP latency/error rate, DB pool saturation, NATS publish/consume errors, consumer lag, outbox age, retries, active sockets, authorization denials.

## 11. Architecture acceptance checklist

- [ ] У каждого сервиса определён владелец данных и независимые миграции.
- [ ] Нет чужих persistence models и cross-service SQL joins.
- [ ] HTTP/event contracts версионируются и тестируются.
- [ ] Все event-producing writes используют outbox.
- [ ] Consumers идемпотентны и имеют retry/quarantine policy.
- [ ] Каждый endpoint проверяет actor, scope, resource и состояние ресурса.
- [ ] Correlation IDs проходят через HTTP, events и background tasks.
- [ ] Каждый сервис отдельно собирается, тестируется и контейнеризуется.
