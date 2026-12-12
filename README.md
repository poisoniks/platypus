# Platypus

Backend architecture, API, data, and systems engineering fluency for AI harnesses. Inside your agent, Platypus removes backend slop, improves existing services, plans new systems, and checks the result with `critique` and `audit`.

From your project root:

```bash
npx @poisoniks/platypus install
```

It installs the skills for your coding tools. No account needed.

Reload your coding tool, then run `/platypus init` in your agent (`$platypus init` on Codex).

Works with Claude Code, Cursor, Codex CLI, GitHub Copilot, Devin, Replit Agent, Gemini CLI, Grok Build, OpenCode, Google Antigravity, Kiro, Trae, Rovo Dev, Qoder, Mistral Vibe, Pi, Hermes Agent, DeepSeek Harness, Veto, and Muse.

## How it works

Run `/platypus init` once per project. It reads your code, asks only what it can't infer, and writes project context. Every later command reads it. Run `/platypus document` to capture your existing system conventions.

Then name a command and a target:

```
/platypus critique the billing service
/platypus audit the auth endpoints
/platypus polish checkout
/platypus harden webhooks
```

Or just describe what you want: `/platypus shape the idempotent invoice flow`. Narrow targets get better results; a single service or boundary reviewed closely beats a whole repository at a glance. Pin a command you use often with `/platypus pin audit` to get `/audit` as its own shortcut.

### 15 commands

| | Commands |
|---|---|
| **Plan and set up** | `init` writes `SYSTEM.md` · `document` captures `ARCHITECTURE.md` and `.platypus/architecture.json` · `shape` plans service briefs before code · `extract` consolidates duplicated guards and shared primitives |
| **Evaluate** | `critique` is a scored 40-point architecture review · `audit` is a scored P0-P3 security, data, and technical audit |
| **Build and domain** | `contract` designs REST, GraphQL, gRPC, and webhook contracts · `schema` designs schemas, indexes, and zero-downtime migrations · `orchestrate` designs sagas, outbox, CQRS, and durable workflows · `observe` instruments structured logs, OTel traces, metrics, and health probes |
| **Refine and ship** | `harden` adds timeouts, retries, locks, and graceful shutdown · `optimize` fixes N+1s, query plans, pooling, and hot paths · `distill` strips pass-through layers and dead code · `clarify` sharpens RFC 9457 errors, specs, and runbooks · `polish` runs the final pre-ship gate |

Type `/platypus` alone to see the list in your agent. Each command has its own playbook.

On Codex, open `/skills` or type `$platypus` instead of the slash command.

## Detector and CLI

**In your agent.** The detector hook scans files your agent edits and hands findings back before the agent calls the work done. It's available on Claude Code, Cursor, Codex, GitHub Copilot, Grok Build, and Hermes Agent, and the installer sets it up.

**In CI or your terminal.** The CLI needs no agent:

```bash
npx @poisoniks/platypus detect src/                   # scan a directory
npx @poisoniks/platypus detect --json .               # machine-readable output
npx @poisoniks/platypus detect --github src/          # GitHub Actions annotations
npx @poisoniks/platypus detect --sarif src/           # SARIF 2.1.0 for code scanning
npx @poisoniks/platypus detect --list-rules           # every rule with its id and description
npx @poisoniks/platypus detect --report-unused-ignores src/  # inline ignores that waive nothing
```

GitHub code scanning keeps these alerts on the pull request, lets reviewers dismiss them, and fails only on findings that are new in that PR. `--github` annotates a single Actions run; `--sarif` is the log you upload:

```yaml
permissions:
  contents: read
  security-events: write
steps:
  - uses: actions/checkout@v4
  - run: npx @poisoniks/platypus detect --sarif src/ > platypus.sarif || test $? -eq 2
  - uses: github/codeql-action/upload-sarif@v3
    with:
      sarif_file: platypus.sarif
      category: platypus
```

Exit code `2` (findings) still uploads the log; exit code `1` (a target couldn't be scanned) fails the step, and the log it wrote says `executionSuccessful: false` so it is never read as a clean scan. `category` keeps this upload beside CodeQL instead of replacing it.

To turn a rule off for one file, add a comment: `// platypus-disable <rule-id>: <reason>`. When that comment no longer matches a finding, `npx @poisoniks/platypus detect --report-unused-ignores src/` names each stale waiver so CI fails on it instead.

## Installation

```bash
npx @poisoniks/platypus install
```

The installer detects your coding tools, asks whether to install for this project or globally, and offers the detector hook where your tool supports one. Reload your tool afterward. `npx @poisoniks/platypus update` refreshes an existing install. For scripts, pass `--providers=claude,codex,cursor` and `--scope=project|global`.

Three tools need one more step before the hook runs. In Codex, open `/hooks` and approve the project hook (again after an update that changes it). In Grok Build, run `/hooks-trust` or launch with `--trust`. In Hermes Agent, the hook is a plugin: run `hermes plugins enable platypus-arch-hook` once.

Node is only needed for `npx`. The skill itself runs a self-contained engine binary that ships next to it or downloads once into `~/.platypus/bin/`.

<details>
<summary><b>Claude Code, Copilot, and Grok plugins</b></summary>

**Claude Code:** `/plugin marketplace add poisoniks/platypus`, then open `/plugin` and install Platypus.

**Grok Build:** `grok plugin install poisoniks/platypus#plugin --trust` installs the skill, agents, and hook.

</details>

<details>
<summary><b>Git submodule (a pinned version for the whole team)</b></summary>

```bash
git submodule add https://github.com/poisoniks/platypus vendor/platypus
npx @poisoniks/platypus link --source=vendor/platypus --providers=claude,cursor
```

Commit `.gitmodules`, the submodule, and the generated links. Teammates run `git submodule update --init --recursive`. To upgrade, run `git submodule update --remote vendor/platypus`, rerun the `link` command, and commit. Linking installs skills, not hooks. Existing skill folders stay put unless you pass `--force`.

</details>

<details>
<summary><b>Manual copy, no Node required</b></summary>

Clone this repo or download the release ZIP: each tool's build is committed at the repo root. Copy `skills/platypus` from the folder below into the same place in your project, or into the global folder.

| Tool | Repo folder | Global skills folder |
|---|---|---|
| Claude Code | `.claude/` | `~/.claude/skills/` |
| Cursor | `.cursor/` | |
| Codex CLI, Replit Agent | `.agents/` | `~/.agents/skills/` |
| Devin | `.devin/` | `${XDG_CONFIG_HOME:-$HOME/.config}/devin/skills/` |
| GitHub Copilot | `.github/` | |
| Gemini CLI | `.gemini/` | |
| Google Antigravity | `.agent/` | `~/.gemini/config/skills/` |
| OpenCode | `.opencode/` | |
| Grok Build | `.grok/` | `~/.grok/skills/` |
| Hermes Agent | `.hermes/` | `${HERMES_HOME:-$HOME/.hermes}/skills/` |
| DeepSeek Harness | `.dsh/` | `${DSH_HOME:-$HOME/.dsh}/skills/` |
| Pi | `.pi/` | |
| Qoder | `.qoder/` | `~/.qoder/skills/` |
| Rovo Dev | `.rovodev/` | `~/.rovodev/skills/` |
| Mistral Vibe | `.vibe/` | `~/.vibe/skills/` |
| Trae | `.trae/` | `~/.trae/skills/` |
| Trae China | `.trae-cn/` | `~/.trae-cn/skills/` |
| Muse | `workspace/` | `~/workspace/custom-skills/` |

For example: `mkdir -p your-project/.claude/skills && cp -r .claude/skills/platypus your-project/.claude/skills/`.

Notes:
- A manual copy skips the hook and subagents. Run `npx @poisoniks/platypus install` to get them; it writes each tool's hook pointing at the right skill path.
- OpenCode also needs `.opencode/commands/platypus.md` copied into your project's `.opencode/commands/` to provide `/platypus`.
- Hermes asks you to trust project-local skills once: run `hermes skills trust` from the project root. Global installs need no trust step.
- Restart Trae after copying.
- `platypus install` and `update` manage a DeepSeek Harness global copy only when `DSH_HOME` is inside your home directory.
- Muse is user-scope only: copy `workspace/custom-skills/platypus` into `~/workspace/custom-skills/`.

</details>

## Project files and git

Platypus writes its working files under `.platypus/`. Keep shared config and architectural docs in the repo, and ignore ephemeral caches and local overrides:

<details>
<summary><b>Copy the <code>.gitignore</code> entries</b></summary>

```gitignore
# platypus-ignore-start
# Ephemeral output, runtime state, and per-dev overrides.
# The **/ prefix covers .platypus at the repo root or in a nested workspace.
**/.platypus/config.local.json
**/.platypus/hook.cache.json
**/.platypus/hook.pending.json
**/.platypus/review/
**/.platypus/questions/
**/.platypus/history/
# platypus-ignore-end
```

</details>

## License

Apache 2.0. See [LICENSE](LICENSE) and [NOTICE.md](NOTICE.md). Platypus is forked from [pbakaus/impeccable](https://github.com/pbakaus/impeccable) and includes adapted backend engineering skill content from [wshobson/agents](https://github.com/wshobson/agents).
