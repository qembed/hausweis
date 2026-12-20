# SPA API Contract Foundation v0.1

Статус: проектная спецификация. Документ описывает API boundary для будущей интеграции SPA; он не разрешает менять SPA и не объявляет backend RPC готовыми к production только потому, что их Protobuf уже существует.

## 1. Цель и границы

Создать единый проверяемый каталог контрактов между Rust/WASM SPA и backend, чтобы владелец frontend мог подключать реальные вызовы по мере готовности вертикальных срезов.

Зафиксированные ограничения:

- Protobuf — единственный источник истины для wire schema и RPC.
- Обычные API: ConnectRPC over HTTP(S), напрямую к доменным сервисам через NGINX edge.
- Не вводить REST/JSON BFF, application Gateway, WebSocket adapter или второй формат сериализации.
- WebSocket/Centrifugo используется отдельно для realtime, не для request/response API.
- SPA остаётся Rust/WASM + Dominator + FRP. В рамках этой работы frontend-код, build config и frontend tests не изменяются.
- До готовности конкретного backend vertical slice допустим только mock transport, использующий те же generated Protobuf types и semantics.

## 2. Что означает «контракт готов»

Для каждого RPC отдельно фиксируются четыре независимых состояния:

1. Schema-defined — RPC и сообщения существуют в Protobuf.
2. Backend-implemented — handler, persistence и доменная логика реализованы.
3. Edge-exposed — точный RPC path разрешён NGINX и intended public surface.
4. Contract-tested — wire-level тесты проверяют Connect request/response, auth, ошибки, serialization и authorization scope.

SPA integration-ready означает, что все четыре состояния подтверждены, а также опубликованы правила токенов, ошибок и retry. Наличие .proto само по себе не означает integration-ready.

## 3. Текущий API catalog

Инвентаризация основана на Protobuf в proto/hausweis/*/v1 и текущей edge policy. Статус реализации следует перепроверять по CI/сервису перед фактическим подключением.

| Домен | Protobuf service | RPC | Public status / frontend use |
|---|---|---|---|
| Identity | IdentityService | Register, Login, RefreshSession, Logout, ResendVerification, VerifyEmail, RequestPasswordReset, ResetPassword | Public; account/session flows |
| Organization | OrganizationService | CreateOrganization | Public implemented; onboarding |
| Organization | OrganizationService | InviteMember, AcceptInvitation, RevokeInvitation, ListMemberships | Defined but not currently public/implemented; do not call |
| House Passport | HousePassportService | CreatePassport, GetPassport, ListMyPassports, UpdatePassport, ArchivePassport | Public; passport flows; verify implementation maturity per method |
| Construction Project | ConstructionProjectService | CreateConstructionProject, GetConstructionProject, ListMyConstructionProjects, PublishProjectBaseline, GetProjectBaseline | Public; first owner construction-project flow |
| Project Documents | ProjectDocumentsService | CreateDocument, CreateDocumentUpload, FinalizeDocumentUpload, GetDocument, ListProjectDocuments, GetDocumentVersion, CreateDocumentDownload, ArchiveDocument | Schema-defined; backend implementation is P3.1 work; do not call until implementation, edge exposure and contract tests pass |

Runtime/infrastructure RPCs are internal and are not part of the browser API. Access Control has no public browser RPC surface at this stage. Future domains (Construction Planning, Evidence, Quality & Inspection, Technical Supervision, Notifications) are not yet approved frontend APIs.

## 4. Browser transport profile

- Base URL is deployment configuration, never embedded in generated contract code.
- Use Connect protocol over HTTPS; generated client uses Protobuf binary encoding.
- Authenticated calls attach the current access credential using the agreed authorization metadata. Refresh is single-flight: concurrent unauthenticated responses must not trigger parallel refresh storms.
- Never put credentials, signed object URLs, or private document metadata into logs, analytics, URLs, or error telemetry.
- Do not retry non-idempotent mutations blindly. Retry only when the RPC contract defines an idempotency key or the operation is naturally safe.
- Respect server deadlines and cancellation. A cancelled UI operation must cancel its request where supported; client timeout does not imply server rollback.
- Use explicit pagination tokens for list APIs when introduced; do not invent client-side offset semantics.
- Timestamps use Protobuf Timestamp and are treated as UTC instants; render locale/timezone only at the UI boundary.
- IDs remain opaque strings/typed Protobuf identifiers; clients must not parse UUID internals for business logic.

Exact header names, token lifecycle and generated Rust/WASM client implementation must be confirmed against the current identity/session implementation before frontend integration. This document intentionally does not invent an authorization scheme where implementation details must be verified.

## 5. Error contract

Connect error code is the machine-readable category; message is safe display/debug context, not a parsing API.

| Code | Client handling |
|---|---|
| INVALID_ARGUMENT | Show field/form validation; do not retry unchanged request |
| UNAUTHENTICATED | Attempt one coordinated refresh if applicable; otherwise return to sign-in |
| PERMISSION_DENIED | Show access denied; do not retry |
| NOT_FOUND | Show missing/unavailable resource without leaking cross-owner existence |
| ALREADY_EXISTS | Resolve idempotency/conflict flow; do not blindly repeat |
| FAILED_PRECONDITION | Explain required state transition/action |
| ABORTED | Refresh authoritative state and let user retry a version conflict |
| RESOURCE_EXHAUSTED | Explain limit/rate restriction; honor retry metadata if defined |
| DEADLINE_EXCEEDED | Show uncertain outcome for mutations; query authoritative state before retry |
| UNAVAILABLE | Bounded retry only for safe/idempotent operations |
| INTERNAL / UNKNOWN | Generic safe error with correlation ID when available; no server details |

The client must not branch on free-form message strings. A stable typed error-detail schema and correlation metadata are a follow-up contract task; until standardized, only Connect code is portable.

## 6. Authorization and data scope

- Actor identity is derived by backend from verified credentials, never from actor/owner IDs supplied in request bodies.
- Every project/document/passport read and mutation is authorized server-side against the target resource and current membership/ownership.
- List endpoints return only resources visible to the authenticated actor; pagination must not bypass scope.
- Signed upload/download URLs are short-lived bearer capabilities. They are delivered only after backend authorization and must not be persisted in SPA state longer than needed.
- UI visibility is not an authorization boundary.
- Hold Point release, legal applicability, expert acceptance and other regulated/high-impact decisions cannot be performed by AI or inferred from UI state.

## 7. Generated contract package and mock boundary

Target deliverable for the frontend owner (not implemented in SPA here):

- Generated Rust Protobuf message and service/client bindings from repository .proto files.
- A thin transport adapter that accepts generated request messages and returns typed response/error values.
- A mock implementation behind the same application-facing trait/interface, using the same Protobuf messages and deterministic fixtures.
- No duplicate handwritten DTOs and no JSON mirror of Protobuf.
- Mock behavior must model auth failures, validation, not-found, conflict/version mismatch, deadlines, upload lifecycle and permission denial.
- Generated code is build output; source of truth remains .proto. Pin generator/runtime versions and make regeneration reproducible in CI.

Whether generated bindings belong in a dedicated crate or in the existing hausweis-proto crate is an implementation decision to settle after verifying WASM compatibility of the selected ConnectRPC client stack. Do not pull server-only dependencies into the WASM target.

## 8. Screen-to-RPC mapping (initial)

| Owner journey | RPCs | UI-relevant states |
|---|---|---|
| Sign up / sign in | Identity Register, Login, RefreshSession, Logout | unauthenticated, submitting, authenticated, verification required, recoverable error |
| Create organization | Organization CreateOrganization | form validation, created, already exists, permission/auth error |
| My construction projects | ConstructionProject ListMyConstructionProjects, GetConstructionProject | loading, empty, loaded, not found, unavailable |
| Create construction project | ConstructionProject CreateConstructionProject | draft, submitting, created, validation/conflict |
| Publish baseline | ConstructionProject PublishProjectBaseline, GetProjectBaseline | current version, stale version/ABORTED, published |
| Project documents | ProjectDocuments CreateDocument, CreateDocumentUpload, FinalizeDocumentUpload, ListProjectDocuments, GetDocumentVersion, CreateDocumentDownload, ArchiveDocument | pending upload, uploading, finalizing, scan pending, clean/rejected, archived; activate only after P3.1 backend is ready |
| House Passport | HousePassport CreatePassport, GetPassport, ListMyPassports, UpdatePassport, ArchivePassport | per backend implementation and authorization contract |

## 9. Contract readiness checklist

A method can be marked SPA_READY only when all are true:

- [ ] Protobuf service and messages reviewed; field numbers/reservations and compatibility checked.
- [ ] Public/private classification recorded; exact NGINX route allowlisted.
- [ ] Backend handler and persistence semantics implemented.
- [ ] Verified actor context and resource-scoped authorization tested (including cross-owner denial).
- [ ] Connect wire-level contract tests cover success, malformed input, auth, permission, not-found/conflict, safe error envelope and serialization.
- [ ] Idempotency, concurrency/version semantics and retry safety documented for mutations.
- [ ] Deadlines/cancellation and pagination semantics documented where applicable.
- [ ] Generated client compiles for the intended WASM target without server-only dependencies.
- [ ] Mock uses the same generated Protobuf types and reproduces relevant states.
- [ ] No SPA source/configuration changes are included in backend contract PRs.

## 10. Parallel work plan

While P3.1 Project Documents implementation proceeds:

1. Freeze the API catalog and mark each method by schema/implementation/edge/test status.
2. Audit existing Identity, Organization, House Passport and Construction Project Protobuf field semantics against actual handlers and edge routes.
3. Define shared client semantics: auth metadata, typed error details, correlation ID, deadlines, pagination and idempotency.
4. Validate Rust/WASM-compatible generated Connect client options without changing SPA.
5. For each new vertical slice (starting Project Documents), add the API catalog update and contract tests in the same backend delivery.
6. Publish an integration handoff per vertical slice; frontend owner decides when to connect it.

## 11. Explicit non-goals

No SPA implementation, UI components, routing, state management, generated frontend bindings committed into SPA, browser storage policy changes, API gateway/BFF, REST endpoints, realtime transport redesign, or premature public exposure of unimplemented RPCs.
