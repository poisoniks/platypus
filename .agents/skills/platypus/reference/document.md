# Document Flow

Generate `ARCHITECTURE.md` at the project root (or workspace root in a monorepo) alongside its `.platypus/architecture.json` sidecar, capturing C4 boundaries, API/data conventions, and binding ADRs from shipped code.

`ARCHITECTURE.md` combines normative YAML frontmatter (consumed by `platypus context`, `platypus doctor`, and `platypus architecture-lookup`) with up to **8 canonical C4-informed Markdown sections** in fixed order. **Frontmatter is normative; prose explains boundaries and rationale.**

## Normative Frontmatter Schema

```yaml
---
name: Acme Payments API
topology: modular-monolith
api:
  style: rest # rest | graphql | grpc | hybrid
  versioning: url-prefix # url-prefix | header | none
  pagination: cursor # cursor | offset | keyset
  errorEnvelope: rfc9457 # rfc9457 | custom | graphql-errors
data:
  primaryStore: postgresql
  idFormat: uuidv7 # uuidv7 | ulid | uuid | bigint
  migrations: prisma # prisma | drizzle | alembic | golang-migrate | flyway | sql
layers:
  order: [domain, application, infrastructure, transport]
observability:
  logging: pino-json
  tracing: opentelemetry
resilience:
  defaultTimeoutMs: 5000
---
```

Rules enforced by `platypus doctor`:
- Enum values must match the allowed sets above (`topology`, `api.style`, `api.versioning`, `api.pagination`, `api.errorEnvelope`, `data.idFormat`, `data.migrations`).
- `layers.order` lists actual module/layer directories present in the codebase in inward-to-outward (or allowed dependency) order. Omit `layers` if the codebase is a flat single-module service rather than fabricating directories.
- `topology` must match `SYSTEM.md`'s `## Topology`.

## Canonical Markdown Body (8 Sections in Order)

1. `## System Overview`
2. `## Containers & Module Boundaries`
3. `## Domain Model & Data Ownership`
4. `## API & Event Contracts`
5. `## Authn, Authz & Tenant Isolation`
6. `## Resilience, Concurrency & Transactions`
7. `## Observability & Operations`
8. `## Architectural Do's and Don'ts`

Omit sections that genuinely do not apply rather than padding with generic boilerplate, but preserve this exact heading order so `platypus architecture-lookup` and `architecture-compact` index cleanly.

## Existing-File Consent Gate

If `ARCHITECTURE.md` already exists, **do not silently overwrite it**. Show the user what exists first. Ask with Codex's structured user-input/question tool when available, or directly in chat if it is not, and wait for the answer before continuing. Offer refresh, overwrite, or merge. (On a greenfield build's initial finish-handoff where `ARCHITECTURE.md` was never written, create it directly.)

## Two Modes

- **Scan mode (default):** Code, schemas, or API specs exist. Extract bottom-up from the codebase, confirm qualitative ADRs/boundaries, then write `ARCHITECTURE.md` + `.platypus/architecture.json`.
- **Seed mode (`--seed` or pre-code repo):** No backend implementation exists yet. Ensure `SYSTEM.md` exists first (run [init.md](init.md) if missing), establish agreed boundaries and frontmatter conventions with the user, mark unresolved code paths `[to be resolved on first build]`, and skip `.platypus/architecture.json` until code exists.

## Scan Mode Workflow

### Step 1: Inspect Code Bottom-Up (C4 Synthesis)

Scan the codebase in bottom-up order:
1. **Code & Domain Modules:** Entities, value objects, domain services, repository ports, and shared error/validation helpers.
2. **Application & Transport Layers:** Controllers, HTTP/GraphQL/gRPC handlers, middleware, authz guards, queue consumers, and cron jobs.
3. **Data & Migrations:** SQL schemas, Prisma/Drizzle/SQLAlchemy models, migration history, indexes, and cache stores (Redis).
4. **Contracts & Infra:** `openapi.*`, `.graphql`, `.proto`, `Dockerfile`, `docker-compose*`, and observability setup (loggers, OTel SDK, `/healthz` + `/readyz`).

Record exact relative file and directory paths (`src/orders/domain`, `prisma/schema.prisma`, `openapi.yaml`). Never record unverified or planned paths; `platypus doctor` flags dead paths as `architecture-md-dead-path`.

### Step 2: Confirm Qualitative Decisions

Ask with Codex's structured user-input/question tool when available, or directly in chat if it is not, and wait for the answer before continuing. Ask at most one focused round (`<= 3` questions) only if the codebase leaves material architectural intent ambiguous:
- **Architectural North Star & Trade-offs:** Which domain boundaries or consistency/latency trade-offs are deliberate invariants vs. legacy debt?
- **Undocumented ADRs:** Are apparent cross-module imports or mixed conventions intentional exceptions or drift to flag under `Architectural Do's and Don'ts`?

Never canonize a `craft-floor.md` violation (raw SQL interpolation, swallowed errors, `FLOAT` money columns, leaked ORM entities) as an intentional house rule. Note pre-existing violations briefly as known drift if needed.

### Step 3: Write `ARCHITECTURE.md`

Write the validated YAML frontmatter followed by the 8 canonical C4-informed sections. Keep prose concrete, citing real module paths, concrete endpoints/topics, table ownership boundaries, authz enforcement points, timeout/retry budgets, log fields, and named ADRs (e.g., `**The Outbox Rule.** Every cross-context event writes to the outbox table inside the domain DB transaction.`).

### Step 4: Write `.platypus/architecture.json` Sidecar

Write `.platypus/architecture.json` (`schemaVersion: 1`) alongside `ARCHITECTURE.md` so `platypus architecture-lookup` can resolve containers, modules, contracts, datastores, and ADRs on demand:

```json
{
  "schemaVersion": 1,
  "generatedAt": "2026-12-12T10:00:00Z",
  "title": "Acme Payments API",
  "containers": [
    {
      "id": "api-server",
      "name": "Payments API",
      "boundary": "HTTP/REST Edge",
      "responsibility": "Validates requests, enforces tenant authz, invokes application use cases",
      "path": "src/server.ts"
    }
  ],
  "modules": [
    {
      "id": "billing",
      "name": "Billing Context",
      "boundary": "domain/application/infrastructure",
      "responsibility": "Invoices, idempotent charges, double-entry ledger",
      "path": "src/modules/billing"
    }
  ],
  "contracts": [
    {
      "id": "orders-openapi",
      "name": "Orders REST API v1",
      "boundary": "REST / RFC 9457 / cursor pagination",
      "summary": "Public and partner order lifecycle endpoints",
      "path": "openapi.yaml"
    }
  ],
  "datastores": [
    {
      "id": "primary-pg",
      "name": "PostgreSQL Primary",
      "boundary": "ACID relational store",
      "summary": "Source of truth for ledger, orders, and transactional outbox",
      "path": "prisma/schema.prisma"
    }
  ],
  "adrs": [
    {
      "id": "adr-001",
      "name": "Transactional Outbox",
      "summary": "Emit domain events via outbox table in same DB transaction",
      "path": "src/modules/outbox"
    }
  ]
}
```

### Step 5: Confirm & Check Size

Present a concise summary of `ARCHITECTURE.md` and `.platypus/architecture.json`, calling out any non-obvious ADRs or flagged drift. If `ARCHITECTURE.md` exceeds `platypus context`'s map budget, tell the user they can run `platypus architecture-compact` on demand; never compact silently without consent.
