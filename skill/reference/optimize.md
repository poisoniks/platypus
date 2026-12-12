# Backend Performance & Cost Optimization

Performance work starts with measurement. Profile or inspect `EXPLAIN` plans to find the real bottleneck for THIS service, fix the highest-impact cause, then measure again.

## 1. Measure First

Collect concrete evidence before touching code:
- **Database:** Slow query logs, `pg_stat_statements`, and `EXPLAIN (ANALYZE, BUFFERS)` on slow endpoints (look for `Seq Scan`, high `shared read` blocks, nested-loop row explosions, or sort spills).
- **Application / Runtime:** Endpoint p50/p95/p99 latency breakdown (DB vs. serialization vs. downstream HTTP), event-loop lag, CPU/memory flamegraphs, and GC pauses.
- **Network & Payloads:** DB round-trips per request, cache hit rates, response payload byte sizes, and external fan-out concurrency.

Never optimize without a baseline metric or query plan.

## 2. Database & Query Optimization

- **Eliminate N+1 Queries (`query-in-loop`):** Replace queries inside `for`/`map`/`await` loops with SQL `JOIN`s, `WHERE id = ANY($1)` / `IN (...)` batching, ORM eager loading, or request-scoped DataLoaders.
- **Fix Missing & Misordered Indexes:** Add indexes on FKs (`unindexed-foreign-key`) and match composite index column order to equality predicates before range/sort columns. Use covering (`INCLUDE`) or partial indexes (`WHERE status = 'active'`) to turn table scans into index-only scans.
- **Bound & Paginate (`unbounded-select`):** Replace `SELECT *` and deep `OFFSET` scans with explicit column projections and keyset/cursor pagination (`WHERE (created_at, id) < ($1, $2) ORDER BY created_at DESC, id DESC LIMIT $3`).
- **Batch Writes & Pools:** Batch bulk inserts/upserts instead of single-row round trips; size connection pools appropriately (using PgBouncer/poolers for serverless/high-concurrency fleets) and set `statement_timeout`.

## 3. Caching & Stampede Prevention

- Add Redis or in-memory read-through caching only after query/index fixes, for genuinely hot, expensive, or read-heavy data.
- Define an explicit **invalidation strategy** (event-driven invalidation or bounded TTL) and prevent **cache stampedes** with singleflight/request coalescing, jittered TTLs, or stale-while-revalidate.
- Use HTTP caching headers (`ETag`, `Cache-Control`, `304 Not Modified`) on cacheable read endpoints where safe.

## 4. Runtime, Async & Serialization Hot Paths

- **Unblock Async Event Loops (`blocking-io-in-async`):** Move synchronous file reads (`readFileSync`), heavy crypto/hashing, compression, or regex-heavy parsing off request loops into async APIs or worker threads/pools.
- **Stream Large Payloads:** Stream CSV/NDJSON exports, file uploads, and large proxy responses rather than buffering hundreds of megabytes in heap.
- **Concurrency & Compression:** Parallelize independent downstream calls with bounded concurrency (`Promise.all` with semaphore/concurrency cap, `asyncio.Semaphore`) and enable `gzip`/`brotli` compression on large JSON responses.

**Avoid:**
- Caching broken N+1 queries instead of fixing the query.
- Adding speculative indexes on low-cardinality columns or write-heavy tables without checking write amplification.
- Breaking consistency guarantees or tenant isolation for a micro-optimization.

## Verify Improvements

Compare before/after numbers under realistic data volume:
- Query count per request and `EXPLAIN (ANALYZE, BUFFERS)` execution time / buffer reads.
- p95/p99 latency, memory footprint, and throughput under load.
- Full test suite passing with zero regressions.

Hand off to `{{command_prefix}}platypus polish` for the final pre-ship pass when ready.
