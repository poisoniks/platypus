# Security review notes

For teams whose static scanner (Veracode, Snyk Code, CodeQL, Semgrep) flags this repository before adoption. These notes map the shipped components and the boundaries enforced in the Rust engine.

## What ships, and what a scan should leave out

Platypus ships three things: the static engine binary (compiled from `crates/`), the skill launchers (`skill/scripts/platypus`, `skill/scripts/platypus.cmd`), and the npm shim (`cli/bin/cli.js`).

Most of what a whole-repo scan reads is test fixtures or generated copies of `skill/`:

| Path | What it is |
|---|---|
| `tests/` | Test suites, oracle goldens, and intentional anti-pattern fixtures (`tests/fixtures/antipatterns/`) written to trigger detector rules |
| `crates/*/tests/` | Rust unit and integration tests |
| `.agent/`, `.agents/`, `.claude/`, `.cursor/`, `.devin/`, `.dsh/`, `.gemini/`, `.github/skills/`, `.grok/`, `.hermes/`, `.kiro/`, `.omp/`, `.opencode/`, `.pi/`, `.qoder/`, `.rovodev/`, `.trae/`, `.trae-cn/`, `.veto/`, `.vibe/`, `plugin/`, `cursor-plugin/`, `workspace/custom-skills/` | Generated copies of `skill/`, one per agent harness |

Scan `skill/`, `crates/*/src/`, `cli/`, and `scripts/`.

## Threat model

The only local HTTP server the engine runs is `serve-question`, which binds exclusively to `127.0.0.1` on `platypus_common::http::SerialServer` and checks `Host` on every request and `Origin` on every `POST`.

## File path handling (CWE-22, CWE-73)

- `platypus hook` and `hook-before-edit` reject path traversal (`..`), sensitive paths, generated paths, and files resolving outside the active project/repo root.
- `platypus hook_claim` creates claim directories (`~/.platypus/hook-claims`) with mode `0700` on Unix, verifies directory ownership and non-world/group-writability via `lstat`, uses `O_CREAT|O_EXCL`, and never follows symlinks.
- `platypus install` and `update` verify the remote skill ZIP's Ed25519 signature against compiled public keys (`scripts/bundle-signing-keys.json`) before extraction, refuse ZIP entries resolving outside the staging directory, and never create symlinks.
- The launcher (`skill/scripts/platypus`, `platypus.cmd`) and npm shim (`cli/bin/cli.js`) cache downloaded engine binaries under `~/.platypus/bin/<VERSION>/` and fail closed if the binary does not match the pinned SHA-256 in `skill/scripts/engine-checksums.txt`.

## Network & SSRF posture (CWE-918)

- `platypus detect`, `context`, `doctor`, `hook`, `service-brief`, `critique-storage`, `audit-storage`, `architecture-compact`, `architecture-lookup`, and `pin` are offline.
- Remote downloads occur only during explicit binary bootstrap (`fetch:engine`, npm shim fallback, launcher first-run download) or explicit `install` / `update` / `check` commands against GitHub Releases (`https://github.com/poisoniks/platypus/releases/download/...`, overridable only via `PLATYPUS_DOWNLOAD_BASE` / `PLATYPUS_UPDATE_HOST`).
- `platypus foundations` only queries package registries or site headers for URLs declared by the project itself unless disabled.

To report a security issue, open an issue without a working exploit and ask a maintainer for a private channel.
