# Extract Flow

Consolidate duplicated backend logic (validation schemas, authn/authz guards, tenant scoping, error mappers, repository patterns, pagination, and outbound client factories) into shared modules without inventing premature abstractions.

## Step 1: Discover Existing Primitives

Inspect `ARCHITECTURE.md` (especially `layers.order`, `Containers & Module Boundaries`, and `Architectural Do's and Don'ts`) and shared directories (`src/shared/`, `src/common/`, `src/middleware/`, `pkg/`, `lib/`). Match the codebase's existing layout and naming conventions.

If no shared module exists yet and the right location is ambiguous across packages or workspaces, do not guess. Ask with Codex's structured user-input/question tool when available, or directly in chat if it is not, and wait for the answer before continuing. Confirm the target package or module boundary first.

## Step 2: Identify Consolidation Candidates (Rule of Three)

Scan the target area for patterns repeated **3+ times with the same intent**:
- **Input Validation & DTOs:** Duplicated Zod/Joi/Pydantic schemas, pagination/cursor parsers, or ID validators across routes.
- **Authn, Authz & Tenant Guards:** Repeated JWT/session checks, role assertions, or `WHERE tenant_id = ?` ownership predicates.
- **Error Mapping:** Inconsistent `try/catch` blocks turning domain/DB errors into ad-hoc HTTP statuses instead of one canonical RFC 9457 problem mapper.
- **Outbound HTTP / RPC Clients:** Scattered `fetch`/`axios`/`httpx` calls duplicating base URLs, auth headers, timeouts, jittered retries, and trace propagation.
- **Data Access & Transactions:** Duplicated unit-of-work wrappers, optimistic lock checks, keyset pagination queries, or outbox insertion helpers.

Do **not** extract code that merely looks similar across distinct bounded contexts whose business rules evolve independently.

## Step 3: Plan Extraction

Keep dependencies aligned with `layers.order` (shared infrastructure utilities stay in infrastructure/shared layers; domain primitives stay framework-free):
- Name the exact module path, public interface/types, and configuration options.
- Verify callers can migrate incrementally without breaking public API contracts or error payloads.

## Step 4: Extract & Enrich

Build the shared primitive cleanly:
- **Fail-closed defaults:** Outbound client factories enforce default timeouts (`resilience.defaultTimeoutMs`) and trace-header propagation; authz guards deny by default.
- **Type safety & tests:** Preserve strict TypeScript/Python types and add focused unit tests covering valid, invalid, and boundary cases.

## Step 5: Migrate & Clean Up

1. Update every identified call site to use the extracted primitive.
2. Delete dead helper copies and unused imports.
3. Run the test suite, typechecker, and `.agents/skills/platypus/scripts/platypus detect --json --changed` (when no hook is active) to confirm behavioral parity.

**Avoid:**
- Extracting one-off logic used in only 1–2 places.
- Coupling unrelated bounded contexts through a "god shared-utils" module.
- Hiding business rules inside generic middleware or repository base classes.
