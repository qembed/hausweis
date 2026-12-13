# Organization Service

## First vertical slice: CreateOrganization

The first implemented command is `OrganizationService/CreateOrganization`.
It is an authenticated ConnectRPC unary call using the Protobuf binary codec.

### Trust boundary

- The browser sends `display_name`, `kind`, and an optional `registration_number`.
- The browser MUST NOT send an actor/user ID.
- The service runtime verifies the bearer JWT and places the resulting
  `VerifiedActorContext` in the HTTP request extensions.
- ConnectRPC forwards those extensions to `RequestContext`; the handler derives
  the owner UUID from the verified JWT subject.
- A missing or malformed actor context is rejected as unauthenticated.

Actor fields previously present in the Organization request messages are
reserved in the Protobuf contract so they cannot be accidentally reused.

### Transaction

A successful call performs the following operations in one PostgreSQL transaction:

1. Insert the organization.
2. Insert an active membership for the authenticated creator.
3. Serialize `OrganizationCreatedPayload` with Buffa/Protobuf and insert the
   `organization.created` outbox record.
4. Commit and return the organization ID and creation timestamp.

If any insert fails, the transaction is rolled back. The outbox event is never
visible without the organization and owner membership.

### Current scope and next work

This slice implements the backend RPC and its persistence boundary. The current
repository has no browser SPA package or Rust/WASM frontend crate in the Cargo
workspace yet. The next frontend increment must add the SPA/client package,
generate and reuse the shared `hausweis-proto` messages, send the bearer token,
and render loading/success/error states around this RPC. It must not connect to
PostgreSQL or call internal infrastructure directly.

Follow-up slices: Get/Update Organization, ListMemberships, invitation lifecycle,
and Access Control grants for organization owners.
