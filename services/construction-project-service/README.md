# Construction Project Service

Owns construction projects, their site references and immutable Project Baseline versions.

- Actor identity is derived exclusively from `VerifiedActorContext`.
- Project access is owner-scoped in every query.
- Each project is created atomically with baseline version 1, an audit fact and outbox event.
- Baseline versions are append-only and protected by a PostgreSQL trigger.
- Idempotency keys are scoped to the authenticated owner.
- Latvia-only MVP site validation; cadastral/BIS registry verification is explicitly out of scope.

Public RPCs are exposed individually through NGINX only after their implementation and tests are included.
