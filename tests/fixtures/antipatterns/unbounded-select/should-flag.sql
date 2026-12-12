SELECT id, email FROM users WHERE status = 'active'; -- expect: unbounded-select

SELECT * FROM audit_logs ORDER BY created_at DESC; -- expect: unbounded-select
