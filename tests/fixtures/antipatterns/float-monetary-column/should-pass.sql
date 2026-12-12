CREATE TABLE invoices (
  id UUID PRIMARY KEY,
  subtotal_cents BIGINT NOT NULL,
  tax_amount NUMERIC(12, 2) NOT NULL,
  total DECIMAL(14, 4) NOT NULL,
  discount_rate FLOAT NOT NULL,
  latitude DOUBLE PRECISION NOT NULL,
  created_at TIMESTAMPTZ NOT NULL
);
