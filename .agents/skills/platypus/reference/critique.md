# Architecture Critique

Evaluate one backend service, module, or endpoint group using two independent assessments, synthesize a quantitative review, persist a snapshot for `polish`, and close with targeted priority questions. The chat response is the primary deliverable; the snapshot is an archive.

### Hard Invariants

- Assessment A (architecture & DX review) and Assessment B (static detector & drift evidence) are both required.
- Run Assessment A and Assessment B as two isolated subagents whenever a subagent tool is exposed. Running inline is a degraded fallback allowed ONLY when no subagent tool exists (or the user declined on harnesses that ask).
- If degraded for any reason, the report's first line MUST be: `⚠️ DEGRADED: single-context (<reason>)`. Never run a silent degraded critique.
- Assessment A MUST finish before Assessment B's detector output enters synthesis; deterministic tool findings anchor judgment if seen early.
- The closing questions are the LAST thing in your response; write the entire report out first. Every interactive run with `>= 3` Priority Issues ends with targeted questions; otherwise print `Questions skipped: <reason>`.

### Setup

1. **Resolve one stable target** (a service directory, module, router file, or OpenAPI spec; prefer a file/directory path over a local port).
2. **Confirm the target slugs cleanly:**
   ```bash
   .agents/skills/platypus/scripts/platypus critique-storage slug "<resolved-target>"
   ```
   If this exits non-zero (e.g., vague repo-root target), skip snapshot persistence and trend, but continue the critique.
3. **Read `.platypus/critique/ignore.md`** if it exists and drop matching findings silently.

### Assessment Orchestration

Spawn Assessment A and Assessment B as two isolated, parallel subagents that never see each other's output. Do not show partial output until synthesis.

Codex sub-agent gate:
- If `spawn_agent` is exposed and the user allowed sub-agents/delegation, spawn A and B immediately.
- If `spawn_agent` is exposed without explicit permission, ask once: "Platypus critique is designed to run two independent sub-agents for an unanchored assessment. May I use sub-agents for this critique?" and stop until answered.
- If declined, unavailable, or spawn fails, run sequentially inline and lead with `⚠️ DEGRADED: single-context (<exact reason>)`.
Prefer `fork_context: false` with self-contained prompts (cwd, target, `SYSTEM.md`, `ARCHITECTURE.md`, output contract).

**Read-only / delegated fallback:** If subagents are unavailable, finish Assessment A completely first, then run Assessment B, then synthesize, leading with `⚠️ DEGRADED: single-context (<reason>)`.

### Assessment A: Backend Architecture & DX Review (Isolated)

Inspect `SYSTEM.md`, `ARCHITECTURE.md`, any `.platypus/services/` brief, and the target's entrypoints, domain logic, repositories/queries, migrations, outbound clients, tests, and specs. Think like a principal systems architect.

Evaluate:
1. **Architectural specificity & boundary fit:** Are domain boundaries, invariants, and `layers.order` respected, or are HTTP, ORM, and business rules tangled together?
2. **10 Backend Architecture Heuristics (score 0–4 each; mark `n/a` only if genuinely inapplicable and renormalize `max_score`):**
   - `1` **Domain Boundary Clarity**: Clean bounded contexts, explicit ports/adapters, inward dependency direction.
   - `2` **Contract Ergonomics & Consistency**: Predictable endpoints/operations, HTTP semantics, RFC 9457 errors, cursor pagination, schema parity.
   - `3` **Data Model & Query Fitness**: Normalized/appropriate schema, indexed FKs and predicates, zero N+1 loops, bounded queries.
   - `4` **Transaction & Concurrency Safety**: Short atomic transactions, no external I/O in tx, idempotency keys, race/lock safety.
   - `5` **Failure & Resilience Discipline**: Outbound timeouts, bounded jittered retries, circuit breakers, DLQs, graceful shutdown.
   - `6` **Authz & Tenant Isolation Clarity**: Fail-closed authn/authz, consistent BOLA/tenant scoping, strict input validation.
   - `7` **Observability & Operability**: Structured JSON logs, redacted secrets/PII, correlation/trace IDs, RED metrics, liveness/readiness probes.
   - `8` **Evolution & Backward Compatibility**: Additive schema/API evolution, zero-downtime migrations, clean versioning/deprecation.
   - `9` **Simplicity & Layer Proportionality**: No speculative abstractions, pass-through DTOs, or premature distribution.
   - `10` **Verification & Testability**: Fast domain unit tests, real DB/contract integration tests, explicit rollback and error-path tests.
3. **Consumer & Operator Scenarios:** Walk 2–3 relevant actors (API integrator, on-call SRE, concurrent/malicious caller, or consumers from `SYSTEM.md`) through the primary path and list concrete red flags (`file:line`).

Report every defect as its own finding (`F1`, `F2`, ...) with `P0`–`P3` severity, heuristic `#`, `file:line`, impact, and concrete fix. For each heuristic scored `< 4`, name which findings unlock the next point (`F2, F5 -> 3`).

### Assessment B: Static Detector & Drift Evidence (Isolated)

Run:
```bash
.agents/skills/platypus/scripts/platypus detect --json <target>
```
Exit `0` = no findings; `2` = findings. Also compare shipped handlers/migrations against `ARCHITECTURE.md` frontmatter (`api`, `data`, `layers.order`, `observability`, `resilience`) and OpenAPI/GraphQL/Proto specs if present. Return counts, rule IDs, `file:line` locations, suspected false positives, and any drift. Do not rerun `platypus detect` in the parent after Assessment B returns usable output.

### Generate Combined Report

Weave Assessment A and B together (note where they agree, what `detect` caught, and any false positives):

- **Header Provenance:** First line MUST be `Method: dual-agent (A: <id> · B: <id>)` or `⚠️ DEGRADED: single-context (<reason>)`.
- **Architecture Health Score Table:** Columns `| # | Heuristic | Score | Key Issue |` for heuristics `1..10`, ending with `| **Total** | | **??/<max_score>** | **[Rating band]** |` (90%+ Excellent, 70%+ Good, 50%+ Acceptable, 30%+ Poor, <30% Critical).
- **Boundary & Contract Verdict:** Unanchored architectural judgment + detector summary.
- **What's Working:** 2–3 verified strengths.
- **Priority Issues:** Top 3–5 `P0`–`P3` issues (`P0` Blocking, `P1` Major, `P2` Minor, `P3` Polish) with impact, concrete fix, and suggested command from `$platypus adapt, $platypus animate, $platypus audit, $platypus bolder, $platypus clarify, $platypus colorize, $platypus critique, $platypus delight, $platypus distill, $platypus document, $platypus harden, $platypus layout, $platypus onboard, $platypus optimize, $platypus overdrive, $platypus polish, $platypus quieter, $platypus shape, $platypus typeset`.
- **Consumer & Operator Red Flags:** Concrete failures per actor/persona.
- **Minor Observations & Architectural Questions:** 2–3 pointed trade-off questions.
- **All Findings:** Count in chat (or full table `| ID | P | H | Where | What | Fix |` if not persisted).

#### Run Notes
Final-chat only (exclude from persisted snapshot body): target slug, ignore file status, assessment independence, CLI detector status, and temp-file cleanup.

### Deliver, Check History, Persist & Close

1. **Deliver the full report in chat first** (never write it only to disk).
2. **Since Last Run:** Only after delivering, check for the latest non-closed snapshot in `.platypus/critique/*.md` matching this target (`closed: true` excluded). Compare each prior finding against current code (`fixed`, `partly fixed`, `still open`, `unchecked`) without altering current scores.
3. **Persist the Snapshot** (unless slug was null): Write the report body (excluding Run Notes and closing questions) to a temp file, write JSON metadata to a second temp file (never pass report text in shell env vars), run `critique-storage write`, and delete both temp files:
   ```json
   {"target":"<user phrasing>","title":"<service or module name>","url":"","pr":"<PR or empty>","heuristics":[{"n":1,"score":3}],"total_score":28,"max_score":40,"na_heuristics":"","p0_count":0,"p1_count":2,"p2_count":3,"p3_count":1}
   ```
   ```bash
   .agents/skills/platypus/scripts/platypus critique-storage write "<resolved target>" <body-file> --meta <meta-file>
   .agents/skills/platypus/scripts/platypus critique-storage trend "<resolved target>" 5
   ```
   Print the trend line and `.platypus/critique/<filename>` path (skip silently on `REPORTS OFF:`).
4. **Ask the User (Final Gate):** Ask with Codex's structured user-input/question tool when available, or directly in chat if it is not, and wait for the answer before continuing. If the report has `>= 3` Priority Issues (and is not delegated/read-only), ask 2–4 targeted questions with concrete options tied directly to findings (priority area, trade-off intent, scope). Otherwise end with `Questions skipped: <reason>`. After the user answers, list prioritized commands from `$platypus adapt, $platypus animate, $platypus audit, $platypus bolder, $platypus clarify, $platypus colorize, $platypus critique, $platypus delight, $platypus distill, $platypus document, $platypus harden, $platypus layout, $platypus onboard, $platypus optimize, $platypus overdrive, $platypus polish, $platypus quieter, $platypus shape, $platypus typeset` ending with `$platypus polish`.
