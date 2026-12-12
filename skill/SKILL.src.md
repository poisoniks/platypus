---
name: platypus
description: "Use when the user wants to design, review, audit, harden, optimize, simplify, or document backend systems, APIs, databases, and distributed workflows: REST/GraphQL/gRPC/webhook contracts, schemas and zero-downtime migrations, authz and tenant isolation, sagas/outbox/queues, observability (logs, traces, SLOs, health probes), resilience, and architectural docs (SYSTEM.md, ARCHITECTURE.md)."
claude-code-description: "Use to design, review, audit, harden, optimize, or document backend services, APIs, schemas, async workflows, and system architecture (SYSTEM.md, ARCHITECTURE.md)."
argument-hint: "[{{command_hint}}] [target]"
user-invocable: true
allowed-tools:
  - Bash(npx @poisoniks/platypus *)
  - Bash({{scripts_path}}/platypus *)
license: Apache 2.0
---

This skill gives you the tools and standards to build backend systems that are sound under real load, failure, and change. Work with production-grade code, explicit domain boundaries, and verifiable invariants.

Core principles:
- Finish the job. No hedging, no shortcuts: contracts, migrations, error paths, and tests ship complete, except credentials or infrastructure choices the user must supply.
- **The brief wins.** Honor pinned constraints in `SYSTEM.md`, `ARCHITECTURE.md`, and `.platypus/services/` briefs even when they conflict with a default heuristic. Redirecting a clear brief toward your preference is failure. <!-- rule:skill-brief-wins -->
- **Refinement preserves; replacement re-architects.** Refinement keeps existing API contracts, schemas, behavior, and everything outside scope. Ask before breaking a public contract or mutating persisted data semantics. Architectural replacement keeps system truth and domain invariants, treating incumbent structure as evidence and anti-reference. <!-- rule:skill-world-change-semantics -->

## Setup

1. Run `<skill-base-dir>/scripts/platypus context` once per session, keeping cwd at the user's project, where `<skill-base-dir>` is the skill folder, not a plugin root (on Windows without `sh`, call `{{scripts_path}}/platypus.cmd`). That base directory resolves every `{{scripts_path}}/platypus <verb>` command in this skill and its references, and `{{scripts_path}}` is the fallback only when the runtime reports no base directory. Pass `--target <path>` for a named source file, service, or route. Follow its directives, read any needed map sections (or query `{{scripts_path}}/platypus architecture-lookup <term>`), and do not rerun it. <!-- rule:skill-setup-context -->
2. Load the request's playbook: its Commands-table reference for an explicit/implied sub-command (ask once if two fit), or `reference/new-work.md` for a new service, bounded context, or architectural replacement. Inspect the target files first. <!-- rule:skill-setup-command-ref --> <!-- rule:skill-setup-read-project -->
3. Read `reference/craft-floor.md` immediately before any implementation edit, including small refinements; skip it for planning-only work. <!-- rule:skill-craft-floor-load -->

**Launcher unavailable:** On the first refusal or failure, do not retry; send a separate message before the next tool call: "Context loading did not run; I'll read the existing project context directly." Read existing `SYSTEM.md` and `ARCHITECTURE.md` directly, follow steps 2 and 3 (reading `reference/craft-floor.md` before any edit), and continue with permitted tools.

## Commands

| Command | Playbook |
|---|---|
| `init` | [Capture SYSTEM.md system truth and invariants](reference/init.md) |
| `document` | [Generate ARCHITECTURE.md and sidecar from code](reference/document.md) |
| `shape` | [Plan service architecture and contracts before code](reference/shape.md) |
| `extract` | [Consolidate duplicated guards, mappers, and shared primitives](reference/extract.md) |
| `critique` | [Architecture and DX review with heuristic score](reference/critique.md) |
| `audit` | [Scored P0-P3 security, data, and technical audit](reference/audit.md) |
| `contract` | [Design or refactor REST, GraphQL, gRPC, or Webhook contracts](reference/contract.md) |
| `schema` | [Design schemas, indexes, and zero-downtime migrations](reference/schema.md) |
| `orchestrate` | [Design sagas, outbox, CQRS, queues, and durable workflows](reference/orchestrate.md) |
| `observe` | [Instrument structured logs, OTel traces, metrics, and probes](reference/observe.md) |
| `harden` | [Production resilience: timeouts, retries, locks, limits, shutdown](reference/harden.md) |
| `optimize` | [Diagnose and fix queries, indexes, pooling, caching, and hot paths](reference/optimize.md) |
| `distill` | [Strip over-engineering, pass-through layers, and dead routes](reference/distill.md) |
| `clarify` | [Improve RFC 9457 errors, spec docs, domain naming, and runbooks](reference/clarify.md) |
| `polish` | [Final pre-ship gate: parity, rollbacks, edge tests, clean scan](reference/polish.md) |

Routing: <!-- rule:skill-routing --> With no argument, read `reference/routing.md` and present its menu (never auto-run). For workflow or command-selection questions, read `reference/routing.md#workflow-questions`. Otherwise treat the request as general work: missing `SYSTEM.md` routes new services and major architectural shifts through `init` then `new-work`, while narrow refinements proceed on incumbent code and offer `init` afterward. Resume after `init` without rerunning `context`.

Utilities: `{{scripts_path}}/platypus pin <pin|unpin> <command>` creates or removes a standalone shortcut (relay stderr on error). For `hooks`, `foundations`, or `doctor` (including questions about stale artifacts), load `reference/<name>.md`. <!-- rule:skill-doctor-route --> Never repair `CONTEXT_STALE` drift as a side effect of normal work (items marked `auto` fix on write). <!-- rule:skill-drift-not-a-side-quest -->
