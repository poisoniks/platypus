Report and repair drift between this project's Platypus artifacts and what the installed version reads: `SYSTEM.md`, `ARCHITECTURE.md` and its `.platypus/architecture.json` sidecar, `.platypus/config.json`, persisted service briefs (`.platypus/services/`), and the architecture hook.

This is maintenance, not design. Do not re-architect anything, do not open files outside what the report names, and do not run another command as a side effect.

## What This Owns, and What It Does Not

Keep three kinds of drift separate:
- **Tool version:** The installed skill is older than the published release. `platypus context` reports that at boot as `UPDATE_AVAILABLE`, and `npx @poisoniks/platypus update` (or the harness plugin manager) updates it.
- **Schema & wiring drift:** An artifact was written by an older schema, uses a retired path, or has stale hook wiring. Mechanical, and `doctor --fix` repairs the `auto` items.
- **Truth drift:** Code or schemas moved on and `SYSTEM.md` or `ARCHITECTURE.md` no longer matches reality. `document` owns `ARCHITECTURE.md`, `init` owns `SYSTEM.md`, and `doctor` reports the exact gap rather than silently rewriting prose.

## Step 1: Run the Pass

```bash
workspace/custom-skills/platypus/scripts/platypus doctor --json
```

Pass `--target <path>` when the user named a workspace, file, or route in a monorepo; otherwise the report describes the repo root.

The JSON output includes `findings` (`id`, `artifact`, `path`, `severity`, `summary`, `fix`), `workspaces` in a monorepo (`systemStatus`, `architectureStatus`, `topology`), and `ruleRegistryAvailable`. If `ruleRegistryAvailable` is `false`, note that ignored rule IDs could not be validated.

An empty `findings` array means everything matches; say so in one line and stop.

## Step 2: Act by Severity

- **`auto`:** No user decision needed. Run `workspace/custom-skills/platypus/scripts/platypus doctor --fix` once (migrates items such as `architecture-sidecar-legacy-path` or `cursor-hook-pre-edit-gate` and stamps missing `system-schema`), then summarize what moved in one line without asking first.
- **`mention`:** Informational or config mismatch (`architecture-frontmatter-invalid`, `architecture-topology-mismatch`, `architecture-layers-missing`, `architecture-md-coverage`, `detector-ignore-rules-unknown`, `detector-ignore-files-missing`, `config-unknown-keys`, `hook-enabled-conflict`, `workspace-context-inherited`). State each in one sentence with its offered fix.
- **`route`:** Needs a specific command (`system-schema-legacy` or `system-schema-outdated` -> `init`; `architecture-md-dead-path` -> `document`; `hook-not-installed` -> `hooks on` or `hooks off`; `service-brief-orphaned` -> review/clean `.platypus/services/`; `config-project-roots-match-nothing` -> update `projectRoots`). Name the command and gap; run it only if the user asks in this turn.

Report all three groups in one pass. Findings are not CLI errors (`doctor` exits `0`).

## Step 3: Do Not Overclaim on Truth Drift

- `architecture-md-dead-path` names files or directories cited in `ARCHITECTURE.md` that no longer exist on disk. `architecture-layers-missing` flags `layers.order` names absent from the repo. `architecture-topology-mismatch` flags disagreement between `SYSTEM.md` and `ARCHITECTURE.md`. Report the exact paths/fields named; let `document` or `init` repair them when the user asks.
- `workspace-context-inherited` is normal inheritance in a monorepo; confirm with the user whether a child service needs its own `SYSTEM.md` / `ARCHITECTURE.md` rather than treating inheritance as an error.

## Step 4: Compact `ARCHITECTURE.md` Only with Consent

On `architecture-md-sprawl`, run `workspace/custom-skills/platypus/scripts/platypus architecture-compact` (with Step 1's `--target`) and show the user the proposed map and byte savings. Pass `--write` only after explicit user consent; the full document moves to `.platypus/architecture-full.md`.

On `architecture-archive-missing`, tell the user `.platypus/architecture-full.md` is missing beside a compacted `ARCHITECTURE.md` and offer `/platypus document` to regenerate it.

## Opting Out of Boot Checks

`platypus context` surfaces a cheap subset of these checks at boot (throttled weekly per project). Set `"stalenessCheck": false` in `.platypus/config.json` or `PLATYPUS_NO_STALENESS_CHECK=1` to silence boot notices while keeping `doctor` available on demand.
