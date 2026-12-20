# Construction Domain Data Ownership & Event Model v0.1

**Статус:** проектная архитектурная спецификация; не является API/Protobuf-контрактом и не утверждает физическое разбиение на сервисы.  
**Область:** MVP hAusWeis для индивидуального дома в Латвии.  
**Связанные документы:** [Construction Stage Catalogue](construction-stage-catalogue.md), [Pilot Checkpoint & Evidence Matrix](pilot-checkpoint-evidence-matrix-v0.1.md), [Construction Requirements Traceability Model](construction-requirements-traceability-model-v0.1.md), [ADR-0025](../adr/0025-platform-managed-house-passport.md).

## 1. Назначение

Закрепить владельцев канонических данных, границы агрегатов, доменные события, правила построения House Passport и межконтекстные workflow. Перечисленные bounded contexts — логические границы, а не обязательный список микросервисов.

## 2. Принципы владения

1. У каждой канонической сущности ровно один write owner.
2. Другие контексты хранят стабильные ссылки и локальные read projections, но не редактируют чужие записи.
3. Межконтекстная публикация атомарна с транзакцией владельца через transactional outbox.
4. Событие фиксирует уже совершившийся факт; команда выражает намерение.
5. Consumers идемпотентны: доставка может повторяться.
6. История решений/evidence append-only на бизнес-уровне; исправление создаёт новую запись или версию.
7. Событие не является механизмом авторизации: каждый RPC и consumer проверяет project scope.
8. House Passport — проекция канонической истории, не master-копия всех доменных данных.
9. PII, секреты и содержимое файлов не помещаются в широковещательные события без необходимости.

## 3. Bounded contexts и каноническое владение

| Контекст | Канонические записи (write owner) | Не владеет |
|---|---|---|
| Identity | User identity, credentials, sessions, verified actor state | Project membership и construction roles |
| Organization & Access | Organization, membership, invitations, scoped grants/policies | Construction facts |
| Construction Project | ConstructionProject, plot/site reference, owner relationship, project participants, project baseline/version | File bytes, contractor profile |
| Project Documents | Document metadata, immutable document versions, project-document links, classification/access metadata | Evidence review decisions |
| Evidence | Evidence record, original object reference, hash, capture/upload provenance, derivative references, retention state | Checkpoint acceptance |
| Contractor Registry | Contractor profile, service categories, verified credentials and verification refs | Project engagement |
| Contract Records | Engagement, work package scope, dates, contract/warranty records | Payment ledger and statutory acceptance |
| Construction Planning | Plan versions, stage/work package/checkpoint templates and instances, dependencies, hold-point workflow state | Legal interpretation and file bytes |
| Compliance & Requirements | Source register/editions, provisions, requirement versions, applicability assessments, project rule versions and approvals | Project baseline facts and checkpoint execution |
| Quality & Inspection | Inspection cases, risk assessments, findings, review outcomes, reinspection and platform acceptance decisions | State authority decisions unless supplied as verified external evidence |
| Technical Supervision | Expert assignment, competence verification refs, independence/conflict checks, expert opinions | Contractor profile or project membership |
| House Passport | Passport identity/lifecycle, ordered event index, export snapshots, access/share grants | Source-of-truth copies of documents, evidence, contracts, requirements or findings |
| Workflow & Notifications | Workflow execution state, delivery attempts, notification preferences/templates | Domain truth |

### 3.1 Deployment guidance

MVP may implement several contexts in one Rust modular monolith and one PostgreSQL cluster, provided table/repository boundaries are explicit, cross-context SQL writes are prohibited, and outbox contracts are preserved for later extraction. Do not create a deployable per context by default. Split only for a demonstrated scaling, security, availability, deployment or independent ownership need.

## 4. Агрегаты и транзакционные границы

| Aggregate root | Владелец | Инварианты |
|---|---|---|
| User / Session | Identity | Session lifecycle and verified identity |
| Organization | Organization & Access | Membership/invitation transitions |
| ConstructionProject | Construction Project | Owner relationship, status, baseline pointer, participant links |
| ProjectBaseline | Construction Project | Immutable snapshot; changes create a new version |
| Document / DocumentVersion | Project Documents | Immutable bytes reference/version, checksum and retention metadata |
| Evidence | Evidence | Immutable original reference/hash/provenance; correction creates a new record |
| ContractorProfile | Contractor Registry | Profile revision and credential verification |
| Engagement / WorkPackageContract | Contract Records | Parties, scope, dates and contractual warranty records |
| ConstructionPlan | Construction Planning | Immutable plan versions; instances pin template versions |
| Requirement / RequirementVersion | Compliance & Requirements | Lifecycle and immutable approved versions |
| ApplicabilityAssessment | Compliance & Requirements | Versioned decision for explicit baseline and scope |
| ProjectRule | Compliance & Requirements | Approved version, origin classification and effective scope |
| InspectionCase / Finding | Quality & Inspection | Review lifecycle and append-only finding transitions |
| ExpertAssignment / Opinion | Technical Supervision | Competence and independence checks |
| Passport | House Passport | Lifecycle and event cursor; no authority to mutate source records |

An aggregate transaction may update its own tables and insert outbox records. It must not synchronously update another context's canonical tables.

## 5. Event envelope

Межконтекстные события сериализуются Protobuf. Минимальный envelope:
- event_id (globally unique);
- event_type and schema_version;
- aggregate_type, aggregate_id, aggregate_version;
- occurred_at (UTC);
- producer_context;
- correlation_id and causation_id;
- actor_ref (или system actor);
- project_id, если применимо;
- typed payload with stable references;
- data_classification and optional trace metadata.

Правила:
- consumer сохраняет inbox/dedup key по event_id;
- aggregate_version монотонен в рамках aggregate;
- out-of-order/gap обнаруживается и reconciled, а не применяется молча;
- schema evolution — additive/compatible по Protobuf policy; breaking change требует migration plan;
- файлы передаются object storage references, не NATS payload;
- timestamps не заменяют aggregate sequence;
- payload не предоставляет доступ к referenced resource.

## 6. Каталог событий MVP

Названия ниже — кандидаты доменных событий, а не уже реализованные Protobuf symbols.

| Producer | Event | Факт / consumers |
|---|---|---|
| Construction Project | ConstructionProjectCreated | Проект создан / Planning, Passport, Notifications |
| Construction Project | ProjectBaselinePublished | Опубликована новая baseline version / Planning, Compliance, Quality, Passport |
| Construction Project | ProjectParticipantAccessChanged | Изменён состав участников/доступ / ACL projections, Planning |
| Project Documents | ProjectDocumentVersionAdded | Добавлена immutable version / Evidence, Compliance, Passport |
| Evidence | EvidenceRegistered | Зарегистрировано evidence / Planning, Quality, Passport |
| Evidence | EvidenceSuperseded | Evidence заменено новой записью / Quality, Passport |
| Contractor Registry | ContractorProfileVerified | Проверен профиль/credential / Contract Records |
| Contract Records | WorkPackageEngagementRecorded | Зафиксирован исполнитель и scope / Planning, Passport |
| Construction Planning | ConstructionPlanPublished | Опубликована версия плана / Compliance, Quality, Passport |
| Construction Planning | CheckpointOpened | Наступил trigger checkpoint / Workflow, Quality |
| Construction Planning | HoldPointActivated | Заблокирована зависимая работа / Workflow, Quality |
| Construction Planning | HoldPointReleaseRecorded | Зафиксирован authorized release / Quality, Passport |
| Compliance & Requirements | RequirementVersionActivated | Активирована утверждённая версия в заданном scope / Planning, Quality |
| Compliance & Requirements | ApplicabilityAssessmentRecorded | Сохранена оценка компетентным reviewer / Planning, Quality, Passport |
| Compliance & Requirements | ProjectRuleVersionApproved | Утверждена project rule version / Planning, Quality |
| Compliance & Requirements | SourceEditionSuperseded | Источник заменён новой редакцией / Compliance workflow, Quality |
| Quality & Inspection | InspectionRequested | Запрошена проверка / Workflow, Technical Supervision |
| Quality & Inspection | RiskAssessmentCompleted | Сохранён risk assessment с версиями inputs/model / Planning, Passport |
| Quality & Inspection | FindingRaised | Создан finding / Planning, Contract Records, Notifications, Passport |
| Quality & Inspection | FindingCorrectionSubmitted | Подано correction evidence / Quality, Workflow |
| Quality & Inspection | FindingClosed | Finding закрыт уполномоченным reviewer / Planning, Passport |
| Technical Supervision | ExpertAssigned | Подтверждено назначение / Quality, Workflow |
| Technical Supervision | ExpertOpinionRecorded | Сохранено заключение / Quality, Planning, Passport |

FindingClosed не публикуется при AI recommendation или только при ответе подрядчика. HoldPointReleaseRecorded требует ссылки на authorized decision и проверенную компетенцию/основание. Событие публикуется только после commit соответствующего доменного изменения.

## 7. House Passport projection

House Passport потребляет domain events и строит индексированную историю. Timeline item содержит:
- passport_id, project_id;
- source_context, source_event_id, source_aggregate_id/version;
- event_type, occurred_at;
- stable refs на document/evidence/finding/decision/contract/requirement versions;
- краткое snapshot description, classification и visibility policy ref;
- correction/supersession links.

Правила:
- уникальность (passport_id, source_event_id) предотвращает дубли;
- projection обновляется идемпотентно и может быть replayed;
- порядок учитывает aggregate_version и поздние события;
- Passport хранит минимальный snapshot, не копирует оригинальные binary files;
- revoked access не удаляет историческое событие, но блокирует открытие закрытого ресурса;
- correction создаёт новое событие и связь с предыдущим;
- export фиксирует snapshot version и время формирования;
- PII фильтруется по export policy и legal basis.

Платформенная запись не означает statutory acceptance/permit. Это утверждение допустимо только при наличии соответствующего внешнего документа и authority metadata.

## 8. Workflow и межконтекстные процессы

Temporal оркестрирует долгие процессы, но не владеет доменными данными.

Основные процессы:
1. Checkpoint opened → collect evidence → request inspection → risk triage → expert assignment if needed → findings/correction → authorized release/acceptance.
2. Source edition changed → impact analysis → affected requirements/assessments/rules → reviewer tasks → update future checkpoints.
3. Project baseline changed → identify impacted plan/checkpoints/rules → revalidation → publish new plan version.
4. Warranty issue → link contract/warranty and evidence → assign responsible party → correction/reinspection → Passport timeline update.

Каждый workflow использует stable business IDs, idempotency keys и workflow version; не держит долгую DB transaction; вызывает владельцев через commands/ConnectRPC; retries применяются только к идемпотентным activities. Timeout не создаёт legal approval и не releases Hold Point.

## 9. Commands, events and transports

- ConnectRPC command/query APIs принимают намерение или читают projection.
- Domain event фиксирует подтверждённый факт после commit.
- NATS JetStream доставляет события; transactional outbox предотвращает потерю между DB commit и publish.
- Consumer inbox/dedup обеспечивает effectively-once business effect поверх at-least-once delivery.
- Temporal запускается/продвигается событиями и вызывает владельцев через ConnectRPC.
- Centrifugo публикует клиентские realtime notifications только после ACL check; не является event store или source of truth.

NATS, Temporal и Centrifugo не заменяют PostgreSQL aggregate ownership и audit.

## 10. Security, privacy and retention

- Commands/RPC проверяют verified actor context и project-scoped authorization у владельца данных.
- Не доверять actor_id, project_id или role из request body без проверки полномочий.
- Consumer не считает event payload разрешением на доступ к referenced resources.
- Не публиковать credentials, tokens, signed URLs, raw sensitive document content или необязательные PII.
- Object storage access выдаётся короткоживущим способом после авторизации.
- Audit хранит actor, decision basis, correlation/causation и before/after refs в рамках утверждённой retention policy.
- Append-only business audit не означает бессрочное хранение любых персональных данных.

## 11. Тесты и эксплуатация

До production проверить:
1. DB commit + publish retry не теряет событие.
2. Crash после publish до отметки outbox не создаёт duplicate business effect.
3. Duplicate delivery безопасна для каждого consumer.
4. Out-of-order и aggregate version gap обнаруживаются и reconciled.
5. Incompatible schema не применяется молча.
6. Revoked participant не получает доступ к evidence через projection.
7. Passport replay воспроизводит тот же timeline snapshot.
8. Недоступность Passport не блокирует commit доменного события.
9. Finding нельзя закрыть без требуемого authorized review.
10. Hold Point нельзя release через timeout, AI output или неуполномоченную роль.
11. Baseline/source edition change запускает impact review и не меняет исторические checkpoints.
12. Logs/events не содержат tokens, signed URLs и raw PII.

Метрики: outbox age/backlog, publish retries, consumer lag, inbox dedup count, aggregate version gaps, projection rebuild duration, workflow age/stuck state, failed authorization attempts.

## 12. Порядок реализации

1. Event envelope, naming/version policy, outbox/inbox conventions.
2. Construction Project vertical slice: create project + baseline version + audit/outbox.
3. Project Documents/Evidence: upload metadata, immutable versions, access and provenance.
4. Construction Planning: plan version, stage/checkpoint instances, hold-point transitions.
5. Compliance: source edition, requirement lifecycle, applicability and approved rule version.
6. Quality: inspection case, risk assessment, finding/correction/reinspection.
7. Passport projection: canonical events, timeline and export snapshot.
8. Temporal orchestration and notifications.

На каждом шаге: Protobuf → migration → repository/domain invariants → ConnectRPC → outbox/inbox → contract/integration tests → observability. SPA не входит в эту работу и остаётся mock-only до готовности backend contracts.

## 13. Отдельные решения перед production

Требуют отдельных ADR: schema compatibility enforcement/registry; schema-per-context vs database-per-service; object storage, encryption, malware scanning and retention; Passport replay/archive; data residency and Latvian/EU data protection review; electronic signatures and authority document verification; exact legal authority matrix for each Hold Point.

**Итог:** сначала ownership и контракты, затем вертикальная реализация. Документ не санкционирует создание новых микросервисов и не меняет согласованные транспорт и orchestration решения.
