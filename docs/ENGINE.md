# The engine: the Rust runtime behind every skill verb

Every command the skill text runs is `{{scripts_path}}/platypus <verb>`. The
launcher next to the skill (`skill/scripts/platypus`, `platypus.cmd`)
finds or downloads one static binary per platform and execs it. That binary
is built from this repo's Cargo workspace. There is no Node at runtime.

This page is the map for anyone building or changing the runtime. The
observable behavior of every verb is specified in [CLI-CONTRACT.md](CLI-CONTRACT.md)
and pinned byte-for-byte by `tests/oracle/`.

Everything is in this repo, Apache-2.0, and builds offline from source. No
part of the engine is fetched at build time.

## Layout

```text
Cargo.toml              the workspace (crates/*), release profile
rust-toolchain.toml     the pinned Rust toolchain
ENGINE_VERSION          which engine release the launcher / npm shim download
.cargo/config.toml      workspace Cargo configuration
crates/
  cli                   the `platypus` binary: verb router, `foundations` CLI, exit codes
  common                `Io` handle (stdout/stderr/stdin/env/cwd), path (`jsp`) + process
                        helpers, launcher spelling, and HTTP/1.1 server core (`http`)
  foundation            built-in `ANTIPATTERNS` registry (30 rules, 6 scopes),
                        `IMMEDIATE_TIER_RULES`, inline ignores (`platypus-disable`),
                        shared `Finding` types, and `js` string/number semantics
  core                  backend static rules across TypeScript/JavaScript, Python, SQL,
                        Prisma, OpenAPI, GraphQL, Dockerfile, `.env*`, cross-file import
                        graphs, and the `RulePack` extension trait
  detect                `platypus detect` & `ignores`: file walker, `.gitignore`/config
                        resolution, `--changed`, text/JSON/SARIF/GitHub formatters
  context               `SYSTEM.md` + `ARCHITECTURE.md` + `.platypus/architecture.json`
                        parsers, `context`, `doctor`, staleness, `signals`, `pin`,
                        `service-brief`, `critique-storage`, `audit-storage`,
                        `architecture-compact`, `architecture-lookup`, `serve-question`
  foundations-scan      backend production-readiness file checks over a `Source` trait
  hook                  `PostToolUse` + `Stop` backend hook engine (`hook`,
                        `hook-before-edit`, `hooks` / `hook-admin`), session & claim cache
  skills                multi-harness installer/updater (`install`, `update`, `link`,
                        `check`, `help`, `skills`) with Ed25519 bundle verification
  agents                user-scoped integration manager (`agents`)
```

Build and test:

```bash
cargo build --release -p platypus                              # target/release/platypus
cargo test --workspace
PLATYPUS_BIN=target/release/platypus node tests/oracle/run.mjs # the behavior gate
```

`bun run test` and the oracle find the binary through `PLATYPUS_BIN`, then
`skill/scripts/bin/<os>-<arch>/` (`bun run fetch:engine` downloads the pinned
release there; `PLATYPUS_BIN=target/release/platypus bun run fetch:engine`
copies a local build), then `target/release/platypus`, so a plain
`cargo build --release -p platypus` is enough.

Every local server the engine runs (such as `serve-question`) is built on
`platypus_common::http`: a `TcpListener`, one thread per connection, request
parsing with a body cap, and responses that close their connection via
`SerialServer`. Add new servers on the same core rather than another HTTP crate.

## Rule packs

The built-in rules are compiled in and always run. A **rule pack** is how a
crate that depends on this workspace adds rules of its own without forking it:
one process-lifetime value carrying its own registry rows plus the hooks it
has rules for. With no pack installed nothing changes, which the oracle
enforces byte-for-byte.

- `platypus_core::rule_pack::RulePack` (object-safe, `Send + Sync + Debug`)
  with `registry()` and `check_text(content, file_path, ext)`.
- Register pack rows via `platypus_core::registry::extend(&ROWS)` with namespaced
  rule ids (`mypack/my-rule`). `extend` is idempotent per slice and panics on id
  collisions, so a pack can never shadow a built-in rule.
- Pass `InstalledPack { rule_pack: Some(&PACK) }` to `platypus::run(args, io, pack)`.

## Releases

Remote skill ZIPs require a pinned-key signature before extraction. See
[bundle signing](BUNDLE-SIGNING.md) for the 1Password setup and the required
signature-first rollout order.

Two release kinds touch the runtime, in this order:

1. **Engine** (`engine-v<ENGINE_VERSION>`): `bun run release:engine` verifies
   the version, the npm platform-package pins and a clean tree, then tags and
   pushes; `.github/workflows/release-engine.yml` builds the five targets and
   publishes the binaries with `.sha256` sidecars. The launcher, the npm shim,
   and `platypus install` download from
   `github.com/poisoniks/platypus/releases/download/engine-v<X>/` and verify
   each binary against `skill/scripts/engine-checksums.txt`, never the
   sidecar. After the release, `node scripts/check-engine-release.mjs --record`
   rewrites that file; commit it with the `ENGINE_VERSION` bump.
2. **npm platform packages**, then the **skill** and **CLI** releases, which
   `scripts/check-engine-release.mjs` gates on the engine release.

CI runs the workspace build and tests (`rust`, `rust-windows`) and replays the
oracle against a release build from the checkout under test.
