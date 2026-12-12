SELECT id, email FROM users WHERE status = 'active' LIMIT 50;

SELECT id, email FROM users WHERE id = $1;

SELECT COUNT(*) FROM orders WHERE tenant_id = $1;

SELECT SUM(amount_cents) FROM payments WHERE status = 'settled';

SELECT id FROM events FETCH FIRST 25 ROWS ONLY;
