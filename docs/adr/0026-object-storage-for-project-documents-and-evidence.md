# ADR-0026: Object Storage for Project Documents and Evidence

- Status: Accepted for MVP implementation
- Date: 2026-12-20
- Related: ADR-0024, ADR-0025, Construction Domain Data Ownership & Event Model v0.1

## Context

hAusWeis stores architectural projects, permits, technical documents, photos, videos, measurements, test protocols and other construction evidence. These objects may contain personal data, property details and commercially sensitive information. The platform needs immutable content references, provenance, scoped access, malware controls, short-lived browser access and provider portability.

## Decision

### Provider-neutral storage

Use an S3-compatible API behind an infrastructure adapter. Domain contracts and database records refer to opaque object IDs, never provider URLs, bucket names, account IDs or vendor SDK types. The selected provider and region are deployment configuration.

Production must use an EU region and complete a documented residency and transfer assessment before accepting customer files. Do not claim Latvia-only residency unless primary storage, replicas, backups, scanner processing, support access and subprocessors substantiate it.

### Private trust zones

Use private, non-public storage namespaces for:
- quarantine: newly uploaded objects, unavailable for ordinary download;
- clean originals: malware-scanned immutable originals;
- derived artifacts: previews, thumbnails and extracted content, each linked to its source and processing version.

Anonymous access and public ACLs are prohibited. Require TLS and encryption at rest using provider KMS/key-management integration. Document key ownership, rotation and recovery.

### Upload protocol

1. An authenticated actor requests an upload intent through the owning domain API.
2. The service validates project scope, purpose, declared size, allowed media category and quota.
3. The service creates a pending upload record and opaque server-generated quarantine object key.
4. The service returns a short-lived presigned upload URL and required headers. Treat the URL as a bearer capability: never log it, persist it in audit payloads or publish it in events.
5. The client uploads directly to object storage over TLS. Domain services never proxy file bytes.
6. The client calls a finalize RPC. The service verifies object existence, actual size, checksum and expected intent state using storage-side metadata and server-side checksum verification where needed.
7. The object remains quarantined until asynchronous malware scanning completes. Only a clean result can make it downloadable. Scanner failure, timeout or unsupported content fails closed.

Upload URLs have a target maximum lifetime of 5 minutes, are scoped to one object and one operation, and enforce content constraints where supported. Expired intents and abandoned multipart uploads are cleaned up.

### Download protocol

The caller requests a download through the domain API. The owning service authorizes the current actor, checks that the object is clean and retained, then returns a short-lived presigned GET URL (target maximum 2 minutes). Revocation prevents new URLs; already issued URLs remain usable until expiry. Never expose permanent object URLs.

### Integrity and immutability

- Verify SHA-256 server-side or use a provider-validated checksum; client metadata alone is untrusted.
- Persist actual size, detected media type, checksum, object generation/version and provenance.
- Original objects are immutable. Replacements create a new domain version and object reference; they never overwrite originals.
- S3 ETag is not a portable SHA-256 digest.
- Derived artifacts are separate objects with source reference, transformation name/version and their own checksum.
- Object keys are random and opaque; they contain no project IDs, filenames, addresses or PII.

### Malware and content processing

A durable asynchronous worker scans quarantined objects before download, preview, extraction or AI processing. It validates file signatures, enforces size/archive-expansion/CPU/time limits and records scanner, signature database version, timestamp and outcome. Encrypted archives, malformed or unsupported files and scanner outages remain blocked or require manual review. Processing retries are idempotent.

### Retention and deletion

Retention is driven by document classification and an approved schedule. Support active, superseded, pending deletion, deleted and legal-hold states. Deletion is an audited asynchronous task reconciled against replicas and backups. Legal hold blocks physical deletion but does not grant access. Do not promise irreversible backup deletion until backup expiry and provider behavior are documented.

### Data protection and recovery

Before production, document EU regions for primary data, replicas, backups, logs, scanning and support access; assess GDPR roles, lawful basis, processor agreements, subprocessors and international transfers. Logs and events must exclude file contents, presigned URLs, credentials and unnecessary PII.

The domain database is authoritative for ownership, lifecycle and authorization metadata; object storage is authoritative for bytes. Outbox events carry stable references only. Reconciliation detects missing/orphan objects, checksum mismatch and stuck scan states. Backup and restore tests are deployment gates.

## Consequences

Benefits: provider portability, no binary proxying through domain services, short-lived access, quarantine, immutable originals and traceable processing.

Costs: upload-intent/finalize state machine, asynchronous scanning, reconciliation and provider-specific operational configuration.

## MVP constraints

- Keep S3 SDK types out of Protobuf and domain entities.
- Implement upload intents and finalize before downloads.
- No public object access and no processing before clean scan.
- Never store or emit permanent URLs or presigned URLs.
- Provider credentials belong in deployment secret management, never in the repository or example environment.
- Provider selection remains a separate operational decision after cost, region, DPA, backup and security review.
