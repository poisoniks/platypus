-- platypus-disable unsafe-destructive-migration
DROP TABLE legacy_items;
-- platypus-disable swallowed-error
SELECT id FROM orders LIMIT 10;
