# Backend Craft Floor

Load this immediately before any implementation edit; build without announcing it. A pinned constraint in `SYSTEM.md`, `ARCHITECTURE.md`, or `.platypus/services/` overrides defaults here except a safety ban. When the Platypus detector hook is active, fix its findings instead of re-auditing them. <!-- rule:skill-craft-floor -->

## Verify

Check these across every handler, service, query, migration, and worker you write or modify:

- **Boundaries & Contracts:** Controllers/handlers parse input, check authz, invoke a domain/application boundary, and map outputs. Validate all external payloads at the edge with strict schemas. Return consistent error envelopes (RFC 9457 `application/problem+json` for REST) and explicit DTOs, never raw ORM entities (`orm-entity-direct-return`, `inconsistent-error-envelope`). <!-- rule:skill-floor-contracts -->
- **Data & Queries:** Parameterize every SQL/NoSQL query (`raw-sql-interpolation`). Bound all list queries with explicit limits and cursor/keyset pagination (`unbounded-select`, `unpaginated-collection-endpoint`). Batch or join related lookups instead of querying inside loops (`query-in-loop`). Store money as integer minor units or `NUMERIC`/`DECIMAL`, never binary float (`float-monetary-column`). <!-- rule:skill-floor-data -->
- **Migrations:** Pair every schema change with a tested rollback or expand/contract path (`unsafe-destructive-migration`). Index every foreign key (`unindexed-foreign-key`). Keep locks short (`CREATE INDEX CONCURRENTLY`, `lock_timeout`, nullable expand before backfill + constraint validation). <!-- rule:skill-floor-migrations -->
- **Resilience & Concurrency:** Set explicit connect and read timeouts on every outbound HTTP, RPC, DB, and cache call (`missing-outbound-timeout`). Bound retries with exponential backoff, jitter, and idempotency (`unbounded-retry-loop`, `non-idempotent-webhook-handler`). Never hold DB transactions open across external network I/O (`transaction-external-io`). Keep async event loops free of blocking sync I/O (`blocking-io-in-async`) and drain in-flight work on `SIGTERM` (`missing-graceful-shutdown`). <!-- rule:skill-floor-resilience -->
- **Security & Authz:** Fail closed on authentication and authorization. Enforce tenant/owner scoping on every data read and mutation (guard against BOLA/IDOR). Explicitly allowlist writable fields (`mass-assignment-unguarded`), verify JWT signatures and claims (`jwt-unverified-decode`), enforce TLS verification (`tls-verify-disabled`), restrict CORS origins (`permissive-cors-credentials`), rate-limit public/auth endpoints (`missing-rate-limit-public`), and keep secrets out of code and tracked files (`hardcoded-secret`). <!-- rule:skill-floor-security -->
- **Observability:** Emit structured JSON logs with request/trace/correlation IDs (`unstructured-console-log`) and redact secrets, tokens, passwords, and PII (`logged-sensitive-field`). Never swallow errors silently (`swallowed-error`) or return stack traces/SQL internals to clients (`exposed-stack-trace`). Expose distinct liveness and dependency-aware readiness probes (`missing-health-probe`). <!-- rule:skill-floor-observability -->
- **Architecture & Verification:** Respect `layers.order` in `ARCHITECTURE.md` (`layer-boundary-violation`, `circular-module-import`, `architecture-token-drift`) and avoid monolith service files (`god-service-file`). Run unit, integration, and error/rollback path tests against the real change; never claim passing checks you did not run. <!-- rule:skill-floor-shipping -->

## Refuse

Reject these default AI backend shortcuts on sight (treat each as a defect to fix immediately):

- String-interpolated SQL, shell commands, or filter expressions (`raw-sql-interpolation`).
- Hardcoded API keys, JWT secrets, default fallback secrets (`secret || "dev-secret"`), or committed `.env` values (`hardcoded-secret`).
- `jwt.decode()` without signature/expiry/issuer verification (`jwt-unverified-decode`), `rejectUnauthorized: false` / `verify=False` (`tls-verify-disabled`), or `origin: "*"` combined with `credentials: true` (`permissive-cors-credentials`).
- Spreading unvalidated `req.body` into `.create()` / `.update()` / SQL inserts (`mass-assignment-unguarded`).
- Returning ORM models directly from routes (exposing password hashes, internal flags, or lazy-load surprises) (`orm-entity-direct-return`).
- Unbounded `findMany()` / `SELECT *` without `LIMIT` or pagination (`unbounded-select`, `unpaginated-collection-endpoint`), or database calls inside `for`/`map`/`await` loops (`query-in-loop`).
- Empty `catch` blocks, `except: pass`, or `.catch(() => {})` (`swallowed-error`), and returning `err.stack` or raw DB errors in HTTP responses (`exposed-stack-trace`).
- Outbound `fetch`/`axios`/`requests`/`httpx` calls without explicit timeouts (`missing-outbound-timeout`), or infinite retry loops without jitter/cap (`unbounded-retry-loop`).
- Holding a database transaction open while calling Stripe, email, LLM, or webhook endpoints (`transaction-external-io`).
- Destructive `DROP COLUMN` / `DROP TABLE` / `ALTER TYPE` or `FLOAT` money columns in migrations (`unsafe-destructive-migration`, `float-monetary-column`), or unindexed foreign keys (`unindexed-foreign-key`).
- `console.log` / `print` in production handlers (`unstructured-console-log`) or logging `req.headers.authorization`, passwords, tokens, or raw request bodies (`logged-sensitive-field`).
- Skipping domain layers by importing DB clients/ORM models directly inside HTTP handlers when `ARCHITECTURE.md` defines `layers.order` (`layer-boundary-violation`).

<codex>
- Run `{{scripts_path}}/platypus detect --json --changed` (or on touched files) once edits finish when no automatic hook ran, and fix mechanical findings before returning.
- Never fabricate test results, benchmarks, or schema migrations you did not verify.
</codex>
