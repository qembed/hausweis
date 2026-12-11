# Local infrastructure

Versions are pinned in `../versions.env`. Copy the repository root `.env.example` to `.env` and replace local placeholders before starting.

The initial PostgreSQL major is 18 (latest supported 18.x patch line), rather than PostgreSQL 19.0: Temporal's supported persistence compatibility must be verified against PostgreSQL 19 before upgrading the shared local cluster. PostgreSQL 19 remains an explicit upgrade candidate.

The Compose stack is added incrementally. Do not use floating image tags such as `latest` in committed infrastructure.
