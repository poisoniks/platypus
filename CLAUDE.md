# Project Instructions for Claude

## Architecture

There is **one** user-invocable skill, `platypus`, with **15 commands** (plus 4 maintenance utilities: `doctor`, `foundations`, `hooks`, `pin`) underneath it. Users type `/platypus polish`, `/platypus audit`, `/platypus shape`, etc. The skill is defined in `skill/`:

- `SKILL.src.md` — frontmatter (with the auto-trigger-optimized description, `claude-code-description`, and `allowed-tools` list), shared backend engineering laws, and the **Commands** router table. Provider `SKILL.md` files are generated from this source.
- `reference/` — one `<command>.md` per command (`init.md`, `document.md`, `shape.md`, `extract.md`, `critique.md`, `audit.md`, `contract.md`, `schema.md`, `orchestrate.md`, `observe.md`, `harden.md`, `optimize.md`, `distill.md`, `clarify.md`, `polish.md`), shared playbooks (`new-work.md`, `craft-floor.md`, `routing.md`), and utility references (`doctor.md`, `foundations.md`, `hooks.md`).
- `agents/` — 4 specialist subagents (`platypus-documenter.md`, `platypus-security-reviewer.md`, `platypus-data-reviewer.md`, `platypus-finish-reviewer.md`), compiled into native subagent files for Claude, Grok, Copilot, Cursor, and Codex, plus generated `reference/degraded/*.md` inline fallbacks.
- `scripts/command-metadata.json` — single source of truth for each command's description, argument hint, and category. Both the build and the engine's `pin` verb read from this.
- `scripts/platypus` (+ `platypus.cmd`, `VERSION`): the launcher every skill verb goes through. See **Engine binary** below.
- `platypus pin` — an engine verb that creates/removes lightweight redirect shims so users can have `/audit` as a standalone shortcut that delegates to `/platypus audit`.

### Engine binary (the runtime behind every verb)

The skill has no runtime of its own. Every command the skill text runs is `{{scripts_path}}/platypus <verb>` (Setup step 1 says `platypus context`; `platypus.cmd` is the Windows twin for shells without `sh`). `skill/scripts/platypus` is a POSIX `sh` launcher: it execs `$PLATYPUS_BIN` if set, else the sibling `scripts/bin/<os>-<arch>/platypus[.exe]` (skipped with a warning when its `engine-probe` version differs from `VERSION`), else `~/.platypus/bin/platypus` (skipped with a warning the same way when it reports a different version), else the version-pinned user cache `~/.platypus/bin/<VERSION>/`, else `platypus` on PATH, and as a last resort downloads the pinned version into that cache. It exports `PLATYPUS_SKILL_DIR` (the skill dir, for `reference/*.md` and `command-metadata.json`) and `PLATYPUS_SELF` (how the binary spells itself in the commands it prints).

The binary is built from **this repo's Cargo workspace** (`Cargo.toml` at the root, `crates/*`; `cargo build --release -p platypus`). Its verbs include `context`, `doctor`, `foundations`, `pin`, `service-brief`, `critique-storage`, `audit-storage`, `architecture-compact`, `architecture-lookup`, `serve-question`, `hook`, `hook-before-edit`, `detect`, `ignores`, `install`, `update`, `link`, `check`, `skills`, `agents`, plus two aliases (`signals` for `context-signals`, `hooks` for `hook-admin`). Its observable behavior is specified in `docs/CLI-CONTRACT.md` and pinned by `tests/oracle/`. **Read `docs/ENGINE.md` before touching `crates/`**: it maps the crates and runtime architecture.

- **Lean workspace crates:** `crates/foundation` (rule registry `ANTIPATTERNS`, scopes, inline-ignore parsing, shared findings), `crates/core` (backend checks across TS/JS, Python, SQL, Prisma, OpenAPI, GraphQL, Dockerfile, `.env*` + `RulePack` trait), `crates/detect` (directory walking, config/ignore resolution, text/JSON/SARIF/GitHub formatters), `crates/context` (`SYSTEM.md` + `ARCHITECTURE.md` parsing, `doctor`, `service-brief`, `critique-storage`, `pin`, `signals`, `serve-question`), `crates/foundations-scan` (backend repo readiness checks), `crates/hook` (`PostToolUse` + `Stop` session engine), `crates/skills` (multi-harness installer/updater), `crates/agents`, `crates/common`, and `crates/cli`.
- **`ENGINE_VERSION`** (repo root) pins the engine release (`engine-v<X>` on `poisoniks/platypus` GitHub Releases, built by `.github/workflows/release-engine.yml` when `bun run release:engine` pushes the tag). The build copies it to `skill/scripts/VERSION`, which the launcher reads to name the download and the cache dir; `cli/bin/cli.js` reads the same version from `package.json`'s `optionalDependencies`. Bumping it is a release-time decision, like the other manifest versions.
- **Binaries are never tracked.** `skill/scripts/bin/` and `**/skills/platypus/scripts/bin/` are gitignored, so the tracked provider dirs and `plugin/` ship launcher-only and users get the binary on first run. `bun run build:release` produces launcher-only zips by default; `PLATYPUS_BUNDLE_ENGINE=1 bun run build:release` fetches every target (`scripts/fetch-engine.mjs --all --lenient`) and stages `bin/<os-arch>/` into the dist skill copies **after** the root harness dirs and `plugin/` were synced, so `dist/universal.zip` is self-contained for offline installs while git stays clean.
- **Tests get a binary** from `PLATYPUS_BIN`, then `skill/scripts/bin/<os>-<arch>/` (`bun run fetch:engine`; `PLATYPUS_BIN=<local build> bun run fetch:engine` copies a local build there), then `target/release/platypus` from a plain `cargo build --release -p platypus`. `tests/lib/engine-bin.mjs` is the one resolver; suites that need the binary skip cleanly without it.
- **The oracle is the behavior gate.** `tests/oracle/` holds reviewed goldens recorded from the `platypus` binary (`record.mjs --bin`); `tests/oracle.test.mjs` replays them in `bun run test`.

**Do not add standalone skills** unless there's a strong reason. The consolidation was deliberate: the `/` menu pollution problem is real and gets worse as users install more plugins.

### Coexistence-Safe Project Artifacts & Service Modes

Platypus is designed to coexist side-by-side with Impeccable in full-stack repositories without filename, config, hook, or schema-stamp collisions:

- **`SYSTEM.md`** (written by `/platypus init`, stamped with `<!-- platypus:system-schema 1 -->`): captures `Topology`, `Stack`, `Consumers & Actors`, `System Purpose & Domain Invariants`, `SLOs & Scale Envelope`, and `Compliance & Data Classification`. Never touches `PRODUCT.md`.
- **`ARCHITECTURE.md` + `.platypus/architecture.json`** (written by `/platypus document`): YAML frontmatter (`topology`, `api`, `data`, `layers.order`, `observability`, `resilience`) plus canonical C4-informed sections. Never touches `DESIGN.md`.
- **`.platypus/services/<slug>.md`**: scoped briefs for a specific bounded context, service, or route group.
- **Service Modes (`transact` | `query` | `stream` | `contract`)**: chosen per service brief or endpoint surface (never globally per repo).

### Artifact staleness and the doctor pass

Platypus tracks three kinds of drift separately:

1. **Tool version drift** (installed skill older than published): emitted by `platypus context` as `UPDATE_AVAILABLE`.
2. **Schema drift** (stale or unstamped `SYSTEM.md`, stale `.platypus/architecture.json`, unknown config settings/rule IDs, stale hook manifests): deterministic; checked by the engine's staleness module.
3. **Truth drift** (code moved on and `ARCHITECTURE.md` no longer matches `layers.order` or referenced paths).

**Two tiers:**

- **Tier 1** runs inside `platypus context` at boot using only files already in memory, bounded stats, and small JSON files. No directory walks, no git, no cross-workspace sweep.
- **Tier 2** is the deep pass behind `platypus doctor`, run on demand.

**Emission discipline.** Tier 1 emits one `CONTEXT_STALE` directive, and `mention`/`route` findings are throttled to once a week per project (cached in `~/.platypus/staleness-check.json`). `auto` findings are never throttled and `doctor --fix` repairs only deterministic `auto` findings. Opt out with `"stalenessCheck": false` or `PLATYPUS_NO_STALENESS_CHECK=1`.

**`doctor` is a utility command, not a design/domain command.** Like `foundations`, `hooks`, and `pin`, it lives outside `PLATYPUS_SUB_COMMANDS`, `command-metadata.json`, `SKILL_CATEGORIES`, and the `pin` verb's valid-command list, and does not count toward the 15 commands.

## Prose: read docs/STYLE.md before writing user-facing copy

Editorial brief is at `docs/STYLE.md`. Read it before editing the READMEs or any user-facing copy.

The build's `validateProse` step (in `scripts/build.js`) scans `README.md` and `README.npm.md` and enforces a denylist: em dashes (`—` and HTML entities), the `--` em-dash substitute, `load-bearing`, `highest-leverage`, `biggest unlock`, `seamless`, `robust`, `delve`, `elevate`, `empower`, `underscore`, `pivotal`, `tapestry`, `data-driven`, `reflex defaults`, `collapses into monoculture`, `in today's`, `gone are the days`, `whether you're`, `let's dive in`, `in summary`, `in conclusion`, `moreover`, `furthermore`. **Do not silently work around the regex.**

**`skill/` is checked too, by `validateSkillProse`**, which scans `skill/**/*.md` and fails the build on em dashes plus phrases with no technical reading (`load-bearing`, `highest-leverage`, `biggest unlock`, `reflex defaults`, `collapses into monoculture`, `data-driven`, `delve`, `tapestry`, `in today's`, `gone are the days`, `let's dive in`, `in summary`, `in conclusion`).

## Build System

The build system compiles the platypus skill from `skill/` to provider-specific formats in `dist/`. The default build is source-first and does not sync tracked root harness folders; the release build performs the tracked distribution sync:

```bash
bun run build            # Build dist/ provider output without syncing root harness dirs
bun run build:release    # Build dist/ provider output, sync root harness dirs + plugin/ + cursor-plugin/
bun run rebuild          # Clean and rebuild without root harness sync
bun run rebuild:release  # Clean and rebuild with root harness sync
bun run fetch:engine     # Download the pinned engine binary for this machine into skill/scripts/bin/
```

The skill's `scripts/` payload is copied verbatim to every provider (`platypus`, `platypus.cmd`, `VERSION`, `command-metadata.json`, `engine-checksums.txt`); nothing under `skill/scripts/bin/` is read as source.

Source files use placeholders that get replaced per-provider:
- `{{model}}` — Model name (Claude, Gemini, GPT, etc.)
- `{{config_file}}` — Config file name (CLAUDE.md, .cursorrules, etc.)
- `{{ask_instruction}}` — How to ask user questions
- `{{command_prefix}}` — `/` or `$` depending on provider
- `{{available_commands}}` — the commands suggested as next steps (from `PLATYPUS_SUB_COMMANDS` in `scripts/lib/utils.js`)
- `{{scripts_path}}` — provider-aware path to the skill's scripts directory
- `{{reference_path}}` — agent bodies only (`skill/agents/*.md`): the skill's `reference/` directory, relative to each emitted copy

### Generated provider output policy

`.claude/skills/`, `.cursor/skills/`, `.agents/skills/`, `plugin/`, `cursor-plugin/`, and the other harness directories are **intentionally committed to the repo** so `npx skills`, marketplaces, and submodule installs work directly. Do not gitignore them.

Normal development PRs should be source-first: edit and stage `crates/`, `skill/`, `scripts/`, `cli/`, and `tests/`. Do not stage regenerated provider permutations unless the task is explicitly a release/generated-output sync or a build-system change. Run `bun run build` after editing `skill/`, transformer code, or counts; use `bun run build:release` only when intentionally refreshing tracked harness outputs.

Local state files inside harness directories (e.g. `.claude/scheduled_tasks.lock`, `.claude/settings.local.json`) ARE gitignored.

### Reviewing a PR

The oracle goldens are marked `-diff` in `.gitattributes`, because each golden's output is one escaped JSON string. Follow **Reviewing a PR** in `AGENTS.md`: exclude `tests/oracle/golden/*` in `gh pr diff`, inspect from a worktree, and decode changed goldens with `jq`.

## Testing

```bash
bun run test                  # Default suite: core + oracle + plugin-e2e
bun run test:core             # Build, transformers, hook manifests, plugin validators, prose & budget gates
bun run test:oracle           # Replay tests/oracle against $PLATYPUS_BIN
bun run test:plugin-e2e       # Install ./plugin into sandboxed Claude Code (skips if claude CLI absent)
bun run test:skill-behavior   # Opt-in: LLM-backed Setup & routing protocol checks
bun run test:skill-activation # Opt-in: LLM-backed skill description trigger eval
```

Unit tests run via `bun test` and `node --test`. Everything that spawns the engine binary (`tests/oracle.test.mjs`) skips cleanly when no binary is found (`bun run fetch:engine` or `PLATYPUS_BIN`). Rust workspace tests live under `crates/` and run via `cargo test --workspace` (or `bun run test:rust-changed`).

For verb-level behavior changes in `crates/`, run focused crate tests and `bun run test:rust-changed`, then `cargo build --release -p platypus` and `PLATYPUS_BIN="$PWD/target/release/platypus" bun run test`. Add or update an oracle case when the CLI contract changes and review goldens by hand.

**Important:** `tests/build.test.js` uses `spyOn(transformers, 'transformCursor')` with the named exports from `scripts/lib/transformers/index.js`. Those named exports (`transformCursor`, `transformClaudeCode`, etc.) are kept specifically for test spying, even though `build.js` itself uses `createTransformer + PROVIDERS` directly. Do not delete them.

### Skill-behavior tests

`tests/skill-behavior/scenarios.test.mjs` is the LLM-backed safety net for edits to `skill/SKILL.src.md` and Setup-adjacent reference files. It inlines `skill/SKILL.src.md` into the system prompt of a real LLM, gives the agent `bash` / `read` / `write` / `list` tools scoped to a temp workspace, and asserts on the tool-call trace.

```bash
bun run test:skill-behavior
PLATYPUS_SKILL_BEHAVIOR_MODELS=gemini-3.7-flash bun run test:skill-behavior
PLATYPUS_SKILL_BEHAVIOR_VERBOSE=1 bun run test:skill-behavior
```

Auth lives in `~/.config/platypus/dev.env` (mode 0600; `PLATYPUS_DEV_KEYS` names another file; real environment variables win). Providers skip cleanly when their key is unset. Baseline and scenario definitions live in `tests/skill-behavior/README.md`.

## CLI

`cli/` is the npm package `@poisoniks/platypus`, a thin shim: `cli/bin/cli.js` locates the engine binary (`PLATYPUS_BIN`, then the `@poisoniks/platypus-cli-<os>-<arch>` optional dependency pinned at `ENGINE_VERSION`, then `~/.platypus/bin/<version>/`, then a checksum-verified download into that cache) and execs it with argv.

## Adding New Commands

All commands live under `/platypus`. To add a new one:

1. Create `skill/reference/<command>.md` with the command's instructions.
2. Add a row to the **Commands** table in `skill/SKILL.src.md`.
3. If other commands should suggest it as a next step, add it to `PLATYPUS_SUB_COMMANDS` in `scripts/lib/utils.js`.
4. Add it to the `pin` verb's valid-command list (`crates/context`) and record the pin/unpin oracle case.
5. Add its metadata (`description` + `argumentHint`) to `skill/scripts/command-metadata.json`, and sync the bundled copy in `crates/context/src/command-metadata.json`.
6. Add its category to `SKILL_CATEGORIES` in `scripts/lib/skill-categories.js`.

`generateCounts` in `scripts/build.js` counts commands from the router table automatically and checks `README.md`, `README.npm.md`, `AGENTS.md`, `.claude-plugin/plugin.json`, and `.claude-plugin/marketplace.json`.

## Adding or modifying anti-pattern detection rules

The rule logic lives in `crates/core`, backed by the registry in `crates/foundation/src/registry.rs`, walked/formatted by `crates/detect`, and invoked on edits by `crates/hook`:

| Where | What it is |
|---|---|
| `docs/CLI-CONTRACT.md` | Observable contract of `platypus detect` and every other verb |
| `crates/foundation/src/registry.rs` | Built-in `ANTIPATTERNS` registry, scopes (`security`, `resilience`, `data`, `api`, `observability`, `architecture`), and `IMMEDIATE_TIER_RULES` |
| `crates/core` | AST/line checks across TS/JS, Python, SQL, Prisma, OpenAPI, GraphQL, Dockerfile, `.env*` |
| `crates/detect` | File walking, config/inline-ignore handling, text/JSON/SARIF/GitHub formatters |
| `tests/fixtures/antipatterns/<rule-id>/` | Fixture files covering flag cases and false-positive guards |
| `tests/oracle/golden/*` | Recorded from the binary with `node tests/oracle/record.mjs --bin detect-`, reviewed by hand |
| `skill/SKILL.src.md` and `skill/reference/*.md` | Updated if the rule introduces new backend guidance |

Rule counts quoted in `README.md` / `README.npm.md` are validated by `generateCounts` against `crates/foundation/src/registry.rs`.
