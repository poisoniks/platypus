# Platypus for Cursor

Design, review, and harden backend systems with Platypus: one skill, specialist agents, and a deterministic anti-pattern check after each edit. Invoke `/platypus polish`, `/platypus audit`, `/platypus critique`, or describe the backend work you want.

## Installation

For a project install managed by the Platypus CLI, run:

```sh
npx @poisoniks/platypus install --providers=cursor --scope=project
```

Use either that installation or the Cursor plugin, not both, to avoid duplicate skills and hooks. The plugin does not copy files into your project's `.cursor` directory. Its launcher downloads the pinned Platypus engine on first use if it is not already cached; no Node runtime is needed for the plugin itself. Agent and shell permissions remain controlled by Cursor.

## Local plugin preview

From the Platypus repository, run `bun run build`, then copy `dist/cursor-plugin` into `~/.cursor/plugins/local/platypus`. Do not overwrite an existing installation. Cursor rejects symlinks whose targets are outside its local-plugin directory, so use a real copy. Reload Cursor, then inspect Customize for the skill and four specialist agents (`platypus-documenter`, `platypus-security-reviewer`, `platypus-data-reviewer`, `platypus-finish-reviewer`), and Hooks for `postToolUse` execution. A marketplace installation with the same name takes precedence over a local preview. Local plugins are user-wide, even when testing with a separate editor profile; remove the temporary copy when finished.

Use a synthetic backend project outside the plugin directory to test context resolution.

## Verification status

Automated checks cover Cursor-provider packaging, reference links, the four backend specialist agent files, executable permissions, version drift, and hook relocation into a path containing spaces. Full non-billed regression tests and source-first/release builds validate `cursor-plugin/` packaging.

## Maintainer submission checklist

- Public repository: https://github.com/poisoniks/platypus
- Marketplace manifest: `.cursor-plugin/marketplace.json`; plugin source: `cursor-plugin/`.
- Native manifest, skill, agents, hook, logo, and license are generated from source by `bun run build:release` and kept current by the generated-output workflow. Do not hand-edit `cursor-plugin/`.
- Verify `/platypus` discovery, an installed-path `context` invocation, specialist agent discovery and handoff paths, and a real `postToolUse` hook event in Cursor.
- After merge and verification, submit the repository at https://cursor.com/marketplace/publish. Submission and publication require maintainer approval.

References: [Cursor plugins](https://cursor.com/docs/plugins), [plugin reference](https://cursor.com/docs/reference/plugins), [hooks](https://cursor.com/docs/hooks).
