# Oracle Fixture System

<!-- platypus:system-schema 1 -->

## Topology

modular-monolith

## Stack
Node.js, TypeScript, Express, Postgres.

## System Purpose & Domain Invariants
A fixture backend API the oracle harness uses to pin helper-script behavior.

## Consumers & Actors
- Web client and webhook producers.

## SLOs & Scale Envelope
- p99 read latency under 120ms.

## Compliance & Data Classification
PII isolated to billing and accounts schemas.
