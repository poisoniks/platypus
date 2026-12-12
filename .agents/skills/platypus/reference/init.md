# Init Flow

`init` captures durable system truth in `SYSTEM.md`. It does not design APIs or write `ARCHITECTURE.md`; [new-work.md](new-work.md) plans new services and contracts, and [document.md](document.md) records incumbent architecture from code.

## Step 1: Load current state

Use the `SYSTEM.md` path resolved by `platypus context`. Update it instead of creating a competing authority. In a monorepo workspace inheriting a root `SYSTEM.md`, confirm shared versus service-specific scope before writing.

- **No `SYSTEM.md`:** explore, interview, and write it.
- **`SYSTEM.md` exists:** ask what system truth changed or is missing; preserve confirmed answers without reopening settled sections.
- **Legacy `SYSTEM.md`:** add missing canonical sections and stamp `<!-- platypus:system-schema 1 -->`; never rewrite confirmed facts from inference alone.
- **Only `ARCHITECTURE.md` exists:** leave it untouched and create `SYSTEM.md`.

Never overwrite an existing `SYSTEM.md` silently or auto-run `document` during `init`. If another command invoked `init`, finish writing `SYSTEM.md` and resume the caller without re-running `platypus context`.

## Step 2: Explore the project

Before asking questions, scan repository manifests and topology signals so the user never repeats obvious facts:
- Runtime & build manifests (`package.json`, `pyproject.toml`, `requirements.txt`, `go.mod`, `Cargo.toml`, `pom.xml`)
- Datastores, schemas, and migrations (`prisma/`, `migrations/`, `alembic/`, `db/`, `docker-compose*`)
- API specs and entrypoints (`openapi.*`, `swagger.*`, `*.proto`, `*.graphql`, `src/`, `app/`, `services/`)
- Deployment and CI (`Dockerfile`, `Containerfile`, `wrangler.toml`, `terraform/`, `.github/workflows/`)
- Existing docs (`README.md`, `ARCHITECTURE.md`, ADRs)

Treat repository evidence as a hypothesis, not user approval. Form a topology hypothesis: `monolith`, `modular-monolith`, `microservices`, `event-driven`, or `serverless`.

## Step 3: Interview for system truth

Ask with Codex's structured user-input/question tool when available, or directly in chat if it is not, and wait for the answer before continuing. Ask only about material gaps the repository and user request do not settle with strong evidence.

Use the structured question tool when available; otherwise ask and wait. Keep rounds to at most three focused questions, and require one real answer or confirmation round before writing a new `SYSTEM.md`.

Whether anyone can answer is a mechanical check: if a question tool is exposed, probe once with the first round before concluding the session is unattended. Only after that probe errors or times out may you infer from the explicit request, labeling every inferred line in `SYSTEM.md` and disclosing the substitution in your first reply.

Focus on the unknowns that shape every downstream backend decision:
1. **Topology & Stack (if greenfield/ambiguous):** Confirm topology (`monolith`, `modular-monolith`, `microservices`, `event-driven`, `serverless`) and primary stack (runtime, framework, primary datastore, broker/queue, deployment target). On greenfield builds without a stack, offer one plain default they can accept or change and record `delegated: <choice and why>` if accepted.
2. **Consumers & Domain Invariants:** Who calls this system (public clients, first-party apps, internal services, partner webhooks, cron/workers), and what invariants must never break (for example, ledger balance, idempotent billing, strict tenant isolation)?
3. **SLOs, Scale & Compliance:** Expected throughput/latency posture, consistency vs. availability priorities, data retention, and compliance or data classification (PII, PCI, HIPAA, GDPR, SOC2, multi-tenancy model).

### What belongs in `SYSTEM.md`
- Topology, runtime/datastore/queue stack, deployment target, and service consumers.
- Core business capabilities, domain invariants, SLO/scale targets, and compliance/tenancy rules.

### What does not belong in `SYSTEM.md`
- Module layouts, `layers.order`, endpoint schemas, SQL DDL, or ADR prose (`ARCHITECTURE.md` and service briefs own those).
- Speculative benchmarks, fake SLAs, or unconfirmed compliance claims.

## Step 4: Write `SYSTEM.md`

Write only confirmed facts and explicitly marked undecided items. Omit irrelevant detail rather than padding with generic prose.

```markdown
# System

<!-- platypus:system-schema 1 -->

## Topology

modular-monolith

## Stack

- **Runtime & Framework:** [e.g., TypeScript / Fastify 5 on Node 22]
- **Primary Datastore:** [e.g., PostgreSQL 16 via Prisma]
- **Broker / Cache:** [e.g., Redis + BullMQ, or none]
- **Deployment Target:** [e.g., AWS ECS Fargate / Docker]

## Consumers & Actors

[Public API integrators, first-party web/mobile clients, internal workers, partner webhooks, or scheduled jobs.]

## System Purpose & Domain Invariants

[Core capabilities and non-negotiable invariants such as double-entry balance, idempotent charges, or tenant isolation.]

## SLOs & Scale Envelope

[Expected RPS/concurrency, p95/p99 latency targets, consistency vs. availability posture, and data retention windows.]

## Compliance & Data Classification

[PII/PCI/HIPAA/GDPR/SOC2 scope, encryption/residency constraints, and multi-tenancy model (e.g., shared schema with tenant_id vs. RLS).]
```

Rules for `SYSTEM.md`:
- `## Topology` MUST be one bare value from `monolith`, `modular-monolith`, `microservices`, `event-driven`, or `serverless`.
- Copy `<!-- platypus:system-schema 1 -->` verbatim under `# System`.
- Write new files at `PROJECT_ROOT/SYSTEM.md` (or update the resolved path).
- Do not modify `PRODUCT.md` or `DESIGN.md` if present in a full-stack repo.

### Completion gate

Verify `SYSTEM.md` exists at the resolved path before returning or resuming `shape` / `new-work`. Interview notes alone never satisfy `init`.

## Step 5: Wrap up or resume

Summarize confirmed and explicitly undecided facts. Tell the user once which Platypus files to commit: `SYSTEM.md`, `ARCHITECTURE.md`, `.platypus/config.json`, `.platypus/architecture.json`, `.platypus/services/`, and `.platypus/critique/ignore.md`. Ephemeral caches (`hook.cache.json`, `hook.pending.json`, `config.local.json`, `questions/`, `history/`, `review/`, critique/audit snapshots) stay untracked.

Recommend the next step from project state:
- Empty or new service: `$platypus shape <service>` or describe the capability to build via [new-work.md](new-work.md).
- Existing backend codebase without `ARCHITECTURE.md`: `$platypus document` to capture C4 boundaries and conventions.
- Existing endpoints/schemas needing review or hardening: `$platypus audit` or `$platypus critique`.

If `init` was invoked by another command, resume it immediately without re-running `platypus context`.
