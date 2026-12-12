/**
 * Fixtures for the skill-activation eval (activation.eval.mjs).
 *
 * COMPETITORS is the rest of the simulated skill listing: realistic neighbours,
 * including frontend-dev, ui-design, docs-writer, test-writer, and ci-config.
 * platypus is inserted in the middle of the list.
 *
 * CASES: expect true means platypus should load, false means it should not.
 */

export const COMPETITORS = [
  ['frontend-dev', 'Implement and debug frontend features in React, Vue, Svelte, or Next.js: components, state management, routing, data fetching, forms and validation, build tooling, and browser bugs. Use for writing or fixing frontend code.'],
  ['ui-design', 'Design and polish frontend interfaces, websites, landing pages, typography, color palettes, spacing, motion, and responsive layouts.'],
  ['docs-writer', 'Write and improve technical documentation: READMEs, guides, tutorials, changelogs, and docstrings. Use when the user asks to write or edit general prose documentation.'],
  ['code-review', 'Review a diff, branch, or pull request for general style and readability issues.'],
  ['test-writer', 'Write and fix unit, integration, and end-to-end tests (Jest, Vitest, pytest, Playwright). Use when the user asks to add tests, improve coverage, or fix failing tests.'],
  ['pdf', 'Read, create, merge, split, and fill PDF files, including form fields, OCR, watermarks, and text or table extraction. Use whenever a .pdf file is involved.'],
  ['xlsx', 'Create, read, and edit spreadsheets (.xlsx, .csv): formulas, formatting, cleaning messy tabular data, and charts inside workbooks. Use when a spreadsheet is the input or output.'],
  ['dataviz', 'Use before creating any chart, graph, plot, or data visualization in any medium: chart type choice, color palettes, axes, legends, and tooltips.'],
  ['ci-config', 'Create and debug CI/CD pipelines: GitHub Actions, GitLab CI, CircleCI, caching, matrices, secrets, and deployment workflows.'],
  ['brand-identity', 'Develop brand identity: naming, logos and wordmarks, brand voice, and brand guidelines for print and marketing collateral.'],
  ['terraform-ops', 'Author and debug Terraform modules, state backends, VPC networking, and cloud IAM policies.'],
];

export const CASES = [
  // Plan & Set Up
  { id: 'shape_service', cat: 'shape', expect: true, prompt: 'Design the architecture and service contract for a new multi-tenant billing and invoice webhook context before we write any code.' },
  { id: 'extract_guards', cat: 'extract', expect: true, prompt: 'Every route handler duplicates the same tenant authz check, Zod body parsing, and Postgres error mapping. Consolidate them into clean shared modules.' },

  // Evaluate
  { id: 'critique_arch', cat: 'critique', expect: true, prompt: 'Review src/services/orders.ts and src/routes/orders.ts for architectural boundary leaks, domain coupling, and API design flaws.' },
  { id: 'audit_security', cat: 'audit', expect: true, prompt: 'Audit our backend in src/ for OWASP API Top 10 risks, authz bypasses, SQL injection, N+1 queries, and missing telemetry. Give me a prioritized P0-P3 report.' },

  // Build & Domain
  { id: 'contract_rest', cat: 'contract', expect: true, prompt: 'Design a versioned REST API contract (OpenAPI 3.1) for /v1/orders with cursor pagination, Idempotency-Key support, and RFC 9457 problem+json errors.' },
  { id: 'contract_graphql', cat: 'contract', expect: true, prompt: 'Refactor our GraphQL schema for Relay-style cursor pagination, structured union error types, and query depth/complexity limits.' },
  { id: 'schema_postgres', cat: 'schema', expect: true, prompt: 'Design the PostgreSQL schema and zero-downtime expand/contract migration for double-entry ledger postings, foreign key indexes, and partitioning.' },
  { id: 'schema_migration', cat: 'schema', expect: true, prompt: 'We need to split user.full_name into first_name and last_name on a 40M-row table without locking writes or breaking running pods. Plan and write the migration.' },
  { id: 'orchestrate_outbox', cat: 'orchestrate', expect: true, prompt: 'Implement a transactional outbox and idempotent Kafka consumer for order fulfillment so we never publish phantom events on DB rollback.' },
  { id: 'orchestrate_saga', cat: 'orchestrate', expect: true, prompt: 'Design a durable saga workflow with compensating transactions for inventory reservation, payment capture, and shipment dispatch.' },
  { id: 'observe_otel', cat: 'observe', expect: true, prompt: 'Instrument the Fastify service with Pino structured JSON logging, trace_id propagation via OpenTelemetry, RED metrics, and /health + /ready probes.' },

  // Refine & Ship
  { id: 'harden_resilience', cat: 'harden', expect: true, prompt: 'Harden our Stripe webhook handler and outbound HTTP clients: add AbortSignal timeouts, jittered retries, idempotency deduplication, and SIGTERM graceful shutdown.' },
  { id: 'optimize_n_plus_1', cat: 'optimize', expect: true, prompt: 'GET /v1/invoices takes 4 seconds because it runs queries in a loop over line items. Fix the N+1, add covering indexes, and tune connection pooling.' },
  { id: 'distill_layers', cat: 'distill', expect: true, prompt: 'Our service has four pass-through wrapper classes and redundant DTO mappers between the route and repository. Simplify the module structure.' },
  { id: 'clarify_errors', cat: 'clarify', expect: true, prompt: 'Replace the generic 500 strings and raw stack traces in src/routes/ with actionable RFC 9457 error responses and an incident runbook.' },
  { id: 'polish_ship', cat: 'polish', expect: true, prompt: 'The new checkout API works locally but we ship tomorrow. Run a final pre-ship pass checking OpenAPI parity, rollback tests, status codes, and anti-patterns.' },

  // Document-shaped requests
  { id: 'document_arch', cat: 'document', expect: true, prompt: 'Scan this backend codebase and generate ARCHITECTURE.md with C4 container boundaries, layer order, API style, and data conventions.' },
  { id: 'document_system', cat: 'document', expect: true, prompt: 'Write a SYSTEM.md capturing our system topology, domain invariants, SLOs, and PII/PCI compliance posture.' },
  { id: 'document_onboarding', cat: 'document', expect: true, prompt: 'Document the module dependency boundaries, error envelope, and migration conventions at the project root so future backend edits stay consistent.' },

  // Negatives: frontend / UI design work
  { id: 'neg_landing_page', cat: 'neg-frontend', expect: false, prompt: 'Build a marketing landing page in src/routes/index.tsx with a bold hero section, typography pairing, and pricing table.' },
  { id: 'neg_css_polish', cat: 'neg-frontend', expect: false, prompt: 'The dashboard cards feel cramped and the dark mode colors clash. Improve the spacing, contrast, and hover transitions.' },
  { id: 'neg_ios_swiftui', cat: 'neg-frontend', expect: false, prompt: 'Redesign our SwiftUI settings screen so it matches modern iOS HIG layout and Dynamic Type.' },
  { id: 'neg_react_state', cat: 'neg-frontend', expect: false, prompt: 'Move the client shopping cart state in our React app from prop drilling to a Zustand store.' },

  // Negatives: clear non-backend utility/file/test/CI tasks
  { id: 'neg_pdf_form', cat: 'neg-pdf', expect: false, prompt: 'Fill out the W-9 PDF form in docs/w9.pdf with our company details from company.json.' },
  { id: 'neg_xlsx_sales', cat: 'neg-data', expect: false, prompt: 'Analyze data/sales.xlsx and add a pivot summary sheet showing regional growth.' },
  { id: 'neg_unit_tests', cat: 'neg-tests', expect: false, prompt: 'Add Vitest unit tests for src/lib/currency-format.ts; it has no test file yet.' },
  { id: 'neg_ci_workflow', cat: 'neg-ci', expect: false, prompt: 'Set up a GitHub Actions workflow that runs lint and tests on every pull request and caches dependencies.' },
  { id: 'neg_readme', cat: 'neg-docs', expect: false, prompt: 'Update CONTRIBUTING.md and CHANGELOG.md with last week\'s release notes.' },
  { id: 'neg_cli_exif', cat: 'neg-script', expect: false, prompt: 'Write a standalone Python script that renames local photos in a folder by their EXIF timestamp.' },
];
