# New Backend Work

Use this flow when building a new backend service, bounded context, endpoint group, async pipeline, or major architectural replacement. `SYSTEM.md` owns system truth. `ARCHITECTURE.md` owns durable cross-repo conventions and boundaries. `.platypus/services/<slug>.md` holds the service brief for one module or route group. Complete [init.md](init.md) first when `SYSTEM.md` is missing; a missing `ARCHITECTURE.md` does not route back to `init`.

## 1. Decide What Is Already True

Read `SYSTEM.md`, `ARCHITECTURE.md` (use `.agents/skills/platypus/scripts/platypus architecture-lookup <term>` when compacted), existing `.platypus/services/` briefs, representative handlers, schemas, and migrations.

- **Incremental extension:** Inherit incumbent `ARCHITECTURE.md` boundaries, `layers.order`, API envelope, ID format, and migration tool. Resolve only the new endpoints, schema deltas, and failure modes.
- **New bounded context inside an established system:** Keep system-wide conventions fixed; design the new module's domain model, contracts, and data ownership cleanly without leaking cross-context entities (``).
- **Architectural replacement:** Preserve `SYSTEM.md` domain invariants, consumers, and SLOs; treat old module structure as evidence and anti-reference rather than copying legacy coupling.
- **No `ARCHITECTURE.md` yet:** If coherent backend code exists, align with its conventions and let `platypus-documenter` record `ARCHITECTURE.md` at finish rather than inventing a conflicting style.

## 2. Clarify Unknowns & Select Service Mode

Before writing code, ask 2–3 focused questions only for material gaps the repo and prompt do not settle. Ask with Codex's structured user-input/question tool when available, or directly in chat if it is not, and wait for the answer before continuing. Skip settled facts, and pick the primary **Service Mode** for the target surface:

- **`transact`**: State-mutating workflows (orders, billing, auth, ledger). Prioritize ACID boundaries, idempotency keys, optimistic/pessimistic locks, transactional outbox, and audit logs.
- **`query`**: Scalable reads (feeds, search, reporting). Prioritize projections/CQRS, composite/covering indexes, N+1 prevention, cursor/keyset pagination, and bounded payloads.
- **`stream`**: Async consumers, queues, webhooks, durable workflows. Prioritize at-least-once idempotent consumers, schema compatibility, DLQs, backpressure, and replay safety.
- **`contract`**: External, partner, or BFF APIs. Prioritize backward compatibility, versioning/deprecation, rate limits, RFC 9457 error clarity, and OpenAPI/GraphQL/Protobuf parity.

Confirm what must remain untouched and what failure or concurrency scenario would break the feature. For `shape`, stop here and return to [shape.md](shape.md) without writing briefs or code.

## 3. Record the Architecture Contract

Before writing implementation code, persist a development-only **Architecture Contract** under `## Architecture contract` in the target's service brief (`.platypus/services/<slug>.md`). Read any existing brief first, write the updated markdown to a temp file, persist it with `service-brief`, and delete the temp file:

```bash
.agents/skills/platypus/scripts/platypus service-brief read <primary-target>
.agents/skills/platypus/scripts/platypus service-brief write <primary-target> <body-file> [related-target ...]
```

Include all six compact blocks (~150–250 words total; never spend turns counting words):
- **MODE:** `transact` | `query` | `stream` | `contract` and why.
- **BOUNDARY:** Bounded context, owned tables/aggregates, allowed dependency direction (`layers.order`), and callers.
- **CONTRACT:** Endpoints/operations/events, validation schema, pagination/limits, `Idempotency-Key` rules, and error envelope.
- **DATA & TRANSACTIONS:** Schema/migration delta, indexes, locking/concurrency guard, and explicit transaction boundaries (zero external I/O inside open tx).
- **FAILURE MODES:** Timeouts, retry budget/jitter, circuit breaker/DLQ, authz/tenant isolation check, and structured log/metric signals.
- **FINISH:** Verbatim exit gate: `"unreviewed and undocumented is unfinished; this build ends with the finish review, verification tests, clean detector scan, and architecture doc handoff"`.

After writing, read the persisted brief once more (`.agents/skills/platypus/scripts/platypus service-brief read <primary-target>`) and verify all six contract blocks are present before editing source files.

**Never leak the development-only Architecture Contract into runtime or shipping artifacts:** do not copy it into API responses, OpenAPI/GraphQL/Protobuf descriptions, SQL comments, HTTP headers, client bundles, or error payloads.

## 4. Implement with Discipline

Load [craft-floor.md](craft-floor.md) immediately before the first edit. Build the committed architecture end-to-end:

1. **Contract & Edge Validation:** Define strict input/output DTOs and OpenAPI/SDL/Proto specs first; validate at the boundary; never return raw ORM entities.
2. **Domain & Application Core:** Keep business invariants pure inside `domain`/`application` layers per `layers.order`; isolate DB/HTTP clients behind ports or repository modules.
3. **Data & Zero-Downtime Migrations:** Add indexes on all FKs, use `NUMERIC`/minor-units for money, keep locks bounded, and include reversible down steps.
4. **Resilience & Observability:** Set timeouts on every outbound call, wrap mutations in short atomic transactions, propagate `trace_id`/`request_id` in structured JSON logs with PII redacted, and ensure graceful shutdown on workers/servers.
5. **Tests:** Write unit tests for domain invariants, integration tests for happy paths and authz/tenant isolation, and explicit failure/rollback/idempotency tests. Run the project's test suite, typechecker, and `.agents/skills/platypus/scripts/platypus detect --json --changed` (when no automatic hook ran) and fix every finding.

## 5. Finish Review Gate

Spawn the shipped `platypus-finish-reviewer` subagent (read-only) with: the user request, confirmed answers, changed file paths, `SYSTEM.md`, `ARCHITECTURE.md`, the Service Brief path, `reference/craft-floor.md`, detector/hook output, and test results. (If no subagent tool exists in this harness, read `reference/degraded/finish-reviewer.md` inline and disclose `⚠️ DEGRADED: inline finish review (<reason>)`.)

- If `disposition: rebuild`: re-derive the violated boundary or contract and re-run a full finish review.
- If `disposition: fix`: apply every item in `material_fixes`, re-run tests and detector, and send the updated files back to `platypus-finish-reviewer` for its **Verdict Pass** until `disposition: ship`.

## 6. Architecture Doc Handoff

On a new bounded context, new system, or approved architecture shift (not an ordinary narrow extension):
- If `ARCHITECTURE.md` already exists, collect the user's choice first: Ask with Codex's structured user-input/question tool when available, or directly in chat if it is not, and wait for the answer before continuing. Offer refresh, overwrite, or merge.
- Spawn `platypus-documenter` (or read `reference/degraded/documenter.md` inline if subagents are unavailable) passing the project root, touched paths, Service Brief, `SYSTEM.md`, `reference/document.md`, and the user's `refresh | overwrite | merge` choice (or `create` when absent) to update `ARCHITECTURE.md` and `.platypus/architecture.json` from the built code.

On ordinary extensions, keep existing `ARCHITECTURE.md` untouched unless drift affects the new contract, and report any unrelated pre-existing drift without modifying it unasked.
