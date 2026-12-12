# Distill Architecture

Strip unnecessary backend complexity without sacrificing domain invariants, safety, or external contracts. Remove abstractions that carry no behavioral weight.

## 1. Assess Complexity Sources

Inspect the target service against `SYSTEM.md` and `ARCHITECTURE.md`:
- **Pass-Through Layers:** Controllers -> Services -> Facades -> Repositories -> DAOs where three classes simply forward identical arguments and return identical objects.
- **Redundant Mappers & Boilerplate:** 1:1 DTO classes duplicated across internal layers that never diverge (keep explicit boundary DTOs at external edges; cut pointless internal copies).
- **Premature Distribution:** Split microservices, Kafka topics, or event buses bridging two modules that live in the same deployment, share a database, and have no independent scaling or team boundary.
- **Speculative Abstractions:** Single-implementation `IXyzProviderFactory` interfaces, generic repository base classes that hide SQL power while leaking query quirks, or unused feature flags and configuration knobs.
- **Dead Code & Drift:** Unreachable routes, deprecated v0 handlers past sunset, orphaned background jobs, and unreferenced tables/columns.

If removing an abstraction or endpoint touches an unclear domain boundary or external consumer, do not guess. Ask with Codex's structured user-input/question tool when available, or directly in chat if it is not, and wait for the answer before continuing. Confirm what must stay intact before deleting.

## 2. Plan & Execute Simplification

Simplicity removes indirection between the request and the domain rule:
- **Collapse Empty Layers:** Merge pass-through delegates directly into the owning use-case or repository while preserving `ARCHITECTURE.md`'s true boundary rules (e.g., keeping pure domain invariants separate from DB/HTTP I/O).
- **Inline One-Off Helpers:** Remove single-use wrapper functions and over-parameterized config objects.
- **Consolidate Control Flow:** Flatten deeply nested callbacks/middleware, use early returns for validation/authz failures, and unify duplicate error-handling branches into one boundary mapper.
- **Prune Dead Surfaces:** Delete uncalled routes, unused dependencies, obsolete migration/seed scripts, and dead flags.

**Avoid:**
- Deleting real domain boundaries just to cram SQL inside HTTP handlers (`layer-boundary-violation`).
- Stripping boundary DTO validation, authz checks, timeouts, or idempotency guards in the name of brevity.
- Silently altering public API payloads, status codes, or database invariants.

## 3. Verify & Document

1. Run the full test suite and typechecker after each simplification step.
2. Run `.agents/skills/platypus/scripts/platypus detect --json --changed` (when no hook is active) to confirm no boundary or floor regressions slipped in.
3. Update `ARCHITECTURE.md` (or recommend `$platypus document`) if module boundaries or `layers.order` changed meaningfully.

Hand off to `$platypus polish` for the final pre-ship pass.
