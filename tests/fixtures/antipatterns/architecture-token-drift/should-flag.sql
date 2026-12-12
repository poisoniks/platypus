CREATE TABLE payments (
  id SERIAL PRIMARY KEY, -- expect: architecture-token-drift
  amount_cents BIGINT NOT NULL
);

SELECT id, amount_cents FROM payments ORDER BY id LIMIT 20 OFFSET 40; -- expect: architecture-token-drift
