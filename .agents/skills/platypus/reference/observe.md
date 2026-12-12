# Observability & Operations

Instrument backend services with structured logs, distributed traces, RED/USE metrics, SLO burn alerts, and health probes so production incidents are diagnosable in seconds.

Read `ARCHITECTURE.md` (`observability.logging`, `observability.tracing`) and `SYSTEM.md` (`SLOs & Scale Envelope`) before adding or refactoring telemetry.

## 1. Structured JSON Logging & PII Redaction

Replace ad-hoc `console.log` / `print` calls (`unstructured-console-log`) with the project's structured JSON logger (e.g., `pino`, `winston`, `structlog`, `slog`, `tracing`):
- Emit canonical fields on every log line: `timestamp` (ISO-8601 UTC), `level`, `service`, `env`, `msg`, `request_id`, `trace_id`, `span_id`, `duration_ms`, and `error.code` / `error.message` on failures.
- **Strict Redaction (`logged-sensitive-field`):** Configure logger redaction paths (`authorization`, `cookie`, `set-cookie`, `password`, `token`, `secret`, `apiKey`, `ssn`, raw card numbers) and never dump full `req.headers` or raw unredacted request bodies.
- Log meaningful state transitions and boundary failures once at the error boundary (never log-and-rethrow the exact same exception at every stack frame).

## 2. Distributed Tracing (OpenTelemetry)

- Propagate **W3C Trace Context** (`traceparent`, `tracestate`) across every inbound HTTP/gRPC edge, outbound HTTP client, DB driver, and async queue/outbox message (attach `traceparent` to outbox/queue headers).
- Name spans consistently (`HTTP POST /v1/orders`, `db.query orders.insert`, `queue.consume payment.settled`), record `error=true` + exception attributes on failures, and avoid putting high-cardinality IDs in span *names* (keep `order_id`/`tenant_id` as span attributes).
- Use `BatchSpanProcessor` with tail or head sampling (`1%–10%` in high-throughput production, `100%` on errors/slow traces) so tracing overhead stays `< 1%` CPU.

## 3. RED/USE Metrics & Cardinality Discipline

Instrument **RED** metrics for request-driven services and **USE** metrics for workers/pools:
- **Rate, Errors, Duration:** `http_requests_total`, `http_request_duration_seconds` (histogram buckets aligned to SLOs, e.g., `0.05, 0.1, 0.25, 0.5, 1, 2.5, 5`), plus domain job counters (`jobs_processed_total`, `dlq_messages_total`, `outbox_lag_seconds`).
- **Utilization, Saturation, Errors:** DB connection pool active/idle/wait counts, queue depth, worker concurrency saturation.
- **Cardinality Rule:** Never use `user_id`, `order_id`, `request_id`, `email`, or raw unnormalized URL paths as Prometheus metric labels. Normalize routes (`/v1/orders/:id`) and keep label sets small and bounded.

## 4. SLOs, Burn Alerts & Health Probes

- Define availability and latency SLIs from `SYSTEM.md` SLOs and alert on **multi-window SLO error-budget burn rate** (e.g., 2% budget burned in 1h + 5m confirmation for fast-burn pages) rather than noisy single-request spikes.
- Expose two distinct health endpoints (`missing-health-probe`):
  - **`GET /healthz` (Liveness):** Fast, dependency-free check proving the event loop/process is alive and unblocked (`200 OK`). Never query the database or external APIs here (a DB blip must not trigger an orchestrator restart loop).
  - **`GET /readyz` (Readiness):** Bounded-timeout check (e.g., `1s`–`2s`) verifying critical dependencies (primary DB `SELECT 1`, Redis ping, migration state) and returning `503 Service Unavailable` during startup or `SIGTERM` graceful drain.
