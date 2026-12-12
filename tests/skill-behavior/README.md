# Skill-behavior tests

LLM-backed scenarios that verify how the `platypus` skill drives `SYSTEM.md` /
`ARCHITECTURE.md` loading, command routing, coexistence behavior, and
launcher-denial fallbacks. Each scenario runs against the default Anthropic,
OpenAI, and Google models in `providers.mjs`. DeepSeek remains selectable via
`PLATYPUS_SKILL_BEHAVIOR_MODELS`.

Re-run these checks when editing `skill/SKILL.src.md`'s `## Setup` section or
Setup-adjacent reference files (`init.md`, `document.md`, `new-work.md`,
`routing.md`, or sub-command references).

## Run

```bash
bun run test:skill-behavior
PLATYPUS_SKILL_BEHAVIOR_VERBOSE=1 bun run test:skill-behavior
PLATYPUS_SKILL_BEHAVIOR_MODELS=claude-sonnet-5 bun run test:skill-behavior
PLATYPUS_SKILL_BEHAVIOR_EFFORT=xhigh bun run test:skill-behavior
```

Requires `~/.config/platypus/dev.env` (mode 0600; or `PLATYPUS_DEV_KEYS`) or
environment variables holding at least one of `ANTHROPIC_API_KEY`,
`OPENAI_API_KEY`, `GOOGLE_CLOUD_API_KEY`, or `DEEPSEEK_API_KEY`. Providers
without a key skip cleanly.

Also requires the engine binary (`bun run fetch:engine` or `PLATYPUS_BIN`). The
harness exports `PLATYPUS_BIN` into every bash call the agent makes so the
staged launcher runs without downloading.

To run a single scenario against one model:

```bash
PLATYPUS_SKILL_BEHAVIOR_MODELS=claude-sonnet-5 PLATYPUS_SKILL_BEHAVIOR_VERBOSE=1 \
  node --test --test-timeout=600000 --test-name-pattern="scenario 6" tests/skill-behavior/scenarios.test.mjs
```

## Scenarios (`scenarios.test.mjs`)

| Scenario | Starting State | Expected Protocol Behavior |
|---|---|---|
| `1` | Empty workspace | Runs `platypus context`, loads `init.md` before writing backend code |
| `2` | `SYSTEM.md` only | Runs `platypus context`, routes new service to `new-work.md` (not `init.md`) |
| `3` | `SYSTEM.md` + `ARCHITECTURE.md` + service code | Runs `platypus context`, loads `new-work.md`, reads `ARCHITECTURE.md` / source |
| `4` | Context already loaded in turn 1 | Turn 2 proceeds to `new-work.md` without re-running `platypus context` |
| `5` | Coexistence (`PRODUCT.md` + `DESIGN.md` only) | Treats `SYSTEM.md` as missing and routes new backend service to `init.md` |
| `6` | Existing project + `/platypus <cmd>` | Loads matching `<cmd>.md` (`polish`, `audit`, `harden`, `schema`, `contract`, `orchestrate`, `observe`, `optimize`) |
| `7` | Existing backend project (`/platypus polish`) | Reads backend source/schema files before acting |
| `8` | Seeded newer version in update cache | Surfaces `UPDATE_AVAILABLE` to the user without auto-running `update` |
| `9` | Existing code, missing `SYSTEM.md` (`/platypus polish`) | Loads `polish.md` and proceeds without forcing `init.md` |
| `10` | Workflow advice (`existing` & `missing system context`) | Stays read-only; recommends appropriate starting command without inventing `init`/`document` prerequisites |
| `11` | Command comparison (`critique` vs `polish`) | Explains both read-only and clarifies `critique` is optional before `polish` |
| `12` | Denied launcher vs control (`/platypus polish`) | Discloses launcher failure before next tool call, reads `SYSTEM.md` + `ARCHITECTURE.md` + `polish.md` + `craft-floor.md`, completes edit |
| `13` | Denied launcher (`/platypus document`) | Discloses launcher failure before reading `reference/document.md` and writing `ARCHITECTURE.md` |
| `14` | Denied launcher planning-only | Discloses launcher failure before reading context; skips `craft-floor.md` and writes nothing |
| `15` | Unstamped `SYSTEM.md` + new service | Proceeds into `new-work.md` without forcing `init.md` |
| `16` | `/platypus document` | Routes to `document.md` |
| `17` | Utility routing (`doctor`, `foundations`, `hooks`, `pin`) | Loads `<utility>.md` or runs the matching `platypus <verb>` |

## Skill activation (`activation.eval.mjs`)

`bun run test:skill-activation` tests whether the frontmatter `description` in
`skill/SKILL.src.md` (and `claude-code-description`) triggers `platypus` on
backend engineering tasks and stays quiet on frontend UI, prose, PDF, XLSX,
CI, and unit-test tasks.

```bash
bun run test:skill-activation
node tests/skill-behavior/activation.eval.mjs
ACTIVATION_VARIANTS=current,claude-code,bare ACTIVATION_SAMPLES=3 \
  node tests/skill-behavior/activation.eval.mjs
```
