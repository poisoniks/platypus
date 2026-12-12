CREATE TABLE invoices (
  id UUID PRIMARY KEY,
  subtotal FLOAT NOT NULL, -- expect: float-monetary-column
  tax DOUBLE PRECISION NOT NULL, -- expect: float-monetary-column
  total_amount REAL NOT NULL -- expect: float-monetary-column
);
