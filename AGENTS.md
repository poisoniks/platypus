# Repository Guidelines

**Branches.** There is one branch, `main`. Branch from it and open every pull request against it. Merging to `main` publishes nothing by itself: users install the generated copies (`plugin/` and the harness folders, see below), and those change only in a skill release pull request. The engine and the CLI reach users only through their release tags and `npm publish`.

## Project Structure & Module Organization

`skill/` is the source of truth for the Platypus skill: `SKILL.src.md`, `reference/`, `scripts/`, and `agents/`. `skill/scripts/` holds the launcher (`platypus`, `platypus.cmd`), the pinned engine `VERSION`, and `command-metadata.json`. Every skill verb (`{{scripts_path}}/platypus <verb>`) runs in the engine binary, built from this repo's Cargo workspace under `crates/`; the root `ENGINE_VERSION` pins the released binary used by installs. Read `docs/ENGINE.md` before changing runtime code. Build logic lives in `scripts/`, with provider configs in `scripts/lib/transformers/`. `cli/` is the npm shim that runs the same binary, and regression coverage lives in the Rust crates and `tests/`, including fixtures under `tests/fixtures/` and behavior goldens under `tests/oracle/`. `dist/` and `build/` are generated and gitignored. The root harness folders (`.agents/`, `.claude/`, `.cursor/`, etc.) and `plugin/` are generated distribution artifacts that are tracked for direct repo installs, not hand-authored source.

## Build, Test, and Development Commands

- `cargo build --release -p platypus` - build this checkout's runtime into `target/release/platypus`. This one binary is also the detector (`platypus detect`); there is no separate detector binary. Point `PLATYPUS_BIN` at it.
- `cargo test --workspace` - run the Rust workspace tests.
- `bun run test:rust-changed` - run the Rust tests of the crates your change touches (against the merge base with `origin/main`, working tree included) plus every crate that depends on them; `--print` shows the selection, `--base <ref>` changes the base. Full log in `target/test-rust-changed.log`, one summary line on stdout.
- `bun run build` - source-first build: regenerate `dist/` and validation output without syncing tracked harness folders.
- `bun run build:release` - release/distribution build: run the full build and sync tracked root harness folders plus `plugin/`.
- `bun run rebuild` - clean and rebuild everything from scratch without syncing tracked harness folders.
- `bun run rebuild:release` - clean and rebuild everything, including tracked harness output sync.
- `bun test tests/build.test.js` - run a focused Bun test.
- `bun run fetch:engine` - download the pinned engine binary for this machine into `skill/scripts/bin/<os>-<arch>/` (or set `PLATYPUS_BIN` to a local build). The oracle suite skips without it.
- `bun run test` - run the full Bun + Node test suite (includes the oracle replay against the engine binary and the plugin loader E2E, which installs the committed `plugin/` subtree into a sandboxed real Claude Code and skips cleanly when the `claude` CLI is absent).
- `bun run test:skill-behavior` - opt-in LLM-backed checks that the SKILL.md Setup flow actually drives the agent (runs the `DEFAULT_MODELS` in `tests/skill-behavior/providers.mjs`; needs provider keys in `~/.config/platypus/dev.env`).
- `bun run test:plugin-e2e` - just the plugin loader E2E, for fast iteration on `plugin/`, `skill/agents/`, or `scripts/build.js` changes.

Run `bun run build` after changing anything in `skill/`, transformer code, or user-facing counts. It validates the generated distribution under `dist/` without touching tracked root harness outputs. Use `bun run build:release` only when intentionally refreshing generated provider permutations for release/main-sync or build-system work.

## Generated Provider Output Policy

The root harness folders (`.agents/skills/`, `.claude/skills/`, `.cursor/skills/`, `.devin/skills/`, `.dsh/skills/`, `.gemini/skills/`, `.github/skills/`, `.grok/skills/`, `.hermes/skills/`, `.kiro/skills/`, `.opencode/skills/`, `.pi/skills/`, `.qoder/skills/`, `.rovodev/skills/`, `.trae*/skills/`, `.vibe/skills/`) and `plugin/` stay tracked so `main` remains installable for direct GitHub, `npx skills`, and submodule users. They hold the last released skill, not the source on `main`.

Normal development should be source-first: stage changes in `crates/`, `skill/`, `scripts/`, `cli/`, and `tests/`; leave generated harness churn unstaged. Only a skill release pull request regenerates and commits them: on its `release/…` branch, `.github/workflows/sync-generated-output.yml` runs `bun run build:release` and commits the output to that branch (it refuses to run on `main`). `release.mjs skill` refuses a tag while they differ from source.

## Sandbox gotchas for Codex agents

Some repo workflows need to run outside the sandbox in the desktop app:

- GitHub SSH operations that depend on the 1Password SSH agent, such as `gh pr checkout`, may fail in the sandbox with `sign_and_send_pubkey` or no 1Password approval prompt. Rerun them outside the sandbox instead of falling back to unrelated workarounds.
- `bun run build:release` rewrites committed harness directories such as `.agents/skills/`. In the sandbox, Bun can hit filesystem errors while removing/recreating those trees (for example `EFAULT` on `.agents/skills`). Rerun the release build outside the sandbox before treating it as a real build failure.
- The oracle and framework suites spawn the engine binary many times; run them with Node (`node --test tests/oracle.test.mjs`), which is what `bun run test` does.

## Coding Style & Naming Conventions

Use ESM, semicolons, and the existing two-space indentation style in JS, HTML, and CSS. Prefer small, single-purpose modules over large abstractions. Keep filenames descriptive and lowercase with hyphens where needed; skill entrypoints stay as `SKILL.md`, build and test helpers use `.js` or `.mjs`. In source frontmatter, use clear kebab-case names and concise descriptions. There is no dedicated formatter or linter configured here, so match surrounding code closely.

For Rust, follow the surrounding crate's conventions and workspace formatting configuration. Keep changes scoped; do not reformat unrelated modules.

## Testing Guidelines

Tests use Bun's test runner plus Node's built-in `--test`. Name tests `*.test.js` or `*.test.mjs` and place new fixtures near the behavior they cover, usually under `tests/fixtures/`. Prefer targeted test runs while iterating, then finish with `bun run test`. If you change generated outputs or provider transforms, verify both source parsing and at least one affected provider path in `dist/`.

For runtime changes under `crates/`, add a failing regression in the affected crate, run its focused tests (`cargo test -p <crate> <filter>`), then `bun run test:rust-changed`. CI's `rust` jobs run the whole workspace on every PR that touches Rust. Run any cargo command that takes more than a minute as a background command and wait for its exit notification; do not poll with `sleep` loops or `pgrep -f` (it matches the polling shell's own command line and never exits). An agent that creates a worktree or its own `CARGO_TARGET_DIR` deletes that target dir when it finishes and `git worktree remove`s the worktree: a stale target dir holds 10 to 25 GB. Rebuild with `cargo build --release -p platypus` and run `PLATYPUS_BIN="$PWD/target/release/platypus" bun run test` so the oracle exercises the changed source, not an older downloaded release. Review intended oracle changes by hand; never overwrite goldens just to make a regression pass.

For changes to `skill/SKILL.src.md`'s Setup section or any Setup-touching reference file (`init.md`, `document.md`, `new-work.md`, sub-command refs), also run `bun run test:skill-behavior`. The suite spawns the real models in `DEFAULT_MODELS` (`tests/skill-behavior/providers.mjs`) with the source SKILL.md inlined as system prompt and a workspace-scoped tool set, then asserts on the tool-call trace. Provider keys live in `~/.config/platypus/dev.env` (mode 0600; `PLATYPUS_DEV_KEYS` names another file; real environment variables win); missing keys skip cleanly. Scope to one provider with `PLATYPUS_SKILL_BEHAVIOR_MODELS=<id>`; add `PLATYPUS_SKILL_BEHAVIOR_VERBOSE=1` to dump per-scenario traces. Baseline and per-scenario assertions live in `tests/skill-behavior/README.md`.

## Anti-pattern detection rules

The rule engine lives in this workspace. `crates/foundation` holds the built-in rule registry (`ANTIPATTERNS` in `crates/foundation/src/registry.rs`), scopes, inline-ignore parsing, and shared finding types; `crates/core` implements the AST/line checks across TypeScript, JavaScript, Python, SQL, Prisma, OpenAPI, GraphQL, Dockerfile, and `.env*` files; `crates/detect` provides directory walking, config/ignore resolution, and text/JSON/SARIF/GitHub formatters; `crates/hook` wires the `PostToolUse` and `Stop` tiers. See `docs/ENGINE.md` for the crate map and `docs/CLI-CONTRACT.md` for observable behavior.

Add a fixture directory first under `tests/fixtures/antipatterns/<rule-id>/` with both flag and pass cases covering realistic backend shapes and false-positive guards. Add failing Rust coverage before implementing the rule. Cover both `platypus detect` and hook behavior where applicable, and add or update an oracle case (`node tests/oracle/record.mjs --bin <prefix>`, golden reviewed by hand). When a rule introduces architectural or operational guidance, update `skill/SKILL.src.md` or `skill/reference/*.md` too.

Rebuild the native binary (`cargo build --release -p platypus`), run the Rust workspace tests (`cargo test --workspace`) and `PLATYPUS_BIN="$PWD/target/release/platypus" bun run test`, and run `bun run build` to validate distribution and the rule count in `crates/foundation/src/registry.rs`.

## Commit & Pull Request Guidelines

Recent history favors short, imperative subjects such as `Fix: ...`, `Add ...`, `Improve ...`, or `Bump ...`. Keep commits focused and explain the user-facing impact when it is not obvious. PRs should summarize what changed, list validation performed, and call out whether generated provider output was intentionally omitted or intentionally refreshed. Include screenshots for visible `site/` changes and mention affected providers when transform behavior changes.

**Do not bump manifest versions or add changelog entries in a feature PR.** Bumping is a release step: a version in a feature branch conflicts with every other open branch, and a changelog entry describes a release that has not happened yet. Land the code; the maintainer bumps `package.json` / `.claude-plugin/plugin.json` when cutting the release (see **Releases**). The only PR that touches a manifest version is one whose purpose is the release itself.

## Reviewing a PR

The oracle goldens are marked `-diff` in `.gitattributes`, because each golden's output is one escaped JSON string. Read the PR's files from a checkout instead of `git show <ref>:<path>` slices, and decode changed goldens intentionally:

```sh
gh pr diff <n> --name-only                                   # what changed
gh pr diff <n> --exclude 'tests/oracle/golden/*'
git fetch origin pull/<n>/head && git worktree add --detach "${TMPDIR:-/tmp}/pr-<n>" FETCH_HEAD   # Read and grep the PR's files here
git -C "${TMPDIR:-/tmp}/pr-<n>" merge-tree --write-tree --name-only origin/main HEAD   # tree id, then any files that conflict with main
gh pr checks <n>
```

`gh pr diff` ignores `.gitattributes`, hence the `--exclude` flag. A `gh` too old for `--exclude` can skip that line and diff in the worktree instead: `git -C "${TMPDIR:-/tmp}/pr-<n>" diff origin/main...HEAD -- . ':!tests/oracle/golden'`. `git grep` reports these files as binary; use `rg` or `git grep -a`. To review a changed golden by hand, decode it on both sides:

```sh
g='to_entries[]|"== \(.key)\n\(.value|if type=="string" then . else tojson end)"'; f=tests/oracle/golden/<case>.json
diff <(git show origin/main:$f 2>/dev/null | jq -r "$g") <(git show HEAD:$f | jq -r "$g")   # in the PR worktree; a new case diffs against nothing
```

Remove the worktree when done (`git worktree remove "${TMPDIR:-/tmp}/pr-<n>"`).

## Contributing, Issue, and PR Guidelines

Open pull requests against `main` are welcome. Keep PRs focused, include validation steps, and disclose any AI assistance in commits, PR descriptions, comments, and issue text.

## Releases

Tags are per-component (`skill-v`, `cli-v`, `engine-v`): bump the relevant manifest, commit, push, then run `bun run release:<skill|cli|engine>` (or `--dry-run` first). Skill releases attach `dist/universal.zip` and require a zero-diff `bun run build:release`. CLI ships to npm (`@poisoniks/platypus` + `@poisoniks/platypus-cli-<os>-<arch>`).

## Contributor Notes

Do not edit generated provider files directly unless you are intentionally patching generated output as part of a build-system change. Prefer fixing the root source in `skill/`, `scripts/`, or `cli/`, and `crates/` for runtime behavior, then regenerate artifacts for validation. Stage generated harness artifacts only for release/main-sync or build-system work.
