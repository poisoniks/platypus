---
topology: monolith
---

# Service A Architecture

## Containers & Module Boundaries
`src/server.ts` serves orders.

## Domain Model & Data Ownership
Local SQLite store.

## API & Event Contracts
GET `/health`.
