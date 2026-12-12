# Oracle: behavior goldens for every `platypus` verb

`lib.mjs` runs each case (verb + args + staged workspace + stdin) against the
`platypus` engine binary (`$PLATYPUS_BIN`) and captures stdout, stderr, exit
code, and named files, with machine-specific paths and timestamps normalized.

- Goldens in `golden/*.json` are recorded directly from the `platypus` engine
  binary via `record.mjs --bin` and reviewed by hand. They pin the observable
  CLI contract (`docs/CLI-CONTRACT.md`).
- `run.mjs` replays the corpus against `$PLATYPUS_BIN` and diffs byte-for-byte
  against `golden/*.json`. `DELTAS.md` tracks any intentionally accepted
  temporary deltas (expected to stay empty on `main`).
- `tests/oracle.test.mjs` runs `run.mjs` under `bun run test` and skips when
  no binary is found (`PLATYPUS_BIN`, `skill/scripts/bin/<os>-<arch>/`, or
  `target/release/platypus`).
- `cases/*.mjs` define the corpus (default export: array or async function
  returning an array). `workspaces/` holds project fixtures that are copied to
  a temp dir per run, so cases can write freely.

Adding or updating a case: edit or append to `cases/*.mjs`, run
`node tests/oracle/record.mjs --bin <prefix>`, review the golden by hand
(because the binary is the recorder, a bug in it would otherwise be frozen),
and commit the golden.

Verb names are the binary's subcommands (`cli-help` and `cli-version` map to
`platypus --help` / `--version`).

## Corpus files

- `cases/detect.mjs`: `detect`, `ignores`, `cli-help`, `cli-version`,
  antipattern fixture sweeps (`tests/fixtures/antipatterns/`), scope filters,
  `ARCHITECTURE.md` layer drift, inline ignores, `--changed`, `--sarif`,
  `--github`, and Impeccable coexistence.
- `cases/hooks.mjs`: `hook`, `hook-before-edit`, `hook-admin` (`hooks`),
  including `PostToolUse` + `Stop` session flows, harness envelopes, ignore
  management, and non-destructive hook coexistence alongside Impeccable hooks.
- `cases/context.mjs`: `context`, `doctor`, `pin`, `service-brief`,
  `critique-storage`, `audit-storage`, `architecture-compact`,
  `architecture-lookup`, `context-signals` (`signals`), and `serve-question`
  offline protocol paths (plus `SYSTEM.md` + `PRODUCT.md` coexistence).
- `cases/skills.mjs`: `install`, `link`, `update`, `check`, and the `skills`
  namespace help/channel/offline detection paths.

## Normalizations

Beyond paths and ISO timestamps, `normalize()` masks these run- or
machine-dependent fragments:

- `"devServer": <DEV_SERVER_PROBE>`: `context-signals` probes localhost ports
  (`4321`, `3000`, `5173`, `5174`, `8080`, `8000`, `4200`); whatever is
  listening on the recording host is not part of the contract.
- `<STAMP>`: `critique-storage` / `audit-storage` stamps snapshots with the
  wall clock in dash form (`2026-05-12T18-30-00Z`), in both filename and
  frontmatter.
- `"<finding-id>": <EPOCH>`: the staleness notice cache
  (`~/.platypus/staleness-check.json`) keys epoch stamps by finding id.
- `<PLATYPUS> <verb>` / `<HOOK_ADMIN_CMD>`: self-referential command lines.
- `"pid": <PID>` / `(pid <PID>)` and `<UUID>`: process IDs and UUIDs in hook
  or question state files.
