# Clarify Contracts, Errors & Runbooks

Make backend errors, API specifications, domain naming, and operational runbooks clear, consistent, and immediately actionable for integrators and on-call engineers.

## 1. Audit Operational & API Clarity

Read the target endpoints, error mappers, OpenAPI/GraphQL/Protobuf specs, domain types, and operational docs (`README.md`, runbooks). Look for:
- **Opaque Error Responses:** Generic `"Bad Request"` / `"Something went wrong"` messages, raw database constraint names (`violates foreign key constraint "fk_83a"`), or inconsistent JSON shapes (`inconsistent-error-envelope`).
- **Missing Recovery Guidance:** Validation and conflict errors that fail to identify the offending field, allowed range/enum, or safe next action.
- **Spec Ambiguity:** Endpoints missing descriptions, error status examples (`400`, `401`, `403`, `404`, `409`, `422`, `429`), pagination limits, idempotency semantics, or auth scope requirements.
- **Ubiquitous Naming Drift:** One concept called `account`, `org`, `tenant`, and `workspace` across different endpoints, tables, and events.
- **Missing or Stale Runbooks:** Alerts, DLQs, or migration steps without owner, symptom, triage commands, or rollback procedure.

Ask before altering domain terminology or external error codes that existing clients parse.

## 2. Rewrite by Artifact

### Actionable RFC 9457 Error Messages
Every client-facing error should answer (1) what failed, (2) which field or constraint triggered it, and (3) how to fix or retry, without leaking stack traces or internals (`exposed-stack-trace`):
- Use stable machine-readable `code` strings (`IDEMPOTENCY_KEY_REUSED`, `VALIDATION_FAILED`, `QUOTA_EXCEEDED`), exact HTTP statuses, and `request_id` / `trace_id` correlation.
- Distinguish `401 Unauthorized` (missing/expired credentials), `403 Forbidden` (authenticated caller lacks role/tenant access), `409 Conflict` (state/version mismatch), and `422 Unprocessable Entity` (semantic validation error).

### API Spec & Contract Documentation
- Write concise, concrete OpenAPI/SDL/Proto descriptions stating side effects, idempotency guarantees, rate limits, pagination defaults/maxes, and realistic request/response examples.
- Align schema field names and descriptions with the codebase's ubiquitous domain language.

### Incident Runbooks & Ops Docs
For critical services, workers, or alerts, keep runbooks short and executable:
- **Trigger & Impact:** Which SLO/metric fires and what user capability degrades.
- **Immediate Triage:** Exact read-only queries, log filters (`trace_id`, `service`, `error.code`), and queue/DLQ inspection commands.
- **Safe Mitigation & Rollback:** Feature-flag disable, worker scaling, DLQ replay, or migration rollback steps.

## 3. Verify

Confirm error-message tests, OpenAPI/spec linters, and contract parity still pass, then hand off to `{{command_prefix}}platypus polish` for the final check.
