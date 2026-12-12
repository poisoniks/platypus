---
name: Orders Service
topology: modular-monolith
layers:
  order: [domain, application, infrastructure, transport]
---

# Orders Service

## Containers & Module Boundaries
Domain must never import application, infrastructure, or transport.
