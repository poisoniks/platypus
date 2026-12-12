# Platypus CLI

Platypus brings backend architecture, API, data, and systems engineering fluency to AI coding agents. This CLI installs the Platypus skill into your coding agent, and its static detector scans project files for deterministic anti-patterns.

The npm package is a small launcher. It runs the `platypus` engine binary for your platform, installed alongside it as an optional dependency (`@poisoniks/platypus-cli-<os>-<arch>`), and falls back to a per-user cache or a one-time download when that package is missing.

## Quick Start

```bash
# Set up: installs skills into your AI harness (Claude, Cursor, Gemini, etc.). No account needed.
npx @poisoniks/platypus install

# Non-interactive install for a specific scope
npx @poisoniks/platypus install -y --providers=claude,codex --scope=project

# First command to run inside your AI harness
/platypus init

# Update skills to the latest version
npx @poisoniks/platypus update

# Install or update skills without hook manifests
npx @poisoniks/platypus install --no-hooks

# Link skills from a Git submodule checkout
npx @poisoniks/platypus link --source=.platypus --providers=claude,cursor

# List all available commands
npx @poisoniks/platypus help

# Scan files or directories for anti-patterns
npx @poisoniks/platypus detect src/

# JSON output for CI/tooling
npx @poisoniks/platypus detect --json src/

# GitHub Actions annotations
npx @poisoniks/platypus detect --github src/

# SARIF 2.1.0 for GitHub code scanning, GitLab, or Azure DevOps
npx @poisoniks/platypus detect --sarif src/ > platypus.sarif

# Catalog of detector rules (no scan)
npx @poisoniks/platypus detect --list-rules
# Inline ignore comments that no longer waive a finding
npx @poisoniks/platypus detect --report-unused-ignores src/
```

Upload that log with `github/codeql-action/upload-sarif` (`sarif_file: platypus.sarif`, and `category: platypus` so it sits beside CodeQL); the job needs `security-events: write`. Write it with `npx @poisoniks/platypus detect --sarif src/ > platypus.sarif || test $? -eq 2` so findings (exit `2`) still upload while an unscannable target (exit `1`) fails the step; that log also says `executionSuccessful: false`. A clean scan still writes a log with an empty `results` array, which is what closes alerts that were fixed. `partialFingerprints.primaryLocationLineHash` is left unset; the upload action fills it.

`npx @poisoniks/platypus skills <command>` is the legacy namespace and still works.

## Exit Codes

- `0`: scan completed with no primary findings (advisories may still be listed)
- `1`: at least one requested target could not be scanned
- `2`: scan completed with primary findings

Operational failure takes precedence when a multi-target scan is partial. In JSON mode, stdout remains a findings array and diagnostics are written to stderr. With `--github`, stdout is one GitHub Actions annotation per finding; GitHub displays at most 10 annotations of each type per step and 50 per job, and the rest stay in the log. With `--sarif`, stdout is one SARIF 2.1.0 log, including a clean scan.

## Options

```
platypus detect [options] [file-or-dir...]

  --json        Output findings as JSON
  --github      Write GitHub Actions annotations for each finding
  --sarif       Write a SARIF 2.1.0 log for code scanning
  --list-rules  Print the detector rule catalog and exit
  --report-unused-ignores
                Report inline ignore comments that waived no finding
  --scope       Only report rules in a given domain
  --help        Show help
```

## Requirements

- Node.js 18.19+ to run `npx @poisoniks/platypus`. The engine itself is a self-contained binary and needs no runtime; the skill installed into your harness calls it directly.
- Behind a TLS-inspecting proxy, downloads trust your OS certificate store as well as the bundled Mozilla roots. Set `SSL_CERT_FILE` or `SSL_CERT_DIR` to use a specific CA bundle instead.

Binary lookup order: `PLATYPUS_BIN`, the platform package, `~/.platypus/bin/<version>/`, then a download of the pinned version into that cache. Set `PLATYPUS_BIN` to a local build to skip all of that.

## Part of Platypus

This CLI is part of Platypus (forked from Impeccable), a cross-provider skill pack for AI-powered development tools. The full suite includes 15 commands for Claude, Cursor, GitHub Copilot, Gemini, Codex, Hermes Agent, Veto, and more.

## License

[Apache 2.0](https://github.com/poisoniks/platypus/blob/main/LICENSE)
