# Changelog

Release notes for Platypus skill (`## vX.Y.Z`), CLI (`## CLI vX.Y.Z`), and engine releases.
Add release entries here when cutting a release PR (see `AGENTS.md`).

## v0.1.1

- **Native Google Antigravity subagent emission.** Adds native subagent generation for Google Antigravity in the skill build pipeline and updates harness documentation.
- **Executable launcher permissions.** Restores `0755` executable mode on the Unix `platypus` launcher scripts across generated provider outputs.

## CLI v0.1.1

- **Google Antigravity subagent install support.** Installs native Antigravity subagent definitions via the CLI engine bundle layout.
- **Cross-platform npm packaging.** Replaces shell-specific `prepack`/`postpack` commands with portable Node.js scripts and fixes Windows npm invocation in `publish-platform-packages.mjs`.
- **CI and test reliability fixes.** Fixes `non_utf8_env` and Unix-only Rust test guards and improves PR CI gating.

## v0.1.0

- **Initial Platypus backend skill release.** Consolidates 15 backend engineering commands (`/platypus init`, `document`, `shape`, `extract`, `critique`, `audit`, `contract`, `schema`, `orchestrate`, `observe`, `harden`, `optimize`, `distill`, `clarify`, `polish`) plus `doctor`, `foundations`, `hooks`, and `pin`.
- **Coexistence-safe backend context.** Uses `SYSTEM.md`, `ARCHITECTURE.md`, and `.platypus/` without colliding with frontend skill artifacts.
- **Multi-harness distribution and subagents.** Ships compiled distributions for 20+ AI harnesses (including Claude Code, Cursor, Codex CLI, GitHub Copilot, Gemini CLI, and Antigravity) with 4 specialist subagents and `PostToolUse` + `Stop` detector hooks.

## CLI v0.1.0

- **Initial `@poisoniks/platypus` CLI and static detector release.** Ships the native Rust engine binary across macOS, Linux, and Windows (`@poisoniks/platypus-cli-<os>-<arch>`).
- **30 backend anti-pattern rules across 6 scopes.** Covers `security`, `resilience`, `data`, `api`, `observability`, and `architecture` across TS/JS, Python, SQL, Prisma, OpenAPI, GraphQL, Dockerfile, and `.env*` files with `--json`, `--sarif`, `--github`, `--changed`, and `--report-unused-ignores`.
- **Signed GitHub Releases skill installer.** Resolves and verifies `universal.zip` + `universal.zip.sig.json` directly from GitHub Releases for `install`, `update`, and `check`.
