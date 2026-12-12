CREATE TABLE IF NOT EXISTS webhook_events (
  id UUID PRIMARY KEY,
  received_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE orders ADD COLUMN IF NOT EXISTS tenant_id UUID;

ALTER TABLE orders ADD COLUMN status TEXT NOT NULL DEFAULT 'pending';

CREATE INDEX CONCURRENTLY IF NOT EXISTS idx_orders_customer ON orders (customer_id);

-- platypus-disable-next-line unsafe-destructive-migration: approved cleanup after 30d soak
DROP TABLE deprecated_tmp_cache;
