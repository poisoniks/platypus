# Production Hardening

Code that works on happy-path localhost traffic fails under slow networks, duplicate deliveries, burst load, and partial outages. Harden boundaries, concurrency, and failure paths against production realities.

## Assess Hardening Needs

Inspect the target service for:
1. **Outbound Dependencies:** Every HTTP, gRPC, Redis, DB, and third-party SDK call without timeouts, retry limits, or circuit breakers.
2. **Untrusted Inputs & Trust Boundaries:** Missing schema validation, unbounded payloads, mass assignment, SSRF, or weak rate/concurrency limits.
3. **Concurrency & Replay Hazards:** Duplicate webhook deliveries, concurrent balance/inventory writes, non-idempotent retries, and long DB transactions.
4. **Lifecycle & Shutdown:** Missing `SIGTERM`/`SIGINT` drain, leaked pool connections, or unhandled promise/worker exceptions.

## Hardening Dimensions

### Outbound Timeouts, Retries & Circuit Breakers
- **Explicit Timeouts (`missing-outbound-timeout`):** Set connect + read/request timeouts on every `fetch`/`axios`/`httpx`/`requests`/gRPC/SQL client (defaulting to `ARCHITECTURE.md`'s `resilience.defaultTimeoutMs`, e.g., `5000ms`, shorter for cache/health checks).
- **Bounded Jittered Retries (`unbounded-retry-loop`):** Retry only transient errors (`429`, `502`, `503`, `504`, network resets) on **idempotent** operations (`GET` or operations carrying `Idempotency-Key`). Cap attempts (`<= 3`), use exponential backoff with **full jitter**, honor `Retry-After`, and never retry `400`/`401`/`403`/`404`/`422`.
- **Circuit Breakers & Bulkheads:** Trip fast to degraded fallback or `503` when a downstream dependency crosses an error-rate threshold; isolate connection pools per critical dependency so one slow vendor cannot starve the whole API.

### Input Validation, Rate Limits & SSRF
- Validate body, query, path params, and headers at the edge with strict schemas rejecting unknown fields (`mass-assignment-unguarded`), enforcing string length, numeric range, and payload size caps (e.g., `1MB` JSON limit).
- Enforce rate limiting and quotas on public, auth (`/login`, `/reset-password`), and expensive endpoints (`missing-rate-limit-public`), returning `429` with `Retry-After`.
- Guard user-supplied URLs against SSRF: allowlist `https://` schemes, block loopback/private/link-local IPs (`127.0.0.0/8`, `10.0.0.0/8`, `169.254.0.0/16`, `::1`), disable unsafe redirects, and never disable TLS verification (`tls-verify-disabled`).

### Concurrency, Locks & Idempotency
- **Zero External I/O Inside Transactions (`transaction-external-io`):** Commit local state (and any outbox row) before calling external APIs, or use a two-step pending/confirmed state machine.
- **Prevent Race Conditions:** Use atomic conditional updates (`UPDATE accounts SET balance = balance - $1 WHERE id = $2 AND balance >= $1`), optimistic concurrency (`WHERE version = $expected`), or short `SELECT ... FOR UPDATE` row locks.
- **Idempotent Webhooks (`non-idempotent-webhook-handler`):** Verify cryptographic signatures (`HMAC` with constant-time compare + timestamp window), deduplicate by provider event ID in durable storage, and return `200`/`202` on already-processed deliveries.

### Error Containment & Graceful Shutdown
- Never swallow exceptions (`swallowed-error`) or expose stack traces/DB internals (`exposed-stack-trace`). Map expected domain/upstream failures to structured RFC 9457 responses.
- Handle `SIGTERM` and `SIGINT` (`missing-graceful-shutdown`): flip `/readyz` to `503`, stop accepting new HTTP/queue work, wait up to a bounded drain deadline for in-flight requests/jobs, and close DB/Redis/broker connections cleanly.

## Verify Hardening

Add or run automated tests covering:
- Downstream timeout and `503` retry exhaustion (asserting bounded attempts and jitter/backoff behavior).
- Duplicate `Idempotency-Key` / duplicate webhook replay and concurrent mutation race tests.
- Invalid/oversized payloads, unauthorized/cross-tenant access (`401`/`403`), and clean shutdown drain.

Run the test suite and `workspace/custom-skills/platypus/scripts/platypus detect --json --changed` (if no automatic hook ran). When hardening is verified, hand off to `/platypus polish` if a final pre-ship check is needed.
