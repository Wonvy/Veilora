CREATE TABLE products (
  id INTEGER PRIMARY KEY, store_id INTEGER NOT NULL DEFAULT 1 REFERENCES stores(id),
  kind TEXT NOT NULL CHECK (kind IN ('single','stock')), type TEXT NOT NULL, code TEXT UNIQUE COLLATE NOCASE,
  name TEXT NOT NULL, name_key TEXT NOT NULL, size TEXT NOT NULL, color TEXT NOT NULL,
  rentable INTEGER NOT NULL, sellable INTEGER NOT NULL, rent_price INTEGER NOT NULL, sale_price INTEGER NOT NULL,
  deposit INTEGER NOT NULL, cost INTEGER NOT NULL, qty INTEGER NOT NULL DEFAULT 0 CHECK (qty >= 0), low_stock INTEGER NOT NULL,
  state TEXT NOT NULL, notes TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1, created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);
CREATE TABLE photos (
  id INTEGER PRIMARY KEY AUTOINCREMENT, product_id INTEGER NOT NULL REFERENCES products(id), mime TEXT NOT NULL,
  sort INTEGER NOT NULL DEFAULT 1, thumb BLOB NOT NULL, full BLOB NOT NULL
);
CREATE INDEX photos_product ON photos(product_id);
CREATE TABLE orders (
  id INTEGER PRIMARY KEY, store_id INTEGER NOT NULL DEFAULT 1 REFERENCES stores(id), no TEXT NOT NULL UNIQUE,
  customer_id INTEGER NOT NULL REFERENCES customers(id), status TEXT NOT NULL DEFAULT 'booked',
  event_date TEXT, pickup_date TEXT, return_date TEXT, deposit INTEGER NOT NULL DEFAULT 0, discount INTEGER NOT NULL DEFAULT 0,
  due INTEGER NOT NULL DEFAULT 0, paid INTEGER NOT NULL DEFAULT 0, held INTEGER NOT NULL DEFAULT 0, notes TEXT NOT NULL DEFAULT '',
  version INTEGER NOT NULL DEFAULT 1, created_by INTEGER REFERENCES users(id), created_at TEXT NOT NULL, updated_at TEXT NOT NULL, cancelled_at TEXT
);
CREATE INDEX orders_customer ON orders(customer_id);
CREATE INDEX orders_status ON orders(status);
CREATE TABLE order_items (
  id INTEGER PRIMARY KEY, order_id INTEGER NOT NULL REFERENCES orders(id), product_id INTEGER NOT NULL REFERENCES products(id),
  mode TEXT NOT NULL CHECK (mode IN ('rent','sale')), qty INTEGER NOT NULL CHECK (qty > 0), price INTEGER NOT NULL, status TEXT NOT NULL,
  block_from TEXT, block_to TEXT, out_at TEXT, returned_at TEXT, condition TEXT, return_note TEXT NOT NULL DEFAULT ''
);
CREATE INDEX items_order ON order_items(order_id);
CREATE INDEX items_product ON order_items(product_id, status);
CREATE TABLE payments (
  id INTEGER PRIMARY KEY, order_id INTEGER NOT NULL REFERENCES orders(id), type TEXT NOT NULL, amount INTEGER NOT NULL CHECK (amount > 0),
  method TEXT NOT NULL, note TEXT NOT NULL DEFAULT '', user_id INTEGER REFERENCES users(id), created_at TEXT NOT NULL, voided_at TEXT, voided_by INTEGER
);
CREATE INDEX payments_order ON payments(order_id);
CREATE TABLE charges (
  id INTEGER PRIMARY KEY, order_id INTEGER NOT NULL REFERENCES orders(id), type TEXT NOT NULL, amount INTEGER NOT NULL CHECK (amount > 0),
  note TEXT NOT NULL DEFAULT '', user_id INTEGER REFERENCES users(id), created_at TEXT NOT NULL, voided_at TEXT, voided_by INTEGER
);
CREATE INDEX charges_order ON charges(order_id);
CREATE TABLE stock_moves (
  id INTEGER PRIMARY KEY, product_id INTEGER NOT NULL REFERENCES products(id), delta INTEGER NOT NULL, reason TEXT NOT NULL,
  order_id INTEGER REFERENCES orders(id), user_id INTEGER REFERENCES users(id), note TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL
);
CREATE INDEX moves_product ON stock_moves(product_id);
CREATE TABLE rewards (
  id INTEGER PRIMARY KEY, order_id INTEGER NOT NULL UNIQUE REFERENCES orders(id), customer_id INTEGER NOT NULL REFERENCES customers(id),
  referrer_id INTEGER NOT NULL REFERENCES customers(id), mode TEXT NOT NULL, rate REAL NOT NULL, amount INTEGER NOT NULL,
  created_at TEXT NOT NULL, paid_at TEXT, paid_by INTEGER, revoked_at TEXT
);
CREATE INDEX rewards_referrer ON rewards(referrer_id);
CREATE TABLE appointments (
  id INTEGER PRIMARY KEY, customer_id INTEGER NOT NULL REFERENCES customers(id), type TEXT NOT NULL, date TEXT NOT NULL, time TEXT NOT NULL DEFAULT '',
  note TEXT NOT NULL DEFAULT '', status TEXT NOT NULL DEFAULT 'booked', user_id INTEGER REFERENCES users(id), created_at TEXT NOT NULL
);
CREATE INDEX appointments_date ON appointments(date);
CREATE INDEX appointments_customer ON appointments(customer_id);
