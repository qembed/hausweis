# Frontend API Integration Contract v1.0

Статус: integration handoff для владельца SPA. Источник wire schema — только Protobuf в proto/hausweis/**/v1. Документ фиксирует существующие schema и подтверждённые backend semantics; наличие RPC в .proto не означает готовность метода к вызову.

## 1. Архитектурная граница

- Browser → доменный backend: ConnectRPC over HTTPS через NGINX edge.
- Payload: Protobuf binary; не создавать REST/JSON DTO mirror.
- SPA остаётся Rust/WASM + Dominator + FRP. Этот PR не меняет SPA, Rollup, WASM build или frontend tests.
- До SPA_READY для конкретного метода использовать mock за тем же application-facing интерфейсом и с теми же generated Protobuf types.
- NGINX — edge policy/routing only; application BFF/Gateway отсутствует.
- Signed object URLs используются только для прямого browser↔object-storage transfer, не для передачи файлов через ConnectRPC.

## 2. Readiness vocabulary

| Состояние | Значение |
|---|---|
| SCHEMA_DEFINED | Protobuf service/message существует и проходит Buf checks |
| BACKEND_IMPLEMENTED | Handler + persistence/business semantics реализованы |
| EDGE_EXPOSED | Exact RPC path разрешён NGINX |
| CONTRACT_TESTED | Connect wire/auth/scope/error behavior покрыты contract tests |
| SPA_READY | Все четыре предыдущих состояния подтверждены, browser auth/transport details зафиксированы |

Нельзя выводить readiness из наличия .proto.

## 3. Общий transport profile

- Base URL задаётся deployment config; не зашивать environment URL в generated code.
- Использовать Connect protocol over HTTPS и Protobuf binary. Конкретный WASM-compatible client runtime ещё требует compatibility spike.
- Каждый запрос должен иметь ограниченный deadline; отмена UI операции должна отменять client request, если runtime поддерживает cancellation. Client timeout не доказывает rollback серверной мутации.
- Не повторять мутации автоматически, кроме методов с подтверждённой idempotency semantics.
- Timestamp — Protobuf Timestamp, трактовать как UTC instant.
- Идентификаторы — opaque strings; UUID parsing допустим только в диагностике, не для бизнес-логики.
- Не логировать access/refresh tokens, upload/download URLs, document content и private request bodies.
- Для list RPC использовать opaque page_token и next_page_token; не строить offset pagination самостоятельно.

### Authentication: подтверждённая и неподтверждённая часть

Identity Login возвращает JWT access token и refresh token. Access token имеет TTL 900 секунд; refresh token — 30 дней. Backend services получают verified actor context из аутентифицированного запроса и не доверяют actor/owner ID из тела запроса.

**Пока не зафиксировано как frontend contract:** точное имя HTTP authorization header, refresh-token browser storage policy, cookie vs in-memory handling, single-flight refresh algorithm, CORS deployment values и полный logout/revocation client sequence. Не угадывать эти значения и не начинать реальную SPA интеграцию до отдельного auth transport handoff, проверенного по edge/runtime middleware.

Не помещать токены в URL, logs, analytics или persistent debug state. Не считать refresh token обычным API bearer token. При UNAUTHENTICATED не запускать бесконечные refresh циклы.

## 4. Connect error handling

| Connect code | Поведение UI |
|---|---|
| INVALID_ARGUMENT | Привязать к форме/полям; повтор после изменения ввода |
| UNAUTHENTICATED | Остановить защищённый flow; coordinated refresh только после утверждения auth protocol |
| PERMISSION_DENIED | Показать отсутствие доступа; не повторять автоматически |
| NOT_FOUND | Показать недоступный ресурс; не раскрывать cross-owner existence |
| ALREADY_EXISTS | Показать конфликт/idempotency outcome; не повторять с новым ключом автоматически |
| FAILED_PRECONDITION | Обновить state и объяснить требуемый переход |
| ABORTED | Перечитать authoritative state; предложить повтор после version conflict |
| RESOURCE_EXHAUSTED | Показать ограничение; retry только при документированном retry metadata |
| DEADLINE_EXCEEDED | Для mutation считать outcome неопределённым; сначала перечитать состояние |
| UNAVAILABLE | Ограниченный retry только для safe/idempotent operations |
| INTERNAL / UNKNOWN | Безопасное общее сообщение; никаких DB/provider details |

Не парсить свободный текст Connect message для бизнес-логики. Стабильная typed error-details/correlation metadata схема ещё должна быть унифицирована.

## 5. RPC catalogue and field contracts

### 5.1 IdentityService

Proto package: hausweis.identity.v1.

| RPC | Request fields | Response fields | Confirmed semantics / client notes |
|---|---|---|---|
| Register | email, password (deprecated), display_name | user_id, account_status, created_at | Generic anti-enumeration response; proto comments state user_id/created_at intentionally unset. Password 12–128 bytes; control chars rejected. Do not rely on user_id being returned. |
| Login | email, password | user_id, access_token, refresh_token, access_token_expires_at | Creates session; access token 15 min, refresh token 30 days. Secrets; never log. |
| RefreshSession | refresh_token | rotated access_token, refresh_token, access_token_expires_at | Rotation: replace both tokens atomically from client perspective; old refresh token must not be reused. |
| Logout | refresh_token | revoked | Revokes session identified by refresh token. |
| ResendVerification | email | accepted | Generic response; does not reveal account existence. |
| VerifyEmail | token, password | verified | Single-use verification token; password supplied at verification. |
| RequestPasswordReset | email | accepted | Generic anti-enumeration response. |
| ResetPassword | token, new_password | reset | Single-use reset token. |

Identity input validation visible in handler:
- Email: maximum 254 bytes; local part 1–64 bytes; domain must contain a dot and cannot begin/end with a dot.
- Password: 12–128 bytes; control characters rejected.
- These are byte limits on server input, not Unicode grapheme counts.

Readiness: schema defined; backend handlers exist. Exact public route/auth transport and full contract-test coverage must be verified before SPA_READY.

### 5.2 OrganizationService

Proto package: hausweis.organization.v1.

| RPC | Request fields | Response fields | Status |
|---|---|---|---|
| CreateOrganization | display_name, kind, registration_number | organization_id, created_at | Backend implemented and public edge route exists. Actor is derived from verified context; no actor ID in request. |
| InviteMember | organization_id, email, role_key | invitation_id, expires_at | Schema-defined only; do not call until implementation/edge/tests. |
| AcceptInvitation | invitation_token | organization_id, membership_id | Schema-defined only. |
| RevokeInvitation | invitation_id | revoked | Schema-defined only. |
| ListMemberships | empty request | memberships[] | Schema-defined only. |

Reserved field 1 / actor_user_id or user_id is intentionally unavailable. Authenticated actor is server-derived.

### 5.3 ConstructionProjectService

Proto package: hausweis.construction_project.v1.

| RPC | Request fields | Response fields | Confirmed semantics |
|---|---|---|---|
| CreateConstructionProject | idempotency_key, display_name, house_profile, site | project, initial baseline | Owner derived from verified actor; key 1–128 bytes; Latvia-only site; creates project + baseline v1 atomically. Same key/same payload returns original result; same key/different payload returns ALREADY_EXISTS. |
| GetConstructionProject | project_id | project, current_baseline | Owner-scoped. |
| ListMyConstructionProjects | page_size, page_token | projects[], next_page_token | Owner-scoped cursor pagination. |
| PublishProjectBaseline | project_id, expected_current_version, change_reason, display_name, house_profile, site | new baseline | Optimistic concurrency; stale version returns ABORTED; published baseline immutable. |
| GetProjectBaseline | project_id, version | baseline | Owner-scoped; version identifies immutable snapshot. |

ProjectSite fields: country_code, cadastral_designation, address, municipality, latitude, longitude, coordinates_present. Coordinates are a pair and must be in range; Latvia is the only supported country in this slice. HouseProfile currently supports HOUSE_PROFILE_DETACHED_SINGLE_FAMILY.

Pagination: default page size and maximum are implementation details; do not hardcode a client assumption beyond accepting server-provided next_page_token.

Readiness: backend implemented, edge-exposed, Rust/Compose integration checks exist. SPA contract tests/auth transport handoff still required before SPA_READY.

### 5.4 ProjectDocumentsService

Proto package: hausweis.project_documents.v1.

| RPC | Request fields | Response fields | Status |
|---|---|---|---|
| CreateDocument | project_id, baseline_version, idempotency_key, document_type, display_name, classification, original_filename, declared_media_type, expected_size_bytes, expected_sha256 | document, version, upload_intent_id, upload_url, required_headers[], upload_url_expires_at | Schema-defined; handler/edge not ready. |
| CreateDocumentUpload | document_id, expected_current_version, baseline_version, idempotency_key, filename/media/size/checksum | version, upload intent + signed URL + headers + expiry | Schema-defined; handler/edge not ready. |
| FinalizeDocumentUpload | upload_intent_id | document, version | Schema-defined; handler/edge not ready. |
| GetDocument | document_id | document, versions[] | Schema-defined; handler/edge not ready. |
| ListProjectDocuments | project_id, page_size, page_token, optional document_type | documents[], next_page_token | Schema-defined; handler/edge not ready. |
| GetDocumentVersion | document_id, version | version | Schema-defined; handler/edge not ready. |
| CreateDocumentDownload | document_id, version | download_url, download_url_expires_at | Schema-defined; handler/edge not ready. |
| ArchiveDocument | document_id, reason | document | Schema-defined; handler/edge not ready. |

Known constraints from persistence foundation:
- Max upload 100 MiB; supported declared types: PDF, JPEG, PNG.
- Document type enum values 1–9; display name max 160 Unicode characters; filename max 255 characters and path separators/control chars rejected.
- Baseline version must be positive; optional SHA-256 must be 64 lowercase hex characters.
- Document versions, scan events and audit records are immutable; scan state includes PENDING, CLEAN, INFECTED, ERROR, MANUAL_REVIEW.
- Files go to private quarantine and are unavailable for download/preview/OCR/AI before successful malware scan and integrity validation.
- Signed upload URL target TTL ≤5 minutes; signed download URL target TTL ≤2 minutes. URLs are bearer capabilities: keep ephemeral, never log, persist, emit in outbox, or expose in analytics.
- Upload lifecycle and provider storage adapter are still under implementation. Do not wire browser calls to these RPCs yet.

### 5.5 HousePassportService

Proto package: hausweis.passport.v1.

| RPC | Request fields | Response fields | Confirmed semantics |
|---|---|---|---|
| CreatePassport | display_name, country_code, location_description | passport | Owner derived from verified actor. |
| GetPassport | passport_id | passport | Owner-scoped in current implementation. |
| ListMyPassports | page_size, page_token | passports[], next_page_token | Cursor pagination; page size default 20, maximum 100. |
| UpdatePassport | passport_id, editable fields, update_mask, expected_version | passport | Optimistic concurrency; stale version ABORTED; allowed mask paths: display_name, country_code, location_description. |
| ArchivePassport | passport_id, expected_version | archived, version | Optimistic concurrency; archive is non-destructive; already archived is FAILED_PRECONDITION. |

Validation: display_name 1–120 bytes; country_code empty or ISO 3166-1 alpha-2; location_description ≤2000 bytes. Owner is derived from verified context. Passport API is an existing legacy surface; Construction Project ↔ Passport linkage must not be inferred from similar IDs.

Readiness: backend handlers exist and public routes are present. Verify route-specific contract tests and auth transport before SPA_READY.

## 6. Upload/download sequence (when P3.1 becomes SPA_READY)

1. Call CreateDocument or CreateDocumentUpload using ConnectRPC.
2. Backend validates project scope, baseline, metadata, idempotency and issues a short-lived URL for the private quarantine object.
3. Browser uploads bytes directly to object storage using exactly the returned URL and required headers. Do not send file bytes through ConnectRPC.
4. Call FinalizeDocumentUpload.
5. Backend verifies object existence, size, detected media type and SHA-256; schedules malware scan; document remains unavailable while scan is pending.
6. Only a clean scan can promote the object into the private clean namespace and permit authorized download.
7. Call CreateDocumentDownload; browser downloads directly from object storage before URL expiry.

This sequence describes the intended ADR/specification contract, not an implemented RPC flow today.

## 7. Retry and concurrency rules

- CreateConstructionProject: reuse the same idempotency key only for the same logical payload. A different payload requires a new user-intended operation, not a blind retry.
- PublishProjectBaseline and HousePassport Update/Archive: on ABORTED, refetch authoritative object/version and let user reconcile.
- Identity refresh: rotate token pair; never parallelize refresh requests; exact client mechanism remains pending auth handoff.
- Upload URL expiry: request a fresh URL through backend; do not attempt to extend or edit a signed URL.
- DEADLINE_EXCEEDED on mutation: query resource state before retrying.
- No generic retry for CreateDocument until backend idempotency behavior is implemented and contract-tested.

## 8. Frontend handoff checklist

Before connecting a service in SPA:
- [ ] Verify method is BACKEND_IMPLEMENTED + EDGE_EXPOSED + CONTRACT_TESTED on current main.
- [ ] Use generated Protobuf request/response types; do not create duplicate DTOs.
- [ ] Confirm Connect client compiles to wasm32 and supports cancellation/deadlines/auth metadata.
- [ ] Confirm exact auth header, token storage, refresh and logout protocol with backend implementation.
- [ ] Implement mock and real transport behind one application-facing abstraction.
- [ ] Keep authoritative facts in FRP state; derive view state with pure SignalExt; no mirrored derived state or imperative DOM updates.
- [ ] Never let UI visibility substitute for server authorization.
- [ ] Never log credentials, signed URLs or private file metadata.
- [ ] Keep SPA-only changes in frontend-owned PRs.

## 9. Explicitly deferred

- Stable typed Connect error detail schema and correlation ID metadata.
- Exact browser authorization header/CORS contract and refresh-token storage policy.
- Rust/WASM-compatible generated Connect client/runtime selection.
- Contract tests and SPA_READY sign-off for every public RPC.
- Project Documents handlers, object storage provider implementation, scan worker and edge exposure.
- Future Evidence, Construction Planning, Contractor, Quality, Technical Supervision and workflow RPCs.
