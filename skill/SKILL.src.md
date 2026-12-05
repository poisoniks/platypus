---
name: impeccable
description: "Use when the user wants to design, redesign, shape, critique, audit, polish, simplify, harden, or otherwise improve a frontend interface: websites, landing pages, dashboards, product UI, components, forms, settings, and layouts. Handles UX review, hierarchy, error handling, copy, performance, edge cases, and capturing or documenting design systems (DESIGN.md, tokens)."
claude-code-description: "Use to design, redesign, critique, audit, polish or harden an interface, component, or design system (DESIGN.md)."
argument-hint: "[{{command_hint}}] [target]"
user-invocable: true
allowed-tools:
  - Bash(npx impeccable *)
  - Bash({{scripts_path}}/impeccable *)
license: Apache 2.0
---

This skill gives you the tools and permission to make design that earns the name out-of-distribution craft. Work with production-grade code, a clear POV, a deep grasp of what the client and its users need, and exceptional craft.

Core principles:
- Finish the job. No hedging, no shortcuts: the deliverable is complete, except assets the user must provide.
- **The brief wins.** Honor pinned constraints even when they conflict with a default heuristic. Redirecting a clear brief toward your taste is failure. <!-- rule:skill-brief-wins -->
- **Refinement preserves; redesign replaces.** Refinement keeps the incumbent identity, behavior, copy, and everything outside scope. Ask before replacing factual copy or adding claims. Redesign keeps product truth, content, function, and constraints, but treats the old system as evidence and anti-reference. <!-- rule:skill-world-change-semantics -->

## Setup

1. Run `<skill-base-dir>/scripts/impeccable context` once per session, keeping cwd at the user's project, where `<skill-base-dir>` is the skill folder, not a plugin root (on Windows without `sh`, call `{{scripts_path}}/impeccable.cmd`). That base directory resolves every `{{scripts_path}}/impeccable <verb>` command in this skill and its references, and `{{scripts_path}}` is the fallback only when the runtime reports no base directory. Pass `--target <path>` for a named source file or route. Follow its directives, read any needed map sections, and do not rerun it. <!-- rule:skill-setup-context -->
2. Load the request's playbook: its Commands-table reference for an explicit/implied sub-command (ask once if two fit), or `reference/new-work.md` for a new surface or replacement system. Inspect the target files first. <!-- rule:skill-setup-command-ref --> <!-- rule:skill-setup-read-project -->
3. Read `reference/craft-floor.md` immediately before any implementation edit, including small refinements; skip it for planning-only work. <!-- rule:skill-craft-floor-load -->

**Launcher unavailable:** On the first refusal or failure, do not retry; send a separate message before the next tool call: "Context loading did not run; I'll read the existing project context directly." Read existing PRODUCT.md and DESIGN.md directly, follow steps 2 and 3 (reading `reference/craft-floor.md` before any edit), and continue with permitted tools.

## Commands

| Command | Playbook |
|---|---|
| `shape` | [Plan architecture and design before code, then enter new-work](reference/shape.md) |
| `init` | [Capture PRODUCT.md (alias: teach)](reference/init.md) |
| `document` | [Generate DESIGN.md from code](reference/document.md) |
| `extract` | [Extract reusable tokens and patterns](reference/extract.md) |
| `critique` | [Design review with heuristic score](reference/critique.md) |
| `audit` | [Technical quality and anti-pattern checks](reference/audit.md) |
| `polish` | [Final quality pass before shipping](reference/polish.md) |
| `distill` | [Strip to essence and remove complexity](reference/distill.md) |
| `harden` | [Production errors and edge cases](reference/harden.md) |
| `clarify` | [Improve copy, labels, and error messages](reference/clarify.md) |
| `optimize` | [Diagnose and fix performance](reference/optimize.md) |

Routing: <!-- rule:skill-routing --> With no argument, read `reference/routing.md` and present its menu (never auto-run). For workflow or command-selection questions, read `reference/routing.md#workflow-questions`. Otherwise treat the request as general work: missing PRODUCT.md routes new surfaces through `init` then `new-work`, while narrow refinements proceed on incumbent code and offer `init` afterward. Resume after `init` without rerunning `context`.

Utilities: `{{scripts_path}}/impeccable pin <pin|unpin> <command>` creates or removes a standalone shortcut (relay stderr on error). For `hooks`, `foundations`, or `doctor` (including questions about stale artifacts), load `reference/<name>.md`. <!-- rule:skill-doctor-route --> Never repair `CONTEXT_STALE` drift as a side effect of normal work (items marked `auto` fix on write). <!-- rule:skill-drift-not-a-side-quest -->
