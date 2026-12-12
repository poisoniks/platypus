# Final Backend Polish

Polish is pre-ship refinement, never a disguised architectural rewrite. Preserve existing API contracts, schemas, domain boundaries, and everything outside scope. If the core boundary or data model itself is wrong, stop and recommend `/platypus shape` or `/platypus critique` instead.

A clean `platypus detect` pass is necessary but not sufficient. Inspect handlers, queries, migrations, error paths, and tests end-to-end.

## 1. Establish Ground Truth

Read `SYSTEM.md`, `ARCHITECTURE.md` (or query `workspace/custom-skills/platypus/scripts/platypus architecture-lookup <term>`), any relevant `.platypus/services/` brief, and neighboring endpoints/workers. Classify every discrepancy before editing:
- **Convention drift:** An endpoint, query, or logger diverges from `ARCHITECTURE.md` frontmatter or sibling modules.
- **One-off duplication:** Custom validation, authz, or error formatting duplicates a shared helper (`extract`).
- **Contract/spec mismatch:** Code, validation schema, HTTP status codes, and OpenAPI/SDL/Proto docs disagree.
- **Local defect:** Missing boundary check, edge case, rollback test, or cleanup item.

## 2. Check Prior Critique Backlog

If a prior critique exists, load its latest snapshot:
```bash
workspace/custom-skills/platypus/scripts/platypus critique-storage latest "<resolved target>" --json
```
Exit `0` returns the latest snapshot `body` and exact `snapshot_file` identity. Retain `snapshot_file` until Step 5. For local files, the helper compares the file's exact current content fingerprint against the critique snapshot (unchanged staged/unstaged/untracked content stays current; any byte change closes the old backlog and exits `2`). When current, incorporate its `P0`/`P1` findings and name the snapshot read. Perform an independent check either way.

## 3. Triage Order

Fix defects in strict priority order:
1. **Correctness, Security & Data Integrity:** Authz/tenant isolation gaps, SQL injection, transaction/rollback bugs, race conditions, double-writes, or data-loss risks.
2. **Contract & Error Parity:** Validation edge cases, HTTP status accuracy (`400`/`401`/`403`/`404`/`409`/`422`/`429`), RFC 9457 error shapes, pagination bounds/cursors, headers (`Location`, `Retry-After`, `Idempotency-Key`), and OpenAPI/SDL/Proto parity.
3. **Resilience & Observability:** Outbound timeouts, retry bounds, idempotent webhook/consumer handling, structured JSON logs with PII redacted, trace propagation, and health/shutdown hooks.
4. **Architecture & Boundary Consistency:** Layer violations (`layers.order`), leaked ORM entities, and shared-primitive alignment.
5. **Code & Test Hygiene:** Dead routes/imports, debug `console.log`/`print`, missing edge/rollback tests, and formatting/lint issues.

## 4. Verify & Finish

Walk the complete execution path and run real verification commands (never claim checks you did not run):
- **Tests:** Unit, integration, authz/cross-tenant rejection, validation errors, idempotency replay, and transaction rollback / migration down-step checks.
- **Static & Type Checks:** Typechecker, linter, and `workspace/custom-skills/platypus/scripts/platypus detect --json --changed` (only when `platypus context` reported `MANUAL_DETECTOR_REQUIRED`; do not duplicate an active hook pass).
- **Source Diff Review:** Inspect `git diff` for accidental edits, orphaned files, stray debug output, or unrequested schema/contract changes.

When this pass resolves every Priority Issue inherited from a current critique snapshot, close that snapshot:
```bash
workspace/custom-skills/platypus/scripts/platypus critique-storage close "<resolved target>" "<snapshot_file returned by latest>"
```
Only close when a snapshot was read, `snapshot_file` was retained, and all its Priority Issues are cleared (never close if a newer critique landed meanwhile or Priority Issues remain open).
