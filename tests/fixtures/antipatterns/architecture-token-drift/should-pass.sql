CREATE TABLE payments (
  id UUID PRIMARY KEY,
  amount_cents BIGINT NOT NULL
);

SELECT id, amount_cents FROM payments WHERE id > $1 ORDER BY id LIMIT 20;
