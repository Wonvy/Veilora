CREATE TABLE stores (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
INSERT INTO stores VALUES (1, 'main');
CREATE TABLE users (
  id INTEGER PRIMARY KEY, store_id INTEGER NOT NULL DEFAULT 1 REFERENCES stores(id),
  username TEXT NOT NULL UNIQUE COLLATE NOCASE, name TEXT NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('owner','manager','sales')),
  password_hash TEXT NOT NULL, active INTEGER NOT NULL DEFAULT 1, created_at TEXT NOT NULL
);
CREATE TABLE sessions (
  token_hash TEXT PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at TEXT NOT NULL, expires_at TEXT NOT NULL
);
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE assets (key TEXT PRIMARY KEY, mime TEXT NOT NULL, data BLOB NOT NULL, updated_at TEXT NOT NULL);
CREATE TABLE languages (code TEXT PRIMARY KEY, name TEXT NOT NULL, messages TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE TABLE sources (
  id INTEGER PRIMARY KEY, code TEXT, name TEXT NOT NULL UNIQUE,
  is_referral INTEGER NOT NULL DEFAULT 0, active INTEGER NOT NULL DEFAULT 1, sort INTEGER NOT NULL DEFAULT 0
);
INSERT INTO sources (code, name, is_referral, sort) VALUES
  ('douyin','抖音',0,1), ('xiaohongshu','小红书',0,2), ('meituan','美团/点评',0,3), ('wechat','微信',0,4),
  ('walkin','自然到店',0,5), ('referral','老客介绍',1,6), ('other','其他',0,7);
CREATE TABLE labels (
  id INTEGER PRIMARY KEY, kind TEXT NOT NULL CHECK (kind IN ('category','tag')),
  name TEXT NOT NULL, color TEXT NOT NULL, UNIQUE (kind, name)
);
INSERT INTO labels (kind,name,color) VALUES
  ('category','重点客户','red'), ('category','普通客户','blue'), ('category','同行合作','gray'),
  ('tag','户外婚礼','green'), ('tag','需要改衣','amber');
CREATE TABLE customers (
  id INTEGER PRIMARY KEY, store_id INTEGER NOT NULL DEFAULT 1 REFERENCES stores(id),
  name TEXT NOT NULL, name_key TEXT NOT NULL, phone TEXT NOT NULL DEFAULT '', wechat TEXT NOT NULL DEFAULT '',
  partner_name TEXT NOT NULL DEFAULT '', partner_key TEXT NOT NULL DEFAULT '',
  wedding_date TEXT, stage TEXT NOT NULL DEFAULT 'new',
  source_id INTEGER REFERENCES sources(id), referrer_id INTEGER REFERENCES customers(id),
  category_id INTEGER REFERENCES labels(id) ON DELETE SET NULL,
  owner_id INTEGER REFERENCES users(id), notes TEXT NOT NULL DEFAULT '', next_follow_at TEXT,
  version INTEGER NOT NULL DEFAULT 1, created_by INTEGER REFERENCES users(id),
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT
);
CREATE INDEX customers_phone ON customers(phone);
CREATE INDEX customers_referrer ON customers(referrer_id);
CREATE INDEX customers_owner ON customers(owner_id);
CREATE INDEX customers_follow ON customers(next_follow_at);
CREATE TABLE customer_tags (
  customer_id INTEGER NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
  tag_id INTEGER NOT NULL REFERENCES labels(id) ON DELETE CASCADE, PRIMARY KEY (customer_id, tag_id)
) WITHOUT ROWID;
CREATE INDEX customer_tags_tag ON customer_tags(tag_id);
CREATE TABLE relations (
  id INTEGER PRIMARY KEY, a_id INTEGER NOT NULL REFERENCES customers(id), b_id INTEGER NOT NULL REFERENCES customers(id),
  type TEXT NOT NULL, note TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL,
  CHECK (a_id < b_id), UNIQUE (a_id, b_id, type)
);
CREATE TABLE follow_ups (
  id INTEGER PRIMARY KEY, customer_id INTEGER NOT NULL REFERENCES customers(id), user_id INTEGER REFERENCES users(id),
  channel TEXT NOT NULL, content TEXT NOT NULL, next_at TEXT, created_at TEXT NOT NULL
);
CREATE INDEX follow_customer ON follow_ups(customer_id);
CREATE TABLE audit (
  id INTEGER PRIMARY KEY, user_id INTEGER, action TEXT NOT NULL, target TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL
);
