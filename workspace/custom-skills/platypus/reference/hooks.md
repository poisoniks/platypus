# /platypus hooks

Manage the **backend architecture detector hook** for the current project.

The hook runs the Platypus static detector automatically on edits to backend files: TypeScript/JavaScript (`.ts`, `.mts`, `.cts`, `.js`, `.mjs`, `.cjs`, skipping pure UI `.tsx`/`.jsx` except backend route handlers such as `route.ts`), Python (`.py`), SQL (`.sql`), Prisma (`.prisma`), OpenAPI/Swagger (`openapi.{yaml,yml,json}`, `swagger.{yaml,yml,json}`), GraphQL (`.graphql`, `.gql`), `Dockerfile`/`Containerfile`, and `.env*` files.

- **Claude Code, Codex, Cursor, and GitHub Copilot** run a `PostToolUse` hook injecting a concise reminder when mechanical defects or pending issues exist (`hook.quiet: true` silences clean/pending acks).
- **Grok Build** records touched files on `PostToolUse` and surfaces findings on `Stop` (`end_turn` only; `shutdown` is ignored).
- **Hermes Agent** attaches per-edit findings directly in the tool result and triggers the `Stop` deep pass on `pre_verify`.

## Two-Tier Rule Execution

Detector rules run in two tiers (aligned with Spec Section 6):
1. **Immediate (`PostToolUse`):** Unambiguous, high-signal defects worth catching mid-edit (`raw-sql-interpolation`, `hardcoded-secret`, `jwt-unverified-decode`, `tls-verify-disabled`, `swallowed-error`, `missing-outbound-timeout`, `unbounded-retry-loop`, `unsafe-destructive-migration`, `float-monetary-column`, `exposed-stack-trace`, `layer-boundary-violation`).
2. **Session Deep Pass (`Stop` & manual `platypus detect`):** Cross-file, query, API, and observability rules across all backend files touched in the session (`permissive-cors-credentials`, `missing-rate-limit-public`, `mass-assignment-unguarded`, `blocking-io-in-async`, `missing-graceful-shutdown`, `non-idempotent-webhook-handler`, `query-in-loop`, `unbounded-select`, `unindexed-foreign-key`, `transaction-external-io`, `unpaginated-collection-endpoint`, `inconsistent-error-envelope`, `orm-entity-direct-return`, `unstructured-console-log`, `logged-sensitive-field`, `missing-health-probe`, `god-service-file`, `circular-module-import`, `architecture-token-drift`), deduplicated against already-reported per-edit hits.

Set `"perEditRules": "all"` under `hook` in `.platypus/config.json` to run every rule on every edit. Sessions without an active hook receive `MANUAL_DETECTOR_REQUIRED` from `platypus context` asking for one `platypus detect --json --changed` pass after edits finish.

This command manages `.platypus/config.json` (`hook` and `detector` keys) and `.platypus/config.local.json` (gitignored per-dev overrides and `hook.consent`). Env overrides `PLATYPUS_HOOK_DISABLED`, `PLATYPUS_HOOK_QUIET`, and `PLATYPUS_HOOK_LOG` take precedence when set.

Manual `workspace/custom-skills/platypus/scripts/platypus detect` honors `detector.ignoreRules`, `detector.ignoreFiles`, `detector.ignoreValues`, `detector.architecture`, and `detector.extensions`. Pass `--no-config` for a raw scan, or use `workspace/custom-skills/platypus/scripts/platypus ignores ...` for direct CRUD on ignores.

## Supported Harnesses & Coexistence

Installing Platypus hooks **merges alongside** any existing Impeccable or sibling hooks in shared manifests rather than overwriting them:
- **Claude Code:** `.claude/settings.local.json` (project) or `$CLAUDE_CONFIG_DIR/settings.json` (user, default `~/.claude/settings.json`).
- **Codex:** `.codex/hooks.json` (project; requires `/hooks` approval on first run) or `$CODEX_HOME/hooks.json`.
- **Cursor:** `.cursor/hooks.json` (`postToolUse` for `Write`; legacy `preToolUse` gates migrate via `hooks on` or `doctor --fix`).
- **Grok Build:** `.grok/hooks/platypus.json` (requires `/hooks-trust` or `--trust`).
- **GitHub Copilot:** `.github/hooks/platypus.json` (team-shared file on default branch).
- **Antigravity:** `.agents/hooks.json` (project) or `~/.gemini/config/hooks.json` (user).
- **Hermes Agent:** `platypus-arch-hook` plugin under `.hermes/plugins/` (enabled with `hermes plugins enable platypus-arch-hook`).

## Routing

First argument is the action (defaults to `status`):

| Action | What It Does |
|---|---|
| `status` | Print hook state, shared/local config paths, active ignores, env overrides, and per-harness manifest wiring. |
| `on` | Enable `hook.enabled: true` in `.platypus/config.json`, record local consent, and install/repair harness hook manifests. |
| `off` | Set `hook.enabled: false` in `.platypus/config.json`. |
| `ignore-rule <id>` | Append `<id>` to `detector.ignoreRules` across the project. |
| `ignore-file <glob>` | Append `<glob>` to `detector.ignoreFiles`, suppressing all rules for matching files. |
| `ignore-value <id> <value> [--shared\|--local] [--reason "..."]` | Suppress a specific rule/value finding in shared `.platypus/config.json` (default) or `.platypus/config.local.json`. |
| `ignore-value <id> "*" --file <glob>` | Suppress one rule only for matching file(s). Bare `"*"` without `--file` is rejected. |
| `reset` | Remove project hook config, dedup cache, pending queue, and Platypus hook manifest entries (leaving sibling/Impeccable hooks intact). |

## Flow

1. Resolve `<action>` (default `status`) and run:
   ```bash
   workspace/custom-skills/platypus/scripts/platypus hooks <action> [args...]
   ```
2. Print output verbatim.
3. On `off`, add one line: "Done. New edits will not trigger the backend architecture hook in this project until you run `/platypus hooks on`."
4. On `on`, summarize installed/repaired manifests and note any harness reload or trust step (`Codex /hooks`, `Grok /hooks-trust`, `Hermes plugins enable platypus-arch-hook`).

## Triage Findings

- **Real defect:** Fix it at the root cause; never add an ignore to silence a real bug.
- **Confirmed false positive or intentional exception:** Add the narrowest suppression with a concrete `--reason "<who: evidence>"` (`ignore-value` or `--file`-scoped `"*"`). Ask the user before adding project-wide `ignore-rule` or `ignore-file`.
- **Inline comments:** Use `// platypus-disable <rule>: <reason>`, `platypus-disable-line`, or `platypus-disable-next-line` only for standalone exported SQL/specs or intentional fixtures where config ignores cannot travel.

Examples:
```bash
workspace/custom-skills/platypus/scripts/platypus hooks ignore-value unstructured-console-log "*" --file "scripts/cli-*.ts" --reason "CLI script intentionally prints to stdout/stderr"
workspace/custom-skills/platypus/scripts/platypus hooks ignore-file "tests/fixtures/**"
```

## Constraints

- Never hand-edit `.platypus/config.json` or `.platypus/config.local.json` for hook/ignore changes when `platypus hooks` handles them (only `detector.extensions` lacks a dedicated admin subcommand).
- When asked about trust/sandboxing, state accurately that the hook runs the native `platypus` binary unsandboxed with the agent's env and verifies downloads against `workspace/custom-skills/platypus/scripts/engine-checksums.txt`. Never claim it is sandboxed.
