# Shape

Discover requirements, boundaries, contracts, and failure modes for a backend service or feature, then return a user-confirmed **Service Brief** without writing implementation code.

## Phase 1: Discovery Interview

Do not write source code, migrations, or final `ARCHITECTURE.md` edits yet. Inspect `SYSTEM.md`, `ARCHITECTURE.md` (or `workspace/custom-skills/platypus/scripts/platypus architecture-lookup <term>`), existing routes, schemas, and tests before asking anything.

### Cadence

- Use the structured question tool when available; otherwise ask and wait.
- Keep rounds to 2–3 focused questions and wait. One round is the default; add a second only if answers expose an unresolved boundary or failure risk.
- Assert obvious readings from the codebase and invite correction instead of asking a generic questionnaire.
- A sparse prompt requires at least one answer round; a precise spec may need only a quick confirmation.

### Round 1: Consumers, Mode & Domain Invariants

Choose the 2–3 questions that most alter the design:
- **Caller & Trigger:** Who invokes this capability (external client, internal service, webhook sender, queue/cron), and what is the primary SLA or throughput expectation?
- **Service Mode:** Is this primarily **`transact`** (ACID writes, idempotency, locking), **`query`** (scalable CQRS/indexed reads, pagination, caching), **`stream`** (async events, outbox, DLQs, replay), or **`contract`** (durable external/BFF API)?
- **Invariants & Ownership:** Which aggregates or tables own the state, and what business invariant must never break under retries or concurrency?

### Round 2: Contract, Data & Failure Boundaries (only if unresolved)

- **API / Event Shape:** Sync protocol (REST/GraphQL/gRPC) or async topic, versioning, pagination, idempotency key strategy, and error cases.
- **Schema & Rollout:** New tables/columns/indexes, zero-downtime expand/contract needs, and data retention or PII rules.
- **Failure Modes & Non-Goals:** Downstream timeouts/circuit breakers, partial-failure compensation, tenant isolation checks, and what must remain untouched.

## Phase 2: Resolve Architectural Fit

Load [new-work.md](new-work.md) and walk **Sections 1–2** only (aligning with incumbent `ARCHITECTURE.md`, `layers.order`, and mode priorities) to confirm the boundary and contract options. Return here before persisting `.platypus/services/` or writing any code.

## Phase 3: Write the Service Brief

Return the smallest brief that removes implementation ambiguity (5–7 tight sections for complex work; 3–5 bullets when settled):

1. **Mode & Boundary:** Selected Service Mode (`transact` | `query` | `stream` | `contract`), bounded context, allowed dependencies (`layers.order`), and callers.
2. **API / Event Contract:** Endpoints/operations/events, validation rules, pagination/limits, idempotency key, and RFC 9457 / error codes.
3. **Data & Migration Delta:** Tables/collections modified, indexes (including FKs), locking/concurrency strategy, and expand/contract rollout steps.
4. **Authz & Tenant Isolation:** Required authn mechanism, role/scope checks, and exact tenant/owner enforcement point.
5. **Resilience & Observability:** Outbound timeouts/retries/DLQs, transaction scope (no external I/O inside tx), structured log fields, and key metrics/alerts.
6. **Verification & Anti-Goals:** Required unit/integration/rollback tests, what stays untouched, and open decisions the builder must not invent.

## Confirm and Stop

Present the brief for explicit user confirmation or one correction round, then stop. `shape` never writes implementation code. If no human or structured answer mechanism exists, label assumptions plainly and stop.
