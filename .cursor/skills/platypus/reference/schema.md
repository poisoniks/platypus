# Schema & Zero-Downtime Migrations

Design relational/document schemas, constraints, indexes, and zero-downtime migrations that preserve data integrity under live traffic.

Read `ARCHITECTURE.md` (`data.primaryStore`, `data.idFormat`, `data.migrations`) and existing schema/migration files before proposing DDL.

## 1. Data Types & Relational Integrity

- **Primary Keys:** Use `BIGINT GENERATED ALWAYS AS IDENTITY` for internal high-volume tables, or `UUIDv7` / `ULID` (time-ordered, B-tree friendly) when distributed/opaque IDs are required. Avoid random UUIDv4 primary keys on hot append tables where B-tree page splits matter.
- **Money & Decimals:** Store currency in `NUMERIC(p, s)` or integer minor units (`BIGINT` cents + `currency_code CHAR(3)`), never binary `FLOAT`, `REAL`, or `DOUBLE PRECISION` (`float-monetary-column`).
- **Timestamps & Strings:** Always use `TIMESTAMPTZ` (UTC), never naive `TIMESTAMP`. Prefer `TEXT` with `CHECK (char_length(col) <= N)` over arbitrary `VARCHAR(N)` in PostgreSQL.
- **Constraints at the DB Layer:** Enforce `NOT NULL`, `UNIQUE` (`NULLS NOT DISTINCT` on PG15+ when one null is desired), `CHECK` constraints (`price > 0`, valid state enums), and `FOREIGN KEY` constraints with explicit `ON DELETE` (`RESTRICT`/`CASCADE`/`SET NULL`) rather than trusting application checks alone.
- **Normalize First:** Model to 3NF to eliminate update anomalies; denormalize or add JSONB/materialized projections only for measured read bottlenecks.

## 2. Indexing Strategy

- **Index Every Foreign Key (`unindexed-foreign-key`):** PostgreSQL does not auto-index referencing FK columns; add explicit B-tree indexes to avoid sequential scans on joins and parent deletes.
- **Composite Index Column Order:** Put equality (`=`) and high-selectivity columns first, range/sort (`>`, `<`, `ORDER BY`) columns last (leftmost-prefix rule).
- **Covering & Partial Indexes:** Use `INCLUDE (col1, col2)` for index-only scans on hot reads, `WHERE deleted_at IS NULL` / `WHERE status = 'pending'` partial indexes to shrink index size, `LOWER(email)` expression indexes for case-insensitive lookups, and `GIN` on `JSONB` / full-text vectors.

## 3. Zero-Downtime Expand-and-Contract Migrations

Never ship destructive DDL (`DROP TABLE`, `DROP COLUMN`, `ALTER COLUMN TYPE`, `RENAME COLUMN`) in a single deploy while older application pods still read or write the old shape (`unsafe-destructive-migration`).

Use the 3-phase **Expand -> Migrate -> Contract** rollout:
1. **Expand (backward compatible):** Add new nullable columns or new tables; deploy dual-write/backfill-tolerant code.
2. **Backfill & Validate:** Backfill in bounded batches (`LIMIT 10000` with short sleeps and keyset cursor `WHERE id > last_id`) so replication lag and locks stay flat. Add `CHECK (col IS NOT NULL) NOT VALID`, then run `ALTER TABLE ... VALIDATE CONSTRAINT ...` (takes `SHARE UPDATE EXCLUSIVE`, does not block reads/writes).
3. **Contract (after old code drains):** Drop obsolete triggers, columns, or tables in a separate follow-up migration.

Lock & operational safety checklist:
- Wrap online index creation in `CREATE INDEX CONCURRENTLY` / `DROP INDEX CONCURRENTLY` (outside a transaction block in Postgres).
- Guard DDL migrations with `SET lock_timeout = '3s'` and `SET statement_timeout = '30s'` so a stalled lock fails fast instead of queuing production traffic behind `ACCESS EXCLUSIVE`.
- Include an explicit, tested **down / rollback** migration (`down.sql`, `downgrade()`, or `down()`) for reversible schema changes.

## 4. Partitioning & Scale

Consider declarative `RANGE` (time-series/logs), `LIST`, or `HASH` partitioning only when tables exceed tens/hundreds of millions of rows or require fast retention drops (`DROP TABLE partition` instead of massive `DELETE`). Ensure queries filter on the partition key and primary/unique keys include it.
