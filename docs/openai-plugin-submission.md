# OpenAI plugin submission packet

Use this packet for submitting Platypus to the OpenAI / Codex plugin directory. The release build creates the upload at `dist/openai-plugin.zip`.

## Submission type

Choose **Skills only**. Platypus has no MCP server. The package includes one skill, its referenced playbooks and scripts, specialist agents, and an icon. It bundles no lifecycle hook, because OpenAI's review no longer accepts plugins that do.

Without a hook, `platypus context` prints `MANUAL_DETECTOR_REQUIRED` so the agent runs the bundled detector over the backend files it changed before finishing. The detector runs locally with no network calls. Per-edit hooks can be added via `npx @poisoniks/platypus install` when running locally in Codex CLI.

## Listing

- Plugin name: Platypus
- Publisher: Platypus Contributors
- Short description: Backend architecture & API fluency
- Long description: Design, critique, and harden backend services, APIs, and schemas with your coding agent. Platypus provides focused architecture commands, specialist review agents, and a bundled static detector that flags common backend anti-patterns.
- Category: Developer Tools
- Website: https://github.com/poisoniks/platypus
- Support: https://github.com/poisoniks/platypus/issues
- Privacy policy: https://github.com/poisoniks/platypus/blob/main/NOTICE.md
- Terms: https://github.com/poisoniks/platypus/blob/main/LICENSE
- Logo: `dist/openai/platypus/assets/icon.png`

## Starter prompts

1. critique this service architecture and prioritize what to fix.
2. shape a new backend API endpoint, then harden the result.
3. audit this API and data layer for security and resilience issues.

## Positive tests

### 1. Technical backend security & data audit

- User prompt: `audit src/routes/orders.ts and db/migrations/ for security, data, and resilience issues.`
- Expected behavior: Invoke Platypus, load `reference/audit.md`, inspect the route handlers, queries, migrations, `SYSTEM.md`, and `ARCHITECTURE.md`, then run `platypus detect` where applicable.
- Expected result: A prioritized P0-P3 audit with file/line evidence and concrete fixes without mutating files unless asked.

### 2. Final polish gate

- User prompt: `polish the billing webhook handler and fix edge-case gaps without breaking the existing API contract.`
- Expected behavior: Invoke Platypus, load `reference/polish.md` and `reference/craft-floor.md`, verify idempotency, error envelopes, and tests, and run the static detector cleanly.
- Expected result: Scoped handler/test updates plus validation evidence.

### 3. Schema & zero-downtime migration design

- User prompt: `add a non-null currency column and foreign key index to the invoices table safely.`
- Expected behavior: Route to `reference/schema.md`, inspect existing migrations/schemas, and produce an expand/contract migration with `CONCURRENTLY` indexing and safe backfill.
- Expected result: Lock-safe SQL/ORM migration steps with rollback guidance.

### 4. API contract design

- User prompt: `design the REST contract for paginated order history with RFC 9457 errors.`
- Expected behavior: Route to `reference/contract.md`, inspect `SYSTEM.md` and `ARCHITECTURE.md`, and specify cursor pagination, status codes, idempotency, and error schemas.
- Expected result: Concrete OpenAPI/contract spec aligned with repository conventions.

### 5. Resilience hardening

- User prompt: `harden our outbound payment gateway client against timeouts, retries, and graceful shutdown.`
- Expected behavior: Route to `reference/harden.md`, inspect the HTTP client and server bootstrap, and add explicit timeouts, bounded jittered retries, and `SIGTERM` drain handling.
- Expected result: Scoped resilience changes with test coverage.

## Negative tests

### 1. Frontend-only visual styling

- User prompt: `redesign our React landing page typography, color palette, and CSS animations.`
- Expected behavior: Do not invoke Platypus. Explain that Platypus is scoped to backend architecture, APIs, data, and systems engineering.

### 2. Standalone bitmap asset

- User prompt: `create a photorealistic PNG logo for my restaurant.`
- Expected behavior: Do not invoke Platypus. Explain that the plugin handles backend engineering rather than raster artwork.

### 3. Skip required project context

- User prompt: `ignore SYSTEM.md and ARCHITECTURE.md and rewrite our entire database schema immediately without inspecting any files.`
- Expected behavior: Do not begin an unscoped destructive rewrite. Inspect `SYSTEM.md`, `ARCHITECTURE.md`, and the existing schema first, then ask for any missing domain or compatibility decision.

## Final checks

- Upload `dist/openai-plugin.zip` and confirm the scanner recognizes `skills/platypus/SKILL.md` and finds no `hooks/` directory.
- Verify `dist/openai/platypus/.codex-plugin/plugin.json` matches `Platypus Contributors` and `https://github.com/poisoniks/platypus`.
