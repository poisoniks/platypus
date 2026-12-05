# Platypus Refactoring Specification

**Status:** Approved Baseline  
**Repository:** `poisoniks/platypus` (forked from `pbakaus/impeccable`)  
**Goal:** Repurpose Impeccable from Frontend UI/UX Design into **Platypus**: a cross-harness Backend Architecture, API, Data, and Systems Engineering skill suite, static anti-pattern detector, and CLI, while preserving the build, runtime, hook, and multi-harness distribution architecture.

---

## 1. Vision & Architectural Invariants

When AI coding agents build frontend interfaces without guidance, they default to visual slop (purple gradients, nested cards, `Inter` everywhere). When they build **backend systems** without guidance, they default to **backend slop**:

- Leaky domain boundaries and ORM entities returned directly over HTTP
- Unbounded `SELECT` queries, N+1 loops, and missing pagination
- Outbound HTTP/RPC calls with no timeouts, retry budgets, or idempotency keys
- Inconsistent error payloads, swallowed exceptions, and leaked stack traces
- Raw SQL string interpolation, permissive CORS, and hardcoded secrets
- Destructive database migrations (`DROP COLUMN`, unindexed foreign keys, non-reversible steps)
- Unobservable handlers using `console.log` / `print` instead of structured logs and traces

**Platypus** eliminates backend slop and guides agents through principled backend design, review, hardening, and verification.

### Core Architectural Invariants

1. **Zero-Conflict Coexistence with Impeccable**: Platypus and Impeccable must be able to live side-by-side in the same full-stack repository without filename, config, hook, or schema-stamp collisions. Platypus uses **`SYSTEM.md`** (with `<!-- platypus:system-schema 1 -->`), **`ARCHITECTURE.md`**, and **`.platypus/`**, never touching `PRODUCT.md`, `DESIGN.md`, or `.impeccable/`.
2. **One Consolidated Skill (`/platypus`)**: A single user-invocable skill defined in `skill/SKILL.src.md` with sub-command playbooks in `skill/reference/*.md`, avoiding `/` slash-menu pollution across 20+ coding harnesses.
3. **Source-First Multi-Harness Build**: `scripts/build.js` compiles `skill/` into provider-specific distributions under `dist/` (`bun run build`) and syncs tracked root harness folders (`.claude/`, `.cursor/`, `.agents/`, `.gemini/`, `.github/`, `.grok/`, `.kiro/`, `.opencode/`, `.pi/`, `.omp/`, `.qoder/`, `.rovodev/`, `.trae*/`, `.vibe/`, `.veto/`, `.dsh/`, `.devin/`, `.hermes/`, `plugin/`, `cursor-plugin/`) only on release builds (`bun run build:release`).
4. **Zero-Node-at-Runtime Static Rust Engine**: A single native binary (`platypus`) compiled from the Cargo workspace (`Cargo.toml`), invoked via `{{scripts_path}}/platypus <verb>` (`platypus` POSIX launcher + `platypus.cmd` Windows twin) and distributed via GitHub Releases (`engine-v<X>`) + scoped npm shim (`npx @poisoniks/platypus ...`) with SHA-256 verification against `engine-checksums.txt`.
5. **Two-Tier Agent Lifecycle Hooks**: `PostToolUse` (immediate, high-signal mechanical defects on file write/edit) + `Stop` (session-wide deep pass across touched backend files), wired into Claude Code, Codex CLI, Cursor, GitHub Copilot, Grok Build, and Hermes Agent without overwriting sibling hooks in shared settings manifests.
6. **Contract & Oracle Verification**: Deterministic CLI contract (`--json`, `--sarif`, `--github`, `--changed`, `--list-rules`, exit codes `0`/`1`/`2`) verified by Rust unit tests and golden oracle tests in `tests/oracle/`.

```mermaid
flowchart LR
  subgraph Source["Source of Truth (Platypus Repo)"]
    SkillSrc["skill/SKILL.src.md + reference/*.md + agents/*.md"]
    AgentsImport["Distilled BE Skills (wshobson/agents - MIT)"]
    RustWorkspace["Cargo Workspace (crates/*)"]
  end

  AgentsImport -->|"Adapted + Attributed in NOTICE.md"| SkillSrc

  subgraph Build["Build & Release Pipeline"]
    BunBuild["scripts/build.js (bun run build / build:release)"]
    CargoBuild["cargo build --release -p platypus"]
  end

  SkillSrc --> BunBuild
  RustWorkspace --> CargoBuild

  subgraph Dist["Distribution Targets"]
    Harnesses["20+ Tracked Harness Trees (.claude, .cursor, .agents, plugin/...)"]
    NpmCli["@poisoniks/platypus + @poisoniks/platypus-cli-<os>-<arch>"]
    GHRelease["GitHub Releases (universal.zip + engine-v* binaries)"]
  end

  BunBuild --> Harnesses
  BunBuild --> GHRelease
  CargoBuild --> NpmCli
  CargoBuild --> GHRelease
```

---

## 2. Licensing & Legal Compliance

Platypus combines code and build infrastructure from **Impeccable** (Apache-2.0) with adapted backend skill/agent content from **wshobson/agents** (MIT). MIT is permissively compatible with Apache-2.0, allowing the combined repository to remain licensed under **Apache License 2.0** provided attribution obligations are met.

### Apache-2.0 + MIT Compliance Checklist

1. **Keep Root `LICENSE` as Apache-2.0**: Retain the full Apache License 2.0 text in `LICENSE`. Preserve `Copyright 2025 Paul Bakaus` for upstream-derived infrastructure and add `Copyright 2026 Platypus Contributors` for modifications and new work.
2. **Prominent Modification Notice (Apache-2.0 Section 4b)**: State clearly in `NOTICE.md` (and in headers of heavily modified core files) that Platypus is a modified derivative work forked from `pbakaus/impeccable`, stripped of UI/UX functionality and repurposed for backend engineering.
3. **Trademark Removal (Apache-2.0 Section 6)**: Apache-2.0 grants no rights to the `Impeccable` name, logos, or `impeccable.style` domain. All product-facing references must be renamed to `Platypus`, leaving `Impeccable` mentioned only in factual origin attribution inside `NOTICE.md` (and coexistence test fixtures if needed).
4. **Prune Obsolete Upstream Notices (Apache-2.0 Section 4c/4d)**: Once `extension/` and `skill/reference/{ios,android}.md` are deleted, remove the `ehmo/platform-design-skills` (MIT), `Albert Sans` / `Alumni Sans` (OFL-1.1), and `DuckDuckGo autoconsent` (MPL-2.0) entries from `NOTICE.md`. Deleting `extension/` also removes all MPL-2.0 files from the repository.
5. **Full MIT Notice for `wshobson/agents` Content**: The MIT license requires including **both** the copyright notice (`Copyright (c) 2024 Seth Hobson`) **and the full MIT permission + warranty disclaimer text** when incorporating substantial portions of skills or agents. Include the verbatim MIT license block in `NOTICE.md` alongside the list of source plugins adapted from `wshobson/agents`.
6. **Source Selection Guardrail**: Only import/adapt local MIT-licensed plugins under `plugins/` in `wshobson/agents`. Exclude external marketplace references (`pensyve`, `deja-vu`) and commercial `Verified` waitlist references.

---

## 3. Debranding & UI/FE Strip Inventory

### 3.1 Global Identifier Rename (`impeccable` -> `platypus`)

| Surface | Current (`impeccable`) | Target (`platypus`) |
|---|---|---|
| Skill & Slash Command | `impeccable` (`/impeccable`, `$impeccable`) | `platypus` (`/platypus`, `$platypus`) |
| Skill Launcher Scripts | `skill/scripts/impeccable`, `impeccable.cmd` | `skill/scripts/platypus`, `platypus.cmd` |
| Engine Binary & Handshake | `impeccable` (`impeccable-engine <ver>`) | `platypus` (`platypus-engine <ver>`) |
| Cargo Crates | `impeccable`, `impeccable-*` | `platypus`, `platypus-*` |
| npm CLI & Binary Packages | `impeccable`, `@impeccable/cli-<os>-<arch>` | `@poisoniks/platypus`, `@poisoniks/platypus-cli-<os>-<arch>` (bin: `platypus`) |
| Context Markdown Files | `PRODUCT.md`, `DESIGN.md` | `SYSTEM.md`, `ARCHITECTURE.md` |
| Project Config & State Dir | `.impeccable/` (`config.json`, `design.json`, `surfaces/`) | `.platypus/` (`config.json`, `architecture.json`, `services/`) |
| User Home Cache Dir | `~/.impeccable/` | `~/.platypus/` |
| Environment Variables | `IMPECCABLE_*` (`IMPECCABLE_BIN`, `IMPECCABLE_SKILL_DIR`, ...) | `PLATYPUS_*` (`PLATYPUS_BIN`, `PLATYPUS_SKILL_DIR`, ...) |
| Inline Ignore Directives | `impeccable-disable`, `-line`, `-next-line` | `platypus-disable`, `-line`, `-next-line` |
| Artifact Schema Stamp | `<!-- impeccable:product-schema 1 -->` | `<!-- platypus:system-schema 1 -->` |
| Subagent Filenames | `skill/agents/impeccable-*.md` | `skill/agents/platypus-*.md` |
| Hook Manifests & Plugins | `.github/hooks/impeccable.json`, `.grok/hooks/impeccable.json`, `impeccable-design-hook` | `.github/hooks/platypus.json`, `.grok/hooks/platypus.json`, `platypus-arch-hook` |

### 3.2 Subsystem Disposition Matrix (Delete vs. Keep vs. Repurpose)

| Path / Crate | Action | Rationale |
|---|---|---|
| `extension/` + `scripts/build-extension.js` + icon/promo scripts | **Delete** | Browser extension for DOM visual inspection & Chrome Web Store packaging. |
| `browser-bundle/` + `skill/scripts/live-browser*.js` + `modern-screenshot.umd.js` | **Delete** | In-page DOM overlay and visual HMR variant hot-swapping. |
| `ui/component-review/` + `scripts/build-component-review.mjs` | **Delete** | Visual UI component review gallery. |
| `demos/` + `skill/scripts/data/font-index*` + `scripts/build-font-index.mjs` | **Delete** | Frontend typography index and visual HTML demos. |
| `vscode/` + `scripts/lib/vscode-extension.js` | **Delete** | Dropped from v1 distribution scope (`package:vscode` script removed). |
| `crates/mcp` | **Delete** | Dropped from v1 distribution scope (`mcp` and `agents running` verbs removed). |
| `crates/browser`, `crates/html`, `crates/live`, `crates/shot` | **Delete** | Chrome CDP rendering, static CSS cascade DOM, live visual server, viewport screenshots. |
| `crates/comp`, `crates/comp-verbs` | **Delete** | Mockup PNG raster diffing (`comp-diff`, `comp-spec`, `font-match`, `build-phase`). |
| `crates/bundle`, `crates/wasm` | **Delete** | Browser WASM overlay bundler. |
| `crates/account` | **Delete** | `impeccable.style` OAuth, Pro cloud uploads, `taste`, `world`, `journeys`, and `pristine` hooks. |
| `.github/workflows/sheriff.yml` + `scripts/github/sheriff.mjs` | **Delete** | Upstream `pbakaus` issue-first PR sheriff & `AI_PR_NOTICE.txt` enforcement. |
| `.github/workflows/*.yml` (`namespace-profile-impeccable`) | **Update** | Replace custom `namespace-profile-impeccable` runners with standard GitHub-hosted runners (`ubuntu-latest`, `macos-latest`, `windows-latest`). |
| `scripts/bundle-signing-keys.json` + `cli-pro-release-keys.json` | **Replace / Reset** | Generate fresh Ed25519 keypair for `poisoniks/platypus` or gate signing until release infra is configured. |
| `crates/common`, `crates/skills`, `crates/agents` | **Keep & Rename** | Core IO/HTTP helpers, multi-harness installer/updater (`install`, `update`, `link`, `check`), agent registry. |
| `crates/cli` | **Prune & Repurpose** | Strip `shot`, `measure`, `font_render`, `comp*`, `live*`, `mcp`, `login`/`taste`/`world`; keep `detect`, `ignores`, `context`, `doctor`, `foundations`, `hooks`, `pin`, `signals`, `serve-question`, `skills`. |
| `crates/context` | **Prune & Repurpose** | Strip `palette`, `font_fetch`, `generate_image`, `detect_csp`, `concept_seed`; repurpose for `SYSTEM.md` + `ARCHITECTURE.md` schema/parser, `doctor`, `signals`, `pin`, `service-brief`. |
| `crates/foundation`, `crates/core`, `crates/detect` | **Repurpose** | Keep file walker, `.gitignore`/config/inline-ignore machinery, SARIF/GitHub/JSON formatters, and `RulePack` trait; replace CSS/HTML rules with v1 backend rules. |
| `crates/hook` | **Repurpose** | Keep multi-harness `PostToolUse` + `Stop` protocol and dedup cache; watch v1 backend code, SQL, and API spec files without clobbering existing `impeccable` hook entries. |
| `crates/foundations-scan` | **Repurpose** | Keep repo/security/migration/CI checks (`secrets-out-of-repo`, `reversible-migrations`, `ci-runs-tests`, `dependency-scanning`, `error-tracking`, `no-giant-files`, `infrastructure-as-code`, `https-enforced`); drop UI checks (`app-icons`, `social-previews`, `readable-contrast`, `reduced-motion`); add backend readiness checks. |
| `cursor-plugin/`, `.claude-plugin/` | **Keep & Rename** | Rebrand manifests and Cursor / Claude plugin wrappers to `platypus`. |
| `scripts/build.js` + `scripts/lib/transformers/*` | **Keep & Rename** | Core multi-harness skill & subagent compiler (minus `vscode` staging), token-budget validator, prose linter, and release packager. |

---

## 4. Conceptual Repurposing: Frontend Design -> Backend Design

### 4.1 Project Context Artifacts (Coexistence-Safe)

Platypus uses distinct filenames and state directories so full-stack projects can maintain `PRODUCT.md` + `DESIGN.md` for Impeccable alongside `SYSTEM.md` + `ARCHITECTURE.md` for Platypus:

1. **`SYSTEM.md`** (written by `/platypus init`, schema-stamped with `<!-- platypus:system-schema 1 -->`):
   - **Topology**: `monolith` | `modular-monolith` | `microservices` | `event-driven` | `serverless` (replaces `## Platform: web | ios | android`).
   - **Stack**: Language/runtime, primary framework, primary datastore(s), message broker/queue, deployment target.
   - **Consumers & Actors**: Public API integrators, first-party web/mobile clients, internal services, partner webhooks, scheduled jobs.
   - **System Purpose & Domain Invariants**: Core business capabilities and invariants that must never be violated (for example, double-entry ledger balance, idempotent billing, tenant isolation).
   - **SLOs & Scale Envelope**: Expected RPS/throughput, p95/p99 latency targets, consistency vs. availability posture, retention windows.
   - **Compliance & Data Classification**: PII, PCI, HIPAA, GDPR, SOC2, encryption/residency constraints, multi-tenancy model.
2. **`ARCHITECTURE.md` + `.platypus/architecture.json`** (written by `/platypus document`, replacing `DESIGN.md` + `design.json`):
   - **YAML Frontmatter (Machine-Readable Normative Conventions)** consumed by `platypus context`, `platypus detect`, and `platypus doctor`:
     ```yaml
     ---
     name: Acme Payments API
     topology: modular-monolith
     api:
       style: rest # rest | graphql | grpc | hybrid
       versioning: url-prefix # url-prefix | header | none
       pagination: cursor # cursor | offset | keyset
       errorEnvelope: rfc9457 # rfc9457 | custom | graphql-errors
     data:
       primaryStore: postgresql
       idFormat: uuidv7 # uuidv7 | ulid | uuid | bigint
       migrations: prisma # prisma | drizzle | alembic | golang-migrate | flyway | sql
     layers:
       order: [domain, application, infrastructure, transport]
     observability:
       logging: pino-json
       tracing: opentelemetry
     resilience:
       defaultTimeoutMs: 5000
     ---
     ```
   - **Canonical Markdown Sections** (C4-informed):
     1. `## System Overview` (Architectural North Star & key trade-offs)
     2. `## Containers & Module Boundaries` (C4 Container/Component map + allowed dependency direction)
     3. `## Domain Model & Data Ownership` (Aggregates, schemas, source-of-truth tables, caching tiers)
     4. `## API & Event Contracts` (Sync protocols, error envelope, pagination, async event schemas)
     5. `## Authn, Authz & Tenant Isolation` (JWT/OAuth/mTLS/API keys, RBAC/ABAC/RLS enforcement point)
     6. `## Resilience, Concurrency & Transactions` (Idempotency, sagas/outbox, locking, timeouts, retries, DLQs)
     7. `## Observability & Operations` (Structured log schema, correlation IDs, RED/USE metrics, health probes)
     8. `## Architectural Do's and Don'ts` (Binding project ADRs and anti-references)
3. **`.platypus/services/<slug>.md`** (replaces `.impeccable/surfaces/<slug>.md`):
   - Scoped briefs for a specific bounded context, microservice, or endpoint group, storing its **Mode** and contract decisions.

### 4.2 Service Modes (Replacing Persuade / Operate / Read / Experience)

Chosen per bounded context or endpoint surface (never globally per repo):

| Mode | Primary Goal | Architectural Priorities |
|---|---|---|
| **`transact`** | Mutate domain state safely (orders, billing, auth, writes) | ACID boundaries, idempotency keys, optimistic/pessimistic locking, transactional outbox, strict input validation, audit logging. |
| **`query`** | Serve fast, scalable reads (feeds, search, dashboards, reports) | Read models/projections (CQRS), composite/covering indexes, N+1 prevention, cursor pagination, bounded payloads, cache invalidation. |
| **`stream`** | Process async events, queues, webhooks, durable workflows | At-least-once + idempotent consumers, schema evolution, dead-letter queues, poison-message isolation, backpressure, replay determinism. |
| **`contract`** | Expose durable external/partner/BFF APIs | Strict backward compatibility, explicit versioning/deprecation, rate limiting & quotas, RFC 9457 error clarity, OpenAPI/GraphQL/Protobuf parity. |

### 4.3 Command Suite (`/platypus <command>`)

All 24 frontend commands are replaced by **15 backend commands** (plus 4 maintenance utilities):

| Category | `/platypus` Command | Replaces / Repurposes | Backend Behavior & Playbook Scope |
|---|---|---|---|
| **Plan & Set Up** | `init` | `init` | Discovery interview -> writes `SYSTEM.md` (domain invariants, consumers, topology, stack, SLOs, compliance). |
| | `document` | `document` | Scans codebase -> generates/updates `ARCHITECTURE.md` + `.platypus/architecture.json` (C4 boundaries, contracts, DB conventions). |
| | `shape` | `shape` | Pre-code architecture & contract planning -> produces confirmed service brief (API contract, schema delta, failure modes, ADR). |
| | `extract` | `extract` | Consolidates duplicated validation, authz guards, error mappers, repository patterns, or shared domain primitives into clean modules. |
| **Evaluate** | `critique` | `critique` | Quantitative architectural review (coupling/cohesion, DDD boundary leaks, API ergonomics, data model fitness, operational gaps). |
| | `audit` | `audit` | Scored P0-P3 technical & security audit (OWASP API Top 10, authz bypasses, N+1s, transaction races, migration risks, missing telemetry). |
| **Build & Domain** | `contract` | *(new; replaces UI visualizers)* | Design or refactor REST, GraphQL, gRPC, or Webhook contracts (OpenAPI/SDL/Proto, pagination, versioning, idempotency, error schemas). |
| | `schema` | *(new; replaces `layout`)* | Design or evolve relational/document schemas, indexes, constraints, partitioning, and zero-downtime expand/contract migrations. |
| | `orchestrate` | *(new; replaces `animate`)* | Design async workflows, sagas, CQRS projections, transactional outbox, message consumers, or Temporal durable workflows. |
| | `observe` | *(new; replaces `colorize`)* | Instrument structured logging, correlation/trace propagation (OpenTelemetry), RED/USE metrics, SLO burn alerts, and liveness/readiness probes. |
| **Refine & Ship** | `harden` | `harden` | Production resilience pass: outbound timeouts, jittered retries, circuit breakers, rate limits, concurrency locks, graceful shutdown, DLQs. |
| | `optimize` | `optimize` | Backend performance & cost pass: N+1 elimination, `EXPLAIN` / index tuning, connection pooling, batching, caching, memory/serialization hot paths. |
| | `distill` | `distill` | Strip over-engineering: collapse pass-through layers, premature microservices, redundant DTO mappers, unused abstractions, and dead routes. |
| | `clarify` | `clarify` | Improve DX & operational clarity: actionable RFC 9457 error messages, API spec descriptions, ubiquitous domain naming, and incident runbooks. |
| | `polish` | `polish` | Final pre-ship gate: spec-to-handler parity, HTTP status/header accuracy, transaction rollback coverage, edge-case tests, clean detector scan. |
| **Utilities** *(uncounted)* | `doctor` | `doctor` | Detect & repair schema/truth drift across `SYSTEM.md`, `ARCHITECTURE.md`, `.platypus/config.json`, ignore rules, monorepo workspaces, and hooks. |
| | `foundations` | `foundations` | Incremental repo production-readiness roadmap (`secrets-out-of-repo`, `reversible-migrations`, `health-endpoints`, `structured-logging`, `ci-runs-tests`, etc.). |
| | `hooks` | `hooks` | Manage `PostToolUse` + `Stop` backend detector hooks and `.platypus/config.json` rule/file/value suppressions. |
| | `pin` | `pin` | Create/remove standalone slash shortcuts (for example, `/platypus pin harden` -> `/harden`). |

---

## 5. Integrating `wshobson/agents` Skills & Subagents

To preserve token efficiency (`scripts/token-budget.json`) and the single-skill router architecture, content from `wshobson/agents` (`plugins/`) is **distilled into Platypus's command references, `craft-floor.md`, and specialist subagents**, rather than copied as standalone skills.

### 5.1 Skill-to-Playbook Distillation Map

| Platypus Target File | Source Plugins / Skills in `wshobson/agents` (`plugins/`) |
|---|---|
| `skill/reference/craft-floor.md` *(loaded before BE edits)* | Core non-negotiables synthesized from `backend-development`, `backend-api-security`, `database-design`, `observability-monitoring` |
| `skill/reference/new-work.md` & `shape.md` | `backend-development/commands/feature-development.md`, `backend-development/skills/architecture-patterns`, `c4-architecture` |
| `skill/reference/document.md` | `c4-architecture/commands/c4-architecture.md`, `documentation-generation` |
| `skill/reference/contract.md` | `backend-development/skills/api-design-principles` (`rest-best-practices.md`, `graphql-schema-design.md`), `api-scaffolding`, `api-testing-observability` |
| `skill/reference/schema.md` | `database-design/skills/postgresql-table-design`, `database-migrations/commands/sql-migrations.md` & `migration-observability.md` |
| `skill/reference/orchestrate.md` | `backend-development/skills/{saga-orchestration,cqrs-implementation,event-store-design,projection-patterns,workflow-orchestration-patterns,microservices-patterns,temporal-python-testing}` |
| `skill/reference/observe.md` | `observability-monitoring/skills/{distributed-tracing,prometheus-configuration,slo-implementation}`, `distributed-debugging` |
| `skill/reference/harden.md` | `incident-response/skills/{connectivity-triage,incident-runbook-templates}`, `data-validation-suite`, `backend-api-security`, `deployment-strategies` |
| `skill/reference/audit.md` & `critique.md` | `backend-api-security`, `security-scanning`, `comprehensive-review`, `performance-testing-review` |
| `skill/reference/optimize.md` | `database-cloud-optimization`, `application-performance` |

### 5.2 Specialist Subagents (`skill/agents/`)

Compiled automatically by `scripts/build.js` into Claude `.md`, Grok `.md`, Copilot `.agent.md`, Cursor `.md`, Codex `.toml`, and `reference/degraded/` inline fallbacks:

1. **`platypus-documenter`**: Synthesizes C4 container/component boundaries and updates `ARCHITECTURE.md` + `.platypus/architecture.json` (adapted from `c4-architecture` + `impeccable-documenter`).
2. **`platypus-security-reviewer`**: Read-only security & authz auditor checking endpoints, queries, secrets, and tenant isolation (adapted from `backend-api-security/agents/backend-security-coder.md`).
3. **`platypus-data-reviewer`**: Read-only schema, index, query-plan, and zero-downtime migration reviewer (adapted from `database-design/agents/database-architect.md` & `database-optimizer.md`).
4. **`platypus-finish-reviewer`**: Read-only final gate (`disposition: rebuild | fix | ship`) verifying built backend code against `SYSTEM.md`, `ARCHITECTURE.md`, the service brief, API contracts, and `craft-floor.md` (repurposed from `skill/agents/impeccable-finish-reviewer.md`).

---

## 6. Deterministic Static Detector (`platypus detect` & Hooks)

`platypus detect` retains the exact CLI flags (`--json`, `--sarif`, `--github`, `--changed`, `--list-rules`, `--scope`, `--report-unused-ignores`, `--fix`), exit codes (`0` clean, `1` operational error, `2` findings), `.platypus/config.json` ignore model, and `RulePack` extension trait.

### v1 Target File Ecosystems

For v1, the static scanner and hooks target:
- **Code**: TypeScript / JavaScript (`.ts`, `.mts`, `.cts`, `.js`, `.mjs`, `.cjs`, skipping pure frontend `.tsx`/`.jsx` unless backend route handlers like Next/Remix `route.ts` apply) and Python (`.py`)
- **Data & Schemas**: SQL migrations/queries (`.sql`) and Prisma schemas (`.prisma`)
- **Contracts & Infra**: OpenAPI (`openapi.{yaml,yml,json}`, `swagger.{yaml,yml,json}`), GraphQL (`.graphql`, `.gql`), `Dockerfile` / `Containerfile`, and `.env*` files

### Initial Rule Scopes & Baseline Rules

| Scope (`--scope`) | Immediate Hook Tier (`PostToolUse`) | Deep Session / CLI Tier (`Stop` & `platypus detect`) |
|---|---|---|
| **`security`** | `raw-sql-interpolation`, `hardcoded-secret`, `jwt-unverified-decode`, `tls-verify-disabled` | `permissive-cors-credentials`, `missing-rate-limit-public`, `mass-assignment-unguarded` |
| **`resilience`** | `swallowed-error`, `missing-outbound-timeout`, `unbounded-retry-loop` | `blocking-io-in-async`, `missing-graceful-shutdown`, `non-idempotent-webhook-handler` |
| **`data`** | `unsafe-destructive-migration`, `float-monetary-column` | `query-in-loop` (N+1 tell), `unbounded-select`, `unindexed-foreign-key`, `transaction-external-io` |
| **`api`** | `exposed-stack-trace` | `unpaginated-collection-endpoint`, `inconsistent-error-envelope`, `orm-entity-direct-return` |
| **`observability`** | *(none: avoid noisy edit interruptions)* | `unstructured-console-log`, `logged-sensitive-field`, `missing-health-probe` |
| **`architecture`** | `layer-boundary-violation` *(when `ARCHITECTURE.md` defines `layers.order`)* | `god-service-file`, `circular-module-import`, `architecture-token-drift` |

---

## 7. Phased Refactoring Roadmap

### Phase 1: Legal, Governance & Identity Baseline
- Update `NOTICE.md` with Impeccable Apache-2.0 fork attribution + verbatim `wshobson/agents` MIT license/copyright notice; prune third-party font/consent/HIG notices as their files are removed.
- Delete `.github/workflows/sheriff.yml`, `scripts/github/sheriff.mjs`, and upstream maintainer gates in `AGENTS.md` / `CLAUDE.md`; update `.github/workflows/*.yml` to standard GitHub runners.
- Strip `impeccable.style` endpoints, Pro/account gates, and `pbakaus` signing keys.

### Phase 2: Strip UI/FE, VS Code & MCP Subsystems
- Remove `extension/`, `browser-bundle/`, `ui/`, `demos/`, `vscode/`, font scripts, UI reference files, and visual E2E/framework fixtures.
- Remove dropped crates (`browser`, `html`, `live`, `comp`, `comp-verbs`, `shot`, `bundle`, `wasm`, `account`, `mcp`) from `Cargo.toml` and prune visual/MCP verbs from `crates/cli` and `crates/context`.
- Verify clean compilation of the lean Rust workspace.

### Phase 3: Global Rename (`impeccable` -> `platypus`, `@poisoniks/platypus`)
- Rename Cargo packages (`platypus`, `platypus-*`), launcher scripts (`skill/scripts/platypus`, `platypus.cmd`), `.platypus/` config paths, `PLATYPUS_*` env vars, inline `platypus-disable` markers, scoped npm manifests (`@poisoniks/platypus` + `@poisoniks/platypus-cli-<os>-<arch>`), and provider transformers in `scripts/lib/transformers/`.
- Ensure hook installation merges alongside (rather than replacing) any existing Impeccable hooks in shared harness settings files.
- Verify `cargo build --release -p platypus` and `bun run build` succeed end-to-end.

### Phase 4: Repurpose Context (`SYSTEM.md` + `ARCHITECTURE.md`), Doctor, Foundations & Hooks
- Implement `SYSTEM.md` (`<!-- platypus:system-schema 1 -->`, `topology`, `SLOs`, `compliance`) + `ARCHITECTURE.md` / `.platypus/architecture.json` parser and `platypus doctor` drift checks in `crates/context`.
- Update `crates/foundations-scan` checks for backend production readiness.
- Retarget `crates/hook` file-extension filters to v1 backend code (`.ts`, `.js`, `.py`), SQL/Prisma, OpenAPI/GraphQL, and `Dockerfile`.

### Phase 5: Author Backend Skill Playbooks & Subagents (`skill/`)
- Rewrite `skill/SKILL.src.md`, `craft-floor.md`, `skill/scripts/command-metadata.json`, the 15 command `reference/*.md` playbooks, utility references (`doctor.md`, `foundations.md`, `hooks.md`, `routing.md`), and the 4 `skill/agents/platypus-*.md` subagents using distilled `wshobson/agents` guidance.
- Validate token budgets (`scripts/token-budget.json`) and prose quality (`validateProse` / `validateSkillProse`).

### Phase 6: v1 Backend Static Detector Rules (`crates/foundation`, `crates/core`, `crates/detect`)
- Implement v1 backend anti-pattern rules for TS/JS, Python, SQL/Prisma, OpenAPI/GraphQL, `Dockerfile`, and `.env*` across the 6 scopes (`security`, `resilience`, `data`, `api`, `observability`, `architecture`), starting with fixture-first TDD under `tests/fixtures/antipatterns/`.

### Phase 7: Test Suite, Oracle Goldens & Release Sync
- Replace legacy UI tests and record reviewed `tests/oracle/` goldens against the `platypus` binary (including a coexistence test verifying `SYSTEM.md` + `PRODUCT.md` do not collide).
- Run `cargo test --workspace` and `PLATYPUS_BIN=target/release/platypus bun run test`.
- Run `bun run build:release` once to regenerate all tracked root harness folders (`.claude/`, `.cursor/`, `.agents/`, etc.) and `plugin/`.
