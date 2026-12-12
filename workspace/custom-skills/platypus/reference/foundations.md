# /platypus foundations

Walk the user through the **17 production-readiness foundations** every shipped backend project needs, fixing one at a time. This is an operational roadmap, not a feature build or redesign.

## Without an Argument: The Roadmap

```bash
workspace/custom-skills/platypus/scripts/platypus foundations
```

This scans the repository offline (plus daily cached registry/site checks when applicable) and prints a count, the **Next up** failing item with why it matters, and every checked item (`✓` in place, `✗` failing, `·` not checked because the project gives no signal or needs network/deploy evidence). Pass a path for a single app in a monorepo.

Relay the count and the **Next up** item in 2–3 sentences and offer to fix it. List other `✗` items by name in one line. Do not explain `·` items unless asked. If it prints `Nothing to check yet`, say so and stop. If `secrets-out-of-repo` fails, never repeat or quote any secret value.

## With an ID: Fix That One Item

`/platypus foundations <id>` fixes one item. Read what "done" means below, inspect the project for the smallest idiomatic change, apply it in the project's stack, then re-run:
```bash
workspace/custom-skills/platypus/scripts/platypus foundations --json --recheck
```
Confirm `items["<id>"]` is `"checked"`, report it in one line, and name the new Next up. If it stays `"failing"`, fix what the check still misses without gaming it with a stub. Ask before anything needing user input (credentials, external accounts, hosting domains, security email).

## What "Done" Means (17 Backend Foundations)

- **secrets-out-of-repo**: No tracked file holds private keys, token formats, URLs with embedded passwords, or real secret values under secret-named keys (`KEY`, `SECRET`, `TOKEN`, `PASSWORD`, `PWD`, `CREDENTIAL`, `PRIVATE`). Example/sample/template env files do not fail. Move real secrets to untracked `.env` or secret managers and remind the user to rotate exposed credentials.
- **https-enforced**: Deployed site redirects `http://` to `https://` and sends `Strict-Transport-Security` with `max-age` >= `15552000`.
- **certificate-renews**: TLS certificate has >= `14` days remaining.
- **health-endpoints**: Service exposes liveness/readiness health endpoints (e.g., `/healthz`, `/readyz`, `/health`, or recognized healthcheck module/route) with bounded dependency checks on readiness.
- **structured-logging**: Service configures a structured JSON logger (`pino`, `winston`, `bunyan`, `structlog`, `slog`, `tracing`, `loguru`, etc.) rather than relying solely on unstructured `console.log` / `print`.
- **readme-runs**: `README` includes working install and run commands matching actual package scripts or standard runtime invocations (`cargo run`, `go run`, `uvicorn`, `docker compose up`, etc.).
- **ci-runs-tests**: CI workflow runs automated tests on push or pull request (not only lint/build/install).
- **real-packages**: Every direct dependency declared in `package.json` resolves on npm (catches hallucinated/slopsquatted package names or missing private registry config in `.npmrc`).
- **dependency-scanning**: Dependabot (`.github/dependabot.yml`) or Renovate is configured for the project's ecosystems.
- **security-headers**: Public HTTP responses send `X-Content-Type-Options: nosniff`, `Referrer-Policy`, and `X-Frame-Options` or CSP `frame-ancestors`.
- **email-authentication**: Domain publishes SPF (`v=spf1`) and DMARC (`_dmarc` `v=DMARC1`) DNS records when sending mail.
- **security-txt**: `/.well-known/security.txt` serves plain text with a valid `Contact:` line (ask the user for the address).
- **error-tracking**: Backend error-tracking / APM SDK (`@sentry/node`, `sentry-sdk`, `dd-trace`, `@opentelemetry/sdk-node`, `bugsnag`, `rollbar`, etc.) is installed and initialized at startup from env config.
- **reversible-migrations**: Every migration has a reversible down step (`down` export, `downgrade()`, `.down.sql` twin beside `.up.sql`, `def change`/`def down`, etc.).
- **no-giant-files**: No hand-written source file exceeds `1,000` lines; split along domain/module seams without altering behavior.
- **current-dependencies**: Direct dependencies stay within one major version (minor on `0.x`) of latest; upgrade incrementally and run tests after each.
- **infrastructure-as-code**: Deployment/runtime configuration lives in repo (`Dockerfile`, `Containerfile`, `docker-compose*`, Terraform, `wrangler.toml`, `fly.toml`, etc.).
