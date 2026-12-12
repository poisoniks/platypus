# Async Workflows, Sagas & Event Systems

Design reliable asynchronous pipelines, sagas, transactional outboxes, CQRS projections, and durable workflows without distributed-lock fragility or silent message loss.

Read `SYSTEM.md` (topology, consistency posture) and `ARCHITECTURE.md` before introducing queues, workers, or sagas. Keep single-service ACID workflows in-process when distribution is unnecessary.

## 1. Transactional Outbox & At-Least-Once Delivery

Never commit a database write and publish to Kafka/RabbitMQ/SQS in two uncoordinated steps (dual-write split-brain). Use the **Transactional Outbox** pattern:
1. Inside the same ACID database transaction as the domain mutation, insert an immutable event row (`event_id`, `aggregate_type`, `aggregate_id`, `event_type`, `payload`, `trace_id`, `created_at`) into `outbox_events`.
2. A dedicated relay/CDC worker polls or tails the outbox, publishes to the broker, and marks rows dispatched.
3. Consumers treat delivery as **at-least-once**: deduplicate using an `inbox_processed_events (event_id PRIMARY KEY)` table (updated atomically in the consumer's transaction) or natural idempotent upserts.

## 2. Saga Orchestration vs. Choreography

Choose explicitly based on complexity:
- **Choreography:** Best for 2–3 loosely coupled reactions where services react to domain events. Guard against cyclic events and document the end-to-end event chain in `ARCHITECTURE.md`.
- **Orchestration:** Best for multi-step workflows (`>= 3` steps, branching, or per-step timeouts/compensations). A coordinator executes forward commands (`T1 -> T2 -> T3`) and runs idempotent **compensating actions** in strict reverse order (`C2 -> C1`) on permanent failure.

Saga invariants:
- Every forward step and every compensation step MUST be **idempotent** (`saga_id + step_name` key) and persist state transitions (`PENDING -> RUNNING -> COMPENSATING -> FAILED | COMPLETED`) in a durable `saga_log` or workflow engine.
- Configure **per-step timeouts** rather than one global timeout; a stuck compensation handler must publish to a DLQ and never silently stall in `COMPENSATING`.
- Keep saga steps async; never hold a synchronous DB lock across remote saga calls.

## 3. CQRS & Read Projections

Separate write models (normalized, invariant-enforcing) from read projections (denormalized, query-optimized) only when read scale, query shape, or event sourcing justifies eventual consistency:
- Define explicit **staleness SLAs** for consumers and expose `last_processed_position` / `checkpoint` tracking so projectors resume cleanly after restarts.
- Make every projector **idempotent and rebuildable** from the event stream or source-of-truth snapshots; isolate each projection so one failing projection does not block others.
- Enforce per-aggregate ordering via partition keys (`aggregate_id`) and optimistic version numbers (`expected_version`) on event stores.

## 4. Durable Workflows (Temporal / Queue Workers)

- **Workflow vs. Activity Separation:** Workflow orchestration logic must be **100% deterministic** (no `Date.now()`, `Math.random()`, direct HTTP/DB calls, or unseeded threading inside workflow code; use workflow-provided clocks/UUIDs and isolate all I/O inside Activities).
- **Retry, Backpressure & DLQ:** Classify errors into **retryable** (transient network/503) vs. **non-retryable** (validation/4xx/business rejection). Bound retries with exponential backoff + jitter and route poison messages after `max_attempts` to a Dead-Letter Queue (`dlq`) with `error_code`, `attempt_count`, and replay tooling. Bound worker concurrency/prefetch to protect downstream DB pools.
- **Event Evolution & Testing:** Keep event schemas backward-compatible (additive optional fields, explicit `schema_version`, or upcasters). Write replay/compensation tests injecting failures at every step index.
