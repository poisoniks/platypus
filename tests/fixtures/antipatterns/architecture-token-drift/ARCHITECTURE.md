---
name: Payments API
topology: modular-monolith
api:
  style: rest
  pagination: cursor
  errorEnvelope: rfc9457
data:
  primaryStore: postgresql
  idFormat: uuidv7
observability:
  logging: pino-json
resilience:
  defaultTimeoutMs: 5000
---

# Payments API
