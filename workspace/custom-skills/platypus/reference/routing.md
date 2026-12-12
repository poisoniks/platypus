# Command Guidance

## Workflow Questions

Give clear read-only advice without executing commands or editing code. Consult the relevant command playbooks for prerequisites and scope. Only execute if the user explicitly asks you to run a workflow.

## No-Argument Routing: The Context-Aware Menu

Read this when the user invokes `/platypus` with no argument. Make the menu context-aware from real project signals rather than printing a static wall of text. **Never auto-run a command; wait for user confirmation.**

Setup has already run `platypus context`. If that reported `NO_SYSTEM_MD`, lead the menu with `/platypus init` (one line explaining why `SYSTEM.md` matters) and list the categories below without silently jumping into `init`.

Otherwise run `workspace/custom-skills/platypus/scripts/platypus signals` once, lead with the **2–3 highest-value next commands** (one concrete reason each from signals), then show the full 15-command menu by category:
- **Plan & Set Up:** `init`, `document`, `shape`, `extract`
- **Evaluate:** `critique`, `audit`
- **Build & Domain:** `contract`, `schema`, `orchestrate`, `observe`
- **Refine & Ship:** `harden`, `optimize`, `distill`, `clarify`, `polish`

Reason over `platypus signals` JSON:
- `setup.hasArchitecture` false while `setup.hasCode` true -> `document` (capture C4 boundaries, API/data conventions, and `.platypus/architecture.json`).
- `critique.latest` is `null` on an implemented service -> `critique <target>` (baseline architecture & DX score).
- `critique.latest` has a low `score` or non-zero `p0` / `p1` -> `polish <target>` (clears the inherited critique backlog).
- `git.changedFiles` points at specific services, routes, or migrations -> scope `audit`, `polish`, or `harden` directly to those paths.

If `scan.targets` is non-empty, run `workspace/custom-skills/platypus/scripts/platypus detect --json <scan.targets joined by spaces>` once (`scan.via` shows `git-changes`, `source-dir`, or `root`). Fold findings into your 2–3 recommendations by scope:
- `security` hits (`raw-sql-interpolation`, `hardcoded-secret`, `jwt-unverified-decode`, `permissive-cors-credentials`) -> `audit` or `harden`
- `data` hits (`query-in-loop`, `unbounded-select`, `unsafe-destructive-migration`, `unindexed-foreign-key`, `float-monetary-column`) -> `schema` or `optimize`
- `resilience` hits (`missing-outbound-timeout`, `unbounded-retry-loop`, `swallowed-error`, `non-idempotent-webhook-handler`) -> `harden` or `orchestrate`
- `api` hits (`orm-entity-direct-return`, `inconsistent-error-envelope`, `unpaginated-collection-endpoint`, `exposed-stack-trace`) -> `contract` or `clarify`
- `observability` hits (`unstructured-console-log`, `logged-sensitive-field`, `missing-health-probe`) -> `observe`
- `architecture` hits (`layer-boundary-violation`, `god-service-file`, `circular-module-import`, `architecture-token-drift`) -> `critique`, `distill`, or `extract`

If `detect` fails or the tree is huge, skip it and recommend `audit` instead of blocking. Keep the lede to 2–3 pointed picks with exact commands to type.
