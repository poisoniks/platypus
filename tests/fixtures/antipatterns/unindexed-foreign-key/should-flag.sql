CREATE TABLE orders (
  id UUID PRIMARY KEY,
  customer_id UUID NOT NULL REFERENCES customers(id) -- expect: unindexed-foreign-key
);

CREATE TABLE order_items (
  id UUID PRIMARY KEY,
  order_id UUID NOT NULL,
  FOREIGN KEY (order_id) REFERENCES orders(id) -- expect: unindexed-foreign-key
);
