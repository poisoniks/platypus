---
topology: modular-monolith
api:
  style: rest
  versioning: url-prefix
  pagination: cursor
  errorEnvelope: rfc9457
data:
  idFormat: uuidv7
  migrations: sql
layers:
  order:
    - routes
    - services
    - db
---

# Oracle Fixture Architecture

## Containers & Module Boundaries
HTTP routes live in `src/routes/orders.ts` and call domain services in `src/services/billing.ts`.

## Domain Model & Data Ownership
Orders and invoices are stored in `src/db/schema.sql`.

## API & Event Contracts
JSON endpoints under `/v1/orders` and `/v1/pricing`.

## ADR Index
- ADR-001: Single Postgres database with transactional outbox.
