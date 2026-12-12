/**
 * Realistic-looking SYSTEM.md / ARCHITECTURE.md and backend service fixtures.
 *
 * Long enough to clear the "<200 chars / placeholder" heuristic the loader
 * uses to decide whether to gate on `init`. Plausible enough that the agent
 * treats them as real context rather than test scaffolding.
 */

export const ARCHITECTURE_CASE_ANSWER =
  'Build an idempotent POST /v1/orders endpoint in src/routes/orders.ts, preserving SYSTEM.md invariants and ARCHITECTURE.md layer boundaries. Require an Idempotency-Key header, wrap order insert and outbox event insert in one PostgreSQL transaction, validate payloads with Zod, and return RFC 9457 error envelopes on conflicts or validation failures. No additional details are needed.';

export const SYSTEM_MD_SAMPLE = `# Acme Ledger API

<!-- platypus:system-schema 1 -->

## Topology

modular-monolith

## Stack
- Runtime: Node.js 22, TypeScript 5
- Framework: Fastify 5
- Primary datastore: PostgreSQL 16 (Prisma ORM)
- Queue / Outbox: Transactional outbox table polled by worker process

## Consumers & Actors
- First-party web & mobile checkout clients
- Stripe & partner settlement webhooks
- Internal finance reconciliation cron jobs

## System Purpose & Domain Invariants
Acme Ledger API processes merchant orders, captures payments, and records immutable double-entry ledger postings. Invariants:
- Every mutating order/payment request must be idempotent on \`Idempotency-Key\`.
- Ledger entries for a transaction must sum to zero; negative balances are rejected inside the database transaction.
- Tenant isolation (\`tenant_id\`) is enforced on every query and mutation.

## SLOs & Scale Envelope
- Peak load: 600 RPS writes, 2,500 RPS reads
- Latency: p95 < 80ms, p99 < 180ms
- Consistency: strict serializable/read-committed ACID on ledger writes; at-least-once outbox delivery

## Compliance & Data Classification
- PII (email, billing address) encrypted at rest and redacted from logs
- PCI scope delegated to Stripe payment tokens; raw PANs are never stored
`;

export const SYSTEM_MD_UNSTAMPED = `# Acme Ledger API

## Topology

modular-monolith

## Stack
Node.js 22, TypeScript, Fastify 5, PostgreSQL 16.

## System Purpose & Domain Invariants
Processes merchant orders and double-entry ledger postings. Every write is idempotent and tenant-isolated.

## Consumers & Actors
Web checkout clients and Stripe webhooks.

## SLOs & Scale Envelope
Peak 600 RPS; p99 < 180ms.
`;

export const ARCHITECTURE_MD_SAMPLE = `---
name: Acme Ledger API
topology: modular-monolith
api:
  style: rest
  versioning: url-prefix
  pagination: cursor
  errorEnvelope: rfc9457
data:
  primaryStore: postgresql
  idFormat: uuidv7
  migrations: prisma
layers:
  order:
    - domain
    - application
    - infrastructure
    - transport
observability:
  logging: pino-json
  tracing: opentelemetry
resilience:
  defaultTimeoutMs: 5000
---

# Architecture: Acme Ledger API

## System Overview
Modular monolith exposing REST endpoints under \`/v1/*\` backed by PostgreSQL and a transactional outbox.

## Containers & Module Boundaries
- \`src/domain/\`: pure business invariants and value objects (no DB or HTTP imports)
- \`src/application/\`: use-case orchestrators and transaction boundaries
- \`src/infrastructure/\`: Prisma repositories, outbox publisher, HTTP clients
- \`src/transport/\`: Fastify route handlers, Zod validation, RFC 9457 error serializer

## Domain Model & Data Ownership
Orders, ledger postings, and idempotency records live in PostgreSQL; amounts are stored as integer minor units (\`amount_cents\`).

## API & Event Contracts
REST JSON under \`/v1/\`, cursor pagination (\`cursor\`, \`limit\`), RFC 9457 \`application/problem+json\` errors.

## Authn, Authz & Tenant Isolation
Bearer JWT verified via JWKS; every query filters by authenticated \`tenant_id\`.

## Resilience, Concurrency & Transactions
Outbound calls carry a 5000ms \`AbortSignal.timeout\`; mutations run inside \`prisma.$transaction\` without external I/O.

## Observability & Operations
Structured Pino JSON logs with \`trace_id\` and \`request_id\`; \`GET /health\` and \`GET /ready\` probes.

## Architectural Do's and Don'ts
- Never return raw Prisma entities directly from HTTP handlers.
- Never issue SQL queries inside loops; batch or join instead.
`;

export const MINIMAL_BACKEND_ROUTE = `import type { FastifyInstance } from 'fastify';
import { Pool } from 'pg';

const pool = new Pool();

export async function registerOrderRoutes(app: FastifyInstance) {
  app.get('/v1/orders', async (req) => {
    const tenantId = (req.headers['x-tenant-id'] as string) || '';
    const result = await pool.query(\`SELECT * FROM orders WHERE tenant_id = '\${tenantId}'\`);
    return result.rows;
  });
}
`;

export const BACKEND_SERVICE_FILES = {
  'package.json': `${JSON.stringify(
    {
      name: 'acme-ledger-api',
      type: 'module',
      dependencies: { fastify: '^5.0.0', pg: '^8.13.0', zod: '^3.23.0' },
      scripts: { test: 'node --test', build: 'tsc --noEmit' },
    },
    null,
    2,
  )}\n`,
  'db/schema.sql': `CREATE TABLE orders (
  id UUID PRIMARY KEY,
  tenant_id UUID NOT NULL,
  amount_cents BIGINT NOT NULL,
  status TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
`,
  'src/domain/order.ts': `export interface OrderRecord {
  id: string;
  tenantId: string;
  amountCents: number;
  status: 'pending' | 'paid';
}
`,
  'src/routes/orders.ts': MINIMAL_BACKEND_ROUTE,
};

export const WORKFLOW_ADVICE_FILES = {
  'SYSTEM.md': SYSTEM_MD_SAMPLE,
  'ARCHITECTURE.md': ARCHITECTURE_MD_SAMPLE,
  ...BACKEND_SERVICE_FILES,
};

export const COEXISTENCE_FRONTEND_FILES = {
  'PRODUCT.md': '# Acme Storefront\n\n## Platform\nweb\n\n## Product Purpose\nCustomer storefront.\n',
  'DESIGN.md': '# Acme Storefront Design\n\n## Colors\n- `--ink`: #111111\n',
  'src/components/Hero.tsx': 'export const Hero = () => <h1 className="text-purple-600">Acme</h1>;\n',
};
