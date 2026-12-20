# Project Documents Service — P3.1 Implementation Specification v0.1

Status: implementation specification; backend implementation pending.
Scope: project-owned document metadata, immutable versions and secure object upload/download.
Related: ADR-0026, Construction Project Service Foundation v0.1, Construction Domain Data Ownership & Event Model v0.1, ADR-0024.

## 1. Goal and boundaries

Allow an authenticated project owner to upload and manage architectural projects and related project documents while preserving immutable versions, integrity, provenance and project-scoped authorization.

This slice implements the Project Documents bounded context. It does not implement Evidence records, checkpoint linkage, contractor membership, AI extraction, BIS integration, document signing or SPA changes.

Document bytes live in private S3-compatible storage. PostgreSQL owns metadata, version history, upload intents, lifecycle and authorization metadata. Construction Project remains the owner of project and baseline facts. This service stores stable project/baseline references and verifies access through an explicit authorization contract; it must not write another context's tables.

## 2. Domain model

### Document

- document_id (UUID), project_id (UUID)
- document_type: ARCHITECTURAL_PROJECT, PERMIT, DESIGN_DRAWING, ENGINEERING_DOCUMENT, GEOTECHNICAL_REPORT, CALCULATION, CERTIFICATE, CONTRACT_DOCUMENT, OTHER
- display_name, classification (default PROJECT_CONFIDENTIAL)
- lifecycle_state (ACTIVE, ARCHIVED), current_version
- created_by_actor_id, created_at, updated_at

### DocumentVersion (append-only)

- document_id, version (composite key)
- baseline_version: pins the project baseline used when uploaded
- original_object_id: opaque reference, never a storage URL
- original_sha256, size_bytes, detected_media_type
- original_filename (sanitized display metadata, never an object key)
- declared_media_type (untrusted hint)
- upload_actor_id, uploaded_at, finalized_at
- scan_state: PENDING, CLEAN, INFECTED, ERROR, MANUAL_REVIEW
- scanner_name/version, signature_database_version, scanned_at, scan_result_ref
- supersedes_version and provenance metadata

Replacing a file creates version N+1 and a new object reference. Historical content and provenance are immutable. Scan/retention state transitions must be auditable.

### UploadIntent

- upload_intent_id, document_id, target_version, project_id, baseline_version
- object_id and opaque object key
- expected_size_bytes, declared media type, optional untrusted checksum
- actor_id, idempotency_key, request_fingerprint
- expires_at, created_at, finalized_at
- state: CREATED, UPLOADING, FINALIZING, QUARANTINED, SCAN_PENDING, COMPLETED, EXPIRED, REJECTED, FAILED

Upload intents are short-lived and idempotent. They do not preserve project access after actor revocation or expiry.

## 3. Initial RPC surface

Package: hausweis.project_documents.v1. All methods use ConnectRPC/Protobuf and verified actor context.

- CreateDocument: create metadata and initial version/upload intent.
- CreateDocumentUpload: request an upload intent for a new immutable version; return intent ID, version, short-lived upload URL, required headers and expiry.
- FinalizeDocumentUpload: verify object existence, actual size/checksum/type metadata and transition to quarantine/scan-pending; idempotent.
- GetDocument: return metadata and version summaries, never a permanent object URL.
- ListProjectDocuments: cursor-paginated project-scoped listing.
- GetDocumentVersion: retrieve immutable version metadata.
- CreateDocumentDownload: authorize and return a short-lived GET URL only for CLEAN, retained content.
- ArchiveDocument: soft archive; never rewrite or physically delete historical versions.

Contract questions to settle during protobuf design: create-vs-upload composition, upload header representation, maximum page size, idempotency key shape and whether metadata edits are separate from immutable file versions.

No request accepts owner_user_id or trusted actor_id. Actor is derived from VerifiedActorContext. Every RPC checks project/resource scope. Until delegated Access Control is implemented, MVP access is owner-only, matching Construction Project v0.1. Possession of a document UUID or upload URL is not project authorization.

## 4. Upload state machine

CREATED → UPLOADING → FINALIZING → QUARANTINED → SCAN_PENDING → COMPLETED (CLEAN)

Terminal or blocked outcomes: REJECTED (INFECTED), FAILED, MANUAL_REVIEW, EXPIRED.

- Upload URL lifetime target: maximum 5 minutes.
- Finalize checks intent owner, expiry, state, object key, actual size and checksum.
- Client checksum and Content-Type are not authoritative.
- No download or processing before scan CLEAN.
- Scanner failure/timeout and unsupported formats fail closed.
- Repeated finalize calls return the established result and never duplicate versions/events.
- Expired incomplete intents and orphan objects are reconciled asynchronously.

## 5. Storage adapter

Provider-neutral operations:
- create_upload_intent(object_key, constraints, expiry)
- head_object(object_key, version)
- compute_or_verify_sha256(object_key, version)
- create_download_intent(object_key, version, expiry, disposition)
- promote_quarantined_object(object_key, immutable_destination)
- delete_object(object_key, version)
- reconcile_object(object_key, version)

Provider-specific multipart behavior stays inside the adapter. Never expose provider tokens/types in Protobuf. Do not assume object rename is atomic; promotion must use a provider-safe copy/verify operation and be recorded as a lifecycle transition.

## 6. Initial configurable limits

Conservative pilot defaults, to validate against a real file corpus:
- maximum single upload: 100 MiB;
- display name: 1–160 Unicode characters;
- filename: sanitized, 1–255 Unicode characters;
- initial allowed types: PDF, JPEG and PNG;
- CAD/BIM and archive formats require separate parser/scanner review;
- reject executable content, ambiguous polyglots, path traversal names and unsupported archives;
- detect MIME from bytes/signature, not browser Content-Type;
- enforce per-project and per-actor rate/storage quotas;
- verify actual size after upload and constrain presigned policy where supported.

These are product defaults, not statutory limits.

## 7. Authorization and privacy

- Derive actor from verified JWT context for every RPC.
- Verify project access through Construction Project/shared authorization contract.
- Until delegated membership is implemented, only project owner may create/list/read/archive documents.
- Mint download URLs only after fresh authorization and CLEAN scan state.
- Upload/download URLs are bearer secrets: never log, audit-store, emit in outbox or include in exception text.
- Object keys are opaque and never returned as storage paths.
- Avoid cross-project existence disclosure; return NOT_FOUND where appropriate.
- Use safe Connect error mapping.
- Classification drives retention/export policy; default is project-confidential.
- GDPR retention/deletion schedule is a production gate.

## 8. Persistence, audit and events

Use dedicated database ownership according to service deployment policy. Migrations define documents, immutable versions, upload intents, audit facts, outbox and indexes. Enforce unique version numbers, unique idempotency scope, valid states, positive sizes and references with database constraints.

Each command transaction writes domain changes, audit fact and Protobuf EventEnvelope outbox atomically. Candidate events:
- ProjectDocumentCreated
- ProjectDocumentUploadInitiated
- ProjectDocumentVersionQuarantined
- ProjectDocumentVersionScanCompleted
- ProjectDocumentArchived

Events contain stable IDs, project/baseline refs, version, actor ref, timestamps and minimal integrity/state metadata. Never include bytes, signed URLs, credentials, raw document text or unnecessary PII. Consumers use inbox/dedup and do not infer authorization from event receipt.

## 9. Malware scanning

Scanning is an asynchronous worker boundary, not a synchronous RPC side effect. A durable scan task is created transactionally after successful upload finalization. A worker claims tasks with lease/attempt metadata, scans quarantined bytes, records scanner/signature versions and emits a result event.

- Scanner unavailable or timeout: no clean transition.
- Infected: mark unavailable and raise an operational alert.
- Clean: promote immutable object to clean namespace, verify checksum, then mark version CLEAN.
- Duplicate deliveries and worker restarts must not duplicate lifecycle transitions.
- Preview, OCR, extraction and AI are deferred from P3.1.

## 10. Required tests

Unit: filename/display-name sanitization; media and size boundaries; state transition guards; checksum verification; idempotency fingerprint; URL expiry; safe error mapping.

PostgreSQL integration: document/version/intent/audit/outbox atomicity; owner-scoped access and cross-owner NOT_FOUND; idempotent retry and conflicting payload; immutable version sequence; finalize retry; expired intent; no download before CLEAN; clean download only for authorized owner; archive preserves historical versions.

ConnectRPC wire contract: authenticated Protobuf requests/responses; unauthenticated 401; invalid input 400; cross-owner 404; missing upload object rejected; duplicate finalize; storage outage maps to safe UNAVAILABLE; every public RPC exact-listed in NGINX and service-runtime allowlists.

Storage adapter: deterministic fake for unit tests and ephemeral S3-compatible service in Compose CI; test presigning, HEAD, checksum, quarantine promotion, URL expiry and reconciliation. CI requires no cloud credentials.

## 11. Implementation sequence

1. ADR-0026 and this specification.
2. Select an S3-compatible test service for CI and define provider-neutral adapter.
3. Add Protobuf contract and compatibility/lint checks.
4. Implement migrations, repository invariants and owner-scoped ConnectRPC.
5. Implement upload intent/finalize/download with quarantine lifecycle.
6. Add durable scanner task/outbox and deterministic scanner adapter for CI; production scanner selection remains an operational security decision.
7. Add Compose integration and wire-level contract tests.
8. Update NGINX/service-runtime allowlists only for implemented methods.
9. Update security baseline and roadmap from verified implementation state.

SPA remains untouched.
