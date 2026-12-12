# API & Event Contract Design

Design or refactor REST, GraphQL, gRPC/Protobuf, and Webhook contracts so external and internal consumers get predictable schemas, safe evolution, and clear failure semantics.

Read `ARCHITECTURE.md` (`api.style`, `api.versioning`, `api.pagination`, `api.errorEnvelope`) and existing specs (`openapi.*`, `*.graphql`, `*.proto`) before editing. Match the project's established conventions unless refactoring the contract explicitly.

## 1. Boundary & Resource Modeling

- **REST:** Model plural resource nouns (`/v1/orders`, `/v1/orders/{id}/items`), keep nesting to `<= 2` levels, map verbs to HTTP methods (`GET` safe/idempotent, `POST` create/non-idempotent action, `PUT` full replace, `PATCH` partial merge, `DELETE` idempotent delete), and return exact status codes (`200`, `201` + `Location`, `204`, `400`, `401`, `403`, `404`, `409`, `422`, `429`).
- **GraphQL:** Schema-first SDL; distinct input types per mutation; return structured union/payload errors (`userErrors`) instead of overloading top-level `errors` for domain validation; enforce query depth and complexity limits; pair every nested relation with a DataLoader to prevent N+1 resolution.
- **gRPC / Protobuf:** Reserve removed field numbers and names (`reserved 4, 7;`), keep all new fields optional/additive, map domain failures to canonical gRPC status codes (`INVALID_ARGUMENT`, `NOT_FOUND`, `ALREADY_EXISTS`, `PERMISSION_DENIED`, `FAILED_PRECONDITION`, `UNAVAILABLE`) with `google.rpc.ErrorInfo` details.
- **Webhooks:** Include immutable `event_id`, `event_type`, `occurred_at` (RFC 3339), `api_version`, and minimal payload (or thin notification + fetch); sign every delivery with HMAC-SHA256 + timestamp header and reject stale timestamps (`> 5m`) to stop replay attacks.

## 2. Pagination, Filtering & Bounds

- Never ship an unpaginated collection endpoint (`unpaginated-collection-endpoint`).
- Default to **cursor/keyset pagination** (`limit`, `cursor`/`after`, returning `items`, `next_cursor`, `has_more`) for feeds, logs, and growing tables; allow bounded offset pagination only when `ARCHITECTURE.md` pins `offset` for small finite admin tables.
- Enforce server-side `defaultLimit` (e.g., `20`) and hard `maxLimit` (e.g., `100`), rejecting out-of-range values with `422`.
- Reject unknown query/filter/sort fields using an explicit allowlist rather than passing user keys straight into ORM queries (`mass-assignment-unguarded`).

## 3. Error Envelopes & Idempotency

- Standardize HTTP error bodies on **RFC 9457 (`application/problem+json`)** unless `ARCHITECTURE.md` specifies `custom` or `graphql-errors`:
  ```json
  {
    "type": "https://api.example.com/problems/insufficient-funds",
    "title": "Insufficient account balance",
    "status": 422,
    "detail": "Available balance is 1200 minor units; requested capture is 2500.",
    "instance": "/v1/payments/pay_01J.../capture",
    "code": "INSUFFICIENT_FUNDS",
    "request_id": "req_01J..."
  }
  ```
- Never leak stack traces, SQL queries, or internal hostnames in error payloads (`exposed-stack-trace`).
- Support `Idempotency-Key` on unsafe state-mutating `POST` endpoints (payments, orders, transfers): store `(caller_scope, key, request_hash, status, response_body)`; return the cached response on exact replay, `409 Conflict` if still in-flight, and `422` if the payload hash differs.

## 4. Versioning, DTOs & Parity

- Never return raw ORM models or DB entities directly (`orm-entity-direct-return`); map through explicit request/response DTOs that hide internal columns and lazy relations.
- Keep versioning consistent (`url-prefix` `/v1/...` or `Accept` header) and ship additive changes (new optional fields, new enum handling guidance) without breaking existing clients. When deprecating fields or routes, emit `Deprecation` and `Sunset` headers and document migration timelines.
- Verify strict **spec-to-handler parity**: every route, parameter, status code, and error schema in OpenAPI/SDL/Proto matches runtime validation and tests.
