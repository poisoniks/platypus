# Runtime environment the binary reads

One `platypus` binary serves every harness. `crates/context/src/provider.rs`,
`crates/common/src/lib.rs`, and the skill launchers resolve paths, provider
identity, and test overrides from environment variables at run time.

| Variable | Meaning | Default |
|---|---|---|
| `PLATYPUS_BIN` | Explicit path to the `platypus` binary used by launchers, the npm shim, and test runners. | Looked up via platform package, skill `scripts/bin/`, `~/.platypus/bin/`, or `PATH`. |
| `PLATYPUS_HOME` | Root for user state, engine cache, hook claims, and staleness cache (`$PLATYPUS_HOME`). | `~/.platypus` |
| `PLATYPUS_SKILL_DIR` | Skill directory holding `SKILL.md`, `reference/`, `scripts/`. Used by `context`, `pin`, and `doctor` to locate metadata and references. | Walk up from the executable's directory until `scripts/command-metadata.json` is found. |
| `PLATYPUS_PROVIDER_ID` | Build provider id (`claude-code`, `codex`, `cursor`, ...). Selects hook manifest paths and `$`/`/` command prefix (`$` only for `codex`). | Derived from `PLATYPUS_SKILL_DIR`'s parent harness folder (e.g. `.codex/skills/platypus` -> `codex`), else `source`. |
| `PLATYPUS_SELF` | How printed directives spell the binary (`<self> <verb>`, or `& '<path>' <verb>` for quoted `.cmd` paths on Windows). | Exported by `skill/scripts/platypus` (`platypus.cmd`), else executable path. |
| `PLATYPUS_CONTEXT_DIR` | Override directory searched for `SYSTEM.md` and `ARCHITECTURE.md`. | Standard project/repo root and `.agents/context`, `docs/`. |
| `PLATYPUS_HOOK_DISABLED` | Truthy disables `hook` / `hook-before-edit` execution without editing `.platypus/config.json`. | unset |
| `PLATYPUS_HOOK_CLAIM_DIR` | Override directory for `PostToolUse` / `Stop` deduplication claim buckets. | `$PLATYPUS_HOME/hook-claims` |
| `PLATYPUS_NO_UPDATE_CHECK` | Non-empty disables remote skill version checks in `context`. | unset |
| `PLATYPUS_UPDATE_CACHE` | Override path to the update-check cache file. | `$PLATYPUS_HOME/update-check.json` |
| `PLATYPUS_UPDATE_HOST` | Override host for update-check requests. | default release host |
| `PLATYPUS_NO_STALENESS_CHECK` | Non-empty disables Tier 1 `CONTEXT_STALE` emission in `context`. | unset |
| `PLATYPUS_STALENESS_CACHE` | Override path to the weekly staleness throttle cache. | `$PLATYPUS_HOME/staleness-check.json` |
| `PLATYPUS_CHANNEL` | Release channel (`stable` or `beta`). | read from config / defaults |
| `PLATYPUS_DOWNLOAD_BASE` | Override base URL for engine release asset downloads. | `https://github.com/poisoniks/platypus/releases/download` |
| `PLATYPUS_BUNDLE_PATH` | Local skill bundle ZIP or directory accepted by `platypus install` / `update` for development testing. | unset |
| `PLATYPUS_QUESTION_DISABLED` | Truthy forces `serve-question` into non-browser fallback mode. | unset |
| `PLATYPUS_QUESTION_FORCE` | Truthy starts `serve-question` HTTP server even in CI/headless environments. | unset |
| `PLATYPUS_SEED_SALT` | Pins the deterministic salt used by `platypus_common::seed` for tests and oracle replays. | `$PLATYPUS_HOME/seed-salt` |
| `PLATYPUS_AGENTS_HOME` | Override journal root for `platypus agents`. | `$PLATYPUS_HOME/agents` |
| `PLATYPUS_CLAUDE_BIN` / `PLATYPUS_CODEX_BIN` | Override `claude` / `codex` CLI binary paths in `platypus agents` tests. | `claude` / `codex` on `PATH` |

Oracle note: run `tests/oracle/run.mjs` with `PLATYPUS_BIN` pointing outside
`$HOME` so the harness masks `<HOME>` and `<PLATYPUS>` paths deterministically.
