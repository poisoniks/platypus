DROP TABLE legacy_sessions; -- expect: unsafe-destructive-migration

ALTER TABLE users DROP COLUMN legacy_token; -- expect: unsafe-destructive-migration

ALTER TABLE orders ADD COLUMN tenant_id UUID NOT NULL; -- expect: unsafe-destructive-migration

ALTER TABLE invoices ALTER COLUMN total_cents TYPE BIGINT; -- expect: unsafe-destructive-migration

CREATE INDEX idx_orders_customer ON orders (customer_id); -- expect: unsafe-destructive-migration
