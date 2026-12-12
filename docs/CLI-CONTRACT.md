# Platypus CLI contract

Observable behavior of every `platypus` engine verb: arguments, environment,
stdout and stderr streams, exit codes, and files written. `tests/oracle/` pins
this contract against the compiled `platypus` binary.

---

## Global flags & exit codes

- `platypus --help` / `-h` — prints `ROOT_USAGE` and exits `0`.
- `platypus --version` / `-v` — prints installed skill version (from `PLATYPUS_SKILL_DIR` / project skill) or `<ENGINE_VERSION>+engine` and exits `0`.
- `platypus engine-probe` — prints `platypus-engine <VERSION>\n` and exits `0`. Used by launchers to reject stale binaries.
- `platypus init` — exits `1` with `INIT_MESSAGE` (reminding the user to run `/platypus init` inside their coding agent).

---

## 1. Static detector & foundations (`detect`, `ignores`, `foundations`)

### `platypus detect [options] [target...]`

Also invoked via path shorthand `platypus <path-or-flag>` when the first argument
is not a known verb.

- **Targets**: files or directories (defaults to `.` when omitted), or `--changed` (git modified/untracked files) / `--staged`.
- **Ecosystems**: `.ts`, `.mts`, `.cts`, `.js`, `.mjs`, `.cjs`, `.py`, `.sql`, `.prisma`, `.graphql`, `.gql`, `openapi.{yaml,yml,json}`, `swagger.{yaml,yml,json}`, `Dockerfile` / `Containerfile`, and `.env*` (skipping frontend `.tsx`/`.jsx` unless configured in `.platypus/config.json` `detector.extensions`).
- **Options**:
  - `--json` — emits a JSON array of findings on stdout.
  - `--sarif` — emits a SARIF 2.1.0 log on stdout (`executionSuccessful: true` on clean or findings, `false` on operational error).
  - `--github` — emits `::error` / `::warning` / `::notice` GitHub Actions workflow annotations.
  - `--scope <scopes>` — comma-separated filter across `security`, `resilience`, `data`, `api`, `observability`, `architecture`.
  - `--list-rules` — prints the 30 built-in rules (plus any registered pack rules) and exits `0`.
  - `--report-unused-ignores` — reports stale `platypus-disable` / `-line` / `-next-line` comments and exits `2` if any remain.
  - `--no-advisory` — suppresses `"advisory"` severity findings.
- **Exit codes**: `0` clean (or advisory-only), `1` operational / target error, `2` primary findings present.

### `platypus ignores <subcommand>`

Manages `.platypus/config.json` suppressions (`list`, `add-rule`, `remove-rule`, `add-file`, `remove-file`, `add-value`, `remove-value`).

### `platypus foundations [path]`

Evaluates backend production-readiness items (`secrets-out-of-repo`, `https-enforced`, `certificate-renews`, `health-endpoints`, `structured-logging`, `readme-runs`, `ci-runs-tests`, `real-packages`, `dependency-scanning`, `security-headers`, `email-authentication`, `security-txt`, `error-tracking`, `reversible-migrations`, `no-giant-files`, `current-dependencies`, `infrastructure-as-code`) using `platypus-foundations-scan`. Supports `--json`.

---

## 2. Context, architecture & storage verbs

### `platypus context [--target <path>]`

Reads `SYSTEM.md` (`<!-- platypus:system-schema 1 -->`), `ARCHITECTURE.md`
frontmatter, `.platypus/architecture.json`, `.platypus/services/<slug>.md`, and
`.platypus/config.json` across the target directory, project root, and git repo
root (ignoring Impeccable's `PRODUCT.md` and `DESIGN.md`). Emits boot directives
(`SYSTEM_MISSING`, `ARCHITECTURE_AVAILABLE`, `CONTEXT_STALE`,
`MANUAL_DETECTOR_REQUIRED`, `MONOREPO_TARGET_REQUIRED`, etc.) within the CLI
token budget (`scripts/token-budget.json`).

### `platypus doctor [--fix] [--json]`

Runs Tier 2 schema and truth-drift checks across `SYSTEM.md`, `ARCHITECTURE.md`,
`.platypus/architecture.json`, `.platypus/config.json` (unknown rule IDs/keys),
monorepo boundaries, and installed hook manifests. `--fix` repairs only
deterministic `auto` findings.

### `platypus pin <pin|unpin> <command>`

Creates or removes standalone slash-command redirect shims for any of the 15
commands listed in `command-metadata.json`. Rejects utility verbs (`doctor`,
`foundations`, `hooks`, `pin`).

### `platypus service-brief <read|write|list|path> ...`

Reads, writes, or resolves scoped briefs under `.platypus/services/<slug>.md`
(recording service mode `transact | query | stream | contract` and the
development-only `## Architecture contract`).

### `platypus critique-storage` & `platypus audit-storage`

Persists and queries timestamped report snapshots under `.platypus/critique/`
and `.platypus/audit/` (`write`, `latest`, `trend`, `close`, `ignore`), keyed
by target identity and content fingerprint (`--meta` or stdin/file input).

### `platypus architecture-compact` & `platypus architecture-lookup <term>`

Summarizes or queries `.platypus/architecture.json` (`containers`, `modules`,
`contracts`, `datastores`, `adrs`) and `ARCHITECTURE.md` sections.

### `platypus signals` (`context-signals`)

Scans the project for deterministic backend signals (topology, frameworks,
datastores, queues, observability, auth, migrations) to assist `/platypus init`
and `/platypus document`.

### `platypus serve-question`

Starts or updates a loopback `127.0.0.1` HTTP decision-picker page when a
browser UI is available, or emits the non-browser structured-question fallback in
CI / headless environments.

---

## 3. Lifecycle hooks (`hook`, `hook-before-edit`, `hooks`)

### `platypus hook`

Reads a harness hook JSON event from stdin (`PostToolUse` / `postToolUse` /
`transform_tool_result` or `Stop` / `pre_verify`):
- **Immediate tier (`PostToolUse`)**: scans touched backend files (`.sql`,
  `.prisma`, `.graphql`, `.gql`, `Dockerfile*`, `Containerfile*`,
  `openapi.*`, `swagger.*`, `.env.{example,sample,template}`, plus `.ts`/`.js`/`.py`
  when the project uses Platypus) against `IMMEDIATE_TIER_RULES` (`raw-sql-interpolation`,
  `hardcoded-secret`, `jwt-unverified-decode`, `tls-verify-disabled`,
  `swallowed-error`, `missing-outbound-timeout`, `unbounded-retry-loop`,
  `unsafe-destructive-migration`, `float-monetary-column`, `exposed-stack-trace`,
  `layer-boundary-violation`).
- **Deep session tier (`Stop`)**: scans all session-touched backend files across
  all 30 rules plus cross-file circular-import checks, deduplicated via
  `~/.platypus/hook-claims/` (`stop_key` includes `SYSTEM.md`, `ARCHITECTURE.md`,
  `.platypus/architecture.json`, and `.platypus/config*.json`).

### `platypus hook-before-edit`

Legacy pre-edit gate retained for compatibility with older manifests.

### `platypus hooks` (`hook-admin`) `<on|off|status|reset>`

Installs, toggles, inspects, or removes Platypus hook entries in Claude Code
(`.claude/settings.json`), Cursor (`.cursor/hooks.json`), Codex (`.codex/hooks.json`),
GitHub Copilot (`.github/hooks/platypus.json`), Grok Build (`.grok/hooks/platypus.json`),
and Hermes (`~/.hermes/plugins/platypus-arch-hook/`), **merging alongside** sibling
or existing Impeccable hooks without overwriting them.

---

## 4. Installer & agent management (`install`, `update`, `link`, `check`, `help`, `skills`, `agents`)

- `platypus install` / `update` / `link` / `check` / `help` (also under `platypus skills ...`)
  install, update, symlink, or inspect skill payloads across all 22 supported
  harnesses, verifying Ed25519 signatures on remote `universal.zip` bundles and
  reporting unmanaged `.codex/skills/platypus` copies.
- `platypus agents <capabilities|list|plan|apply|undo|status|recover>` manages
  user-scoped harness integrations via a versioned JSON spec and transactional
  journal under `~/.platypus/agents/`.
