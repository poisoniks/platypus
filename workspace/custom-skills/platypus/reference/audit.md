# Technical & Security Audit

Run a systematic, code-level backend quality and security audit producing a scored P0–P3 report without modifying source files.

This is a technical verification pass, not an open-ended architecture critique. Ground every finding in exact `file:line` evidence and deterministic detector output.

## Orchestration

Delegate Dimension 1 (**Security & Authz**) to `platypus-security-reviewer` and Dimension 2 (**Data & Migrations**) to `platypus-data-reviewer` in parallel whenever a subagent tool is exposed. Meanwhile run `workspace/custom-skills/platypus/scripts/platypus detect --json <target>` and evaluate Dimensions 3–5 in the parent context, then synthesize all 5 dimensions into one report.

If no subagent tool is exposed (or the user declined on harnesses that ask), read `reference/degraded/security-reviewer.md` and `reference/degraded/data-reviewer.md` inline, run both checklists sequentially alongside Dimensions 3–5, and lead the report with:
`⚠️ DEGRADED: single-context (<reason>)`

## Diagnostic Scan (5 Dimensions, Score 0–4 Each)

### 1. Security & Authz
*(Delegated to `platypus-security-reviewer` when subagents are available.)*

**Check for**:
- **BOLA / IDOR & Tenant Isolation:** Resource lookups or mutations missing caller ownership or `tenant_id` scoping (`mass-assignment-unguarded`).
- **Authn & Token Hygiene:** Unverified `jwt.decode()` (`jwt-unverified-decode`), weak password hashing, missing cookie flags (`HttpOnly`/`Secure`/`SameSite`), or missing role checks on admin/internal routes.
- **Injection & SSRF:** String-interpolated SQL/commands (`raw-sql-interpolation`), unsafe deserialization, path traversal, unvalidated outbound URLs, or disabled TLS (`tls-verify-disabled`).
- **Exposure & Secrets:** Permissive CORS with credentials (`permissive-cors-credentials`), unthrottled public/auth routes (`missing-rate-limit-public`), exposed stack traces (`exposed-stack-trace`), or hardcoded secrets (`hardcoded-secret`).

**Score 0–4**: `0`=Critical exploitable flaw (injection/auth bypass/secret leak), `1`=Major authz or validation gaps, `2`=Partial controls with clear vulnerabilities, `3`=Solid security posture with minor hardening gaps, `4`=Verified defense-in-depth across boundaries.

### 2. Data & Migrations
*(Delegated to `platypus-data-reviewer` when subagents are available.)*

**Check for**:
- **Schema Integrity:** `FLOAT`/`REAL` used for money (`float-monetary-column`), naive `TIMESTAMP` without TZ, missing `NOT NULL`/`CHECK`/`UNIQUE`/`FK` constraints, or unindexed foreign keys (`unindexed-foreign-key`).
- **Query Safety & Scale:** N+1 queries inside loops (`query-in-loop`), unbounded `SELECT`s (`unbounded-select`), or deep `OFFSET` pagination on large tables.
- **Migration Safety:** Destructive DDL without expand/contract (`unsafe-destructive-migration`), non-concurrent index builds on live tables, missing `lock_timeout`, or missing down steps.
- **Transaction Boundaries:** External network I/O held inside open DB transactions (`transaction-external-io`) or unguarded concurrent balance/inventory updates.

**Score 0–4**: `0`=Data-loss or outage risk (destructive migration, float money, tx external I/O), `1`=Major N+1/indexing/lock hazards, `2`=Partial constraints or missing indexes, `3`=Sound schema and queries with minor tuning items, `4`=Lock-safe reversible migrations, indexed predicates, and clean tx scopes.

### 3. Resilience & Concurrency

**Check for**:
- **Timeouts & Retries:** Outbound HTTP/RPC/DB/cache calls missing explicit connect/read timeouts (`missing-outbound-timeout`), or unbounded retries without exponential backoff, jitter, or circuit breakers (`unbounded-retry-loop`).
- **Async & Event Loop Safety:** Synchronous/blocking file, crypto, or CPU calls on async request threads (`blocking-io-in-async`), unhandled rejections, or swallowed errors (`swallowed-error`).
- **Idempotency & Shutdown:** Webhook or payment handlers lacking signature verification and idempotency deduplication (`non-idempotent-webhook-handler`), or servers/workers missing `SIGTERM` graceful drain (`missing-graceful-shutdown`).

**Score 0–4**: `0`=Unbounded hangs, swallowed failures, or duplicate-charge hazards, `1`=Missing timeouts or shutdown handling on critical paths, `2`=Basic timeouts present but weak retry/idempotency/lock guards, `3`=Resilient critical paths with minor gaps, `4`=Bounded timeouts, jittered retries, idempotency, and clean shutdown verified.

### 4. API & Event Contracts

**Check for**:
- **Edge Validation & Envelopes:** Unvalidated request bodies, inconsistent error payloads (`inconsistent-error-envelope`, prefer RFC 9457), wrong HTTP status codes, or leaked ORM entities (`orm-entity-direct-return`).
- **Pagination & Bounds:** Unpaginated collection endpoints (`unpaginated-collection-endpoint`), missing max `limit` enforcement, or unbounded payload sizes.
- **Contract Parity & Versioning:** Drift between OpenAPI/GraphQL/Protobuf/AsyncAPI specs and implemented handlers, or breaking schema changes without versioning/deprecation headers.

**Score 0–4**: `0`=Leaked ORM models, unvalidated inputs, or broken contracts, `1`=Inconsistent errors/statuses and unpaginated lists, `2`=Mostly consistent contracts with validation or spec drift, `3`=Clean DTOs and envelopes with minor parity gaps, `4`=Strict edge schemas, RFC 9457 errors, bounded pagination, and verified spec parity.

### 5. Observability & Static Integrity

Run the deterministic detector and synthesize all findings across the 6 scopes (`security`, `resilience`, `data`, `api`, `observability`, `architecture`):
```bash
workspace/custom-skills/platypus/scripts/platypus detect --json <target>
```
**Check for**:
- **Telemetry & Redaction:** Unstructured `console.log`/`print` (`unstructured-console-log`), logged secrets/tokens/PII (`logged-sensitive-field`), missing correlation/trace ID propagation, or missing `/healthz` + `/readyz` probes (`missing-health-probe`).
- **Architecture & Detector Findings:** `layer-boundary-violation`, `god-service-file`, `circular-module-import`, `architecture-token-drift`, plus any false positives vs. verified detector hits.

**Score 0–4**: `0`=Blind handlers, logged secrets, or systemic architectural drift, `1`=Ad-hoc logs and multiple verified detector failures, `2`=Structured logging started but missing probes/tracing or boundary drift, `3`=Good telemetry and few isolated static findings, `4`=Full OTel/structured logging, PII redaction, probes, and clean boundary compliance.

## Generate Report

### Audit Health Score

| # | Dimension | Score | Key Finding |
|---|---|---|---|
| 1 | Security & Authz | ? | [most critical finding or "--"] |
| 2 | Data & Migrations | ? | |
| 3 | Resilience & Concurrency | ? | |
| 4 | API & Event Contracts | ? | |
| 5 | Observability & Static Integrity | ? | |
| **Total** | | **??/20** | **[Rating band]** |

**Rating bands**: 18–20 Excellent (minor polish), 14–17 Good (address weak dimensions), 10–13 Acceptable (significant work needed), 6–9 Poor (major overhaul), 0–5 Critical (fundamental blockers).

### Provenance & Integrity Verdict
Lead with `Method: parallel-specialists (security: <id> · data: <id>)` or `⚠️ DEGRADED: single-context (<reason>)`, followed by a crisp pass/fail verdict on architectural & contract integrity citing verified `platypus detect` counts and specialist findings.

### Executive Summary
- Audit Health Score (`??/20` and rating band)
- Finding counts by severity (`P0`, `P1`, `P2`, `P3`)
- Top 3–5 urgent risks and immediate next steps

### Detailed Findings by Severity
Tag every finding **P0–P3** (`P0` Blocking/security/data-loss, `P1` Major pre-release blocker, `P2` Minor, `P3` Polish):
- **[P?] Issue name**
- **Location**: `file:line`
- **Category**: Security & Authz / Data & Migrations / Resilience & Concurrency / API & Event Contracts / Observability & Static Integrity
- **Impact**: Concrete exploit, data-corruption, or outage consequence
- **Standard / Rule**: OWASP API Top 10, RFC 9457, or `platypus detect` rule ID
- **Recommendation**: Exact minimal fix
- **Suggested command**: From `/platypus adapt, /platypus animate, /platypus audit, /platypus bolder, /platypus clarify, /platypus colorize, /platypus critique, /platypus delight, /platypus distill, /platypus document, /platypus harden, /platypus layout, /platypus onboard, /platypus optimize, /platypus overdrive, /platypus polish, /platypus quieter, /platypus shape, /platypus typeset`

### Patterns, Positive Findings & Recommended Actions
- Summarize systemic cross-file patterns and 2–3 verified strengths.
- List recommended commands in priority order (`P0` first), ending with `/platypus polish` if any code fixes are needed. Only use commands from `/platypus adapt, /platypus animate, /platypus audit, /platypus bolder, /platypus clarify, /platypus colorize, /platypus critique, /platypus delight, /platypus distill, /platypus document, /platypus harden, /platypus layout, /platypus onboard, /platypus optimize, /platypus overdrive, /platypus polish, /platypus quieter, /platypus shape, /platypus typeset`.

## Save the Report

After delivering the full report in chat, write the report body (from the Audit Health Score table through Recommended Actions) to a temp file, write the JSON metadata below to a second temp file (never put report text inside a shell command or env var), run `audit-storage write`, and delete both temp files:

```json
{"target":"<user phrasing, or .>","title":"<service or project name, or empty>","total_score":<n>,"max_score":20,"p0_count":<n>,"p1_count":<n>,"p2_count":<n>,"p3_count":<n>}
```
```bash
workspace/custom-skills/platypus/scripts/platypus audit-storage write "<resolved target, or . for the whole project>" <temp-file> --meta <meta-file>
```
Mention the saved path in one line (skip silently if `REPORTS OFF:` is returned).
