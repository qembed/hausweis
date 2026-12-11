# House Passport Service

The service owns the customer-created House Passport aggregate and its PostgreSQL database.

## Runtime

- ConnectRPC service: `hausweis.passport.v1.HousePassportService`
- HTTP listener: `0.0.0.0:8080` by default
- Authentication: mandatory JWT verification through the shared runtime and Identity JWKS
- Database: `house_passport_db`, with separate `house_passport_app` and `house_passport_migrator` roles
- NGINX route: `/hausweis.passport.v1.HousePassportService/*`

Migrations run at service startup using `MIGRATOR_DATABASE_URL`; runtime queries use `DATABASE_URL`.

## Authorization boundary in this first vertical slice

The owner UUID is derived exclusively from `VerifiedActorContext.subject`. No request field can set or override ownership. Every read and mutation is scoped by both passport ID and authenticated owner ID. An absent passport and a passport belonging to another user return the same not-found result.

This initial implementation deliberately supports owner access only. Delegated contractor/employee access is not enabled until the Access Control decision is integrated. Organization membership and offers never grant passport access.

## Operations

- `CreatePassport`: creates an ACTIVE passport at PLANNING, version 1.
- `GetPassport`: reads an owned passport.
- `ListMyPassports`: keyset pagination ordered by creation time and UUID; page size defaults to 20 and is capped at 100.
- `UpdatePassport`: only `display_name`, `country_code`, and `location_description` are mutable; FieldMask and expected version are required.
- `ArchivePassport`: soft archive with expected-version check.

Each successful create/update/archive writes a Buffa Protobuf payload to `outbox_events` in the same PostgreSQL transaction as the aggregate change. The durable NATS publisher is a separate follow-up component; this service does not claim that outbox rows have already been published.

## Local development

Set `HOUSE_PASSPORT_DB_PASSWORD` and `HOUSE_PASSPORT_MIGRATOR_PASSWORD` in `.env`. The Compose stack initializes the dedicated database and starts this service behind NGINX.
