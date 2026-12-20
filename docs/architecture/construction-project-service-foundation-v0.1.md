# Construction Project Service Foundation v0.1

Status: implementation baseline for the first backend vertical slice.

## Ownership

The Construction Project bounded context owns the canonical construction project, plot/site description, Project Baseline versions, project-scoped idempotency records, its local audit facts and transactional outbox. It has a dedicated PostgreSQL database and runtime/migrator roles.

The MVP owner is the authenticated individual user. `owner_user_id` is derived only from `VerifiedActorContext.subject`; it is never accepted from request data. Organization membership and delegated access are intentionally deferred until Access Control exposes a production RPC contract.

## RPC contract

Package: `hausweis.construction_project.v1`.

- `CreateConstructionProject`: creates the project and baseline version 1 atomically.
- `GetConstructionProject`: owner-scoped project and current baseline.
- `ListMyConstructionProjects`: owner-scoped project listing.
- `PublishProjectBaseline`: appends a new immutable version with optimistic concurrency.
- `GetProjectBaseline`: reads a historical version, owner-scoped.

All five RPCs require a verified bearer token. NGINX and service-runtime both use exact method allowlists; undeclared methods remain default-denied.

## Site scope

The initial pilot is Latvia-only (`country_code = LV`). A site must have at least one owner-supplied reference: cadastral designation, address or coordinates. Latitude and longitude are accepted only as a pair and range-validated. These fields are unverified owner-provided data; no BIS or cadastral registry lookup is implied.

## Baseline semantics

A project is created together with baseline version 1. Each published baseline is a full snapshot and is append-only. A new version records the actor, publication time and change reason. `expected_current_version` provides optimistic concurrency; stale updates return `ABORTED`.

The database rejects UPDATE/DELETE on baseline and audit rows. The current version pointer is updated in the same transaction that inserts the new baseline, audit fact and outbox event.

## Atomicity, audit and events

Project creation transaction:

1. Acquire a transaction-scoped advisory lock for the owner/idempotency key.
2. Check the idempotency key and request fingerprint.
3. Insert project and baseline v1.
4. Insert idempotency record.
5. Insert audit fact and Protobuf `EventEnvelope` in the outbox.
6. Commit.

A retry with the same key and same request returns the original project. Reusing the key with a different request returns `ALREADY_EXISTS`.

The local audit table is an append-only durable audit fact boundary for this slice, not a replacement for the planned central Audit Service. A future audit consumer can receive the event through the outbox. Outbox payloads are Protobuf `hausweis.events.v1.EventEnvelope` values containing a versioned domain payload.

## Explicit non-goals

No organization ownership/delegation, contractor participation, project documents, construction stages, compliance rules, AI inspection, House Passport projection, payments, BIS integration or SPA changes are included.

## Verification

The service CI gate formats and compiles the service, runs Clippy and unit tests, boots the service against an isolated PostgreSQL database, and exercises the real ConnectRPC HTTP/Protobuf contract for creation, idempotency, owner scoping, baseline publication/history, stale-version rejection and transactional audit/outbox persistence.
