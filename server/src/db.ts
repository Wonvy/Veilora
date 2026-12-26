import { DatabaseSync, type SQLInputValue } from 'node:sqlite'
import { existsSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { keyMatch } from './pinyin.ts'
import { now } from './util.ts'

export const MIGRATIONS = [
  `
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
  `,
  // 2: products, orders, payments, appointments, rewards. All amounts are whole cents.
  `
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
  `,
]
export const SCHEMA_VERSION = MIGRATIONS.length
/** Marks a file as ours, so that restore can refuse unrelated SQLite files. */
export const APPLICATION_ID = 0x5645494c

export type Row = Record<string, any>

export class Store {
  dir: string
  file: string
  db!: DatabaseSync

  constructor(dir: string) {
    this.dir = dir
    mkdirSync(dir, { recursive: true })
    this.file = join(dir, 'veilora.db')
    this.open()
  }

  open() {
    this.db = new DatabaseSync(this.file)
    this.db.exec('PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;')
    this.db.function('pymatch', { deterministic: true }, (key, q) => (keyMatch(String(key), String(q)) ? 1 : 0))
    const v = this.get('PRAGMA user_version')!.user_version as number
    if (v > SCHEMA_VERSION) throw new Error(`Database is from a newer version (${v} > ${SCHEMA_VERSION})`)
    if (v > 0 && v < SCHEMA_VERSION) {
      const dir = join(this.dir, 'backups')
      mkdirSync(dir, { recursive: true })
      const stamp = new Date().toLocaleString('sv-SE').replace(/[-:]/g, '').replace(' ', '-')
      const copy = join(dir, `veilora-${stamp}-000-before-update.db`)
      if (!existsSync(copy)) this.run('VACUUM INTO ?', copy)
    }
    for (let i = v; i < SCHEMA_VERSION; i++)
      this.tx(() => {
        this.db.exec(MIGRATIONS[i])
        this.db.exec(`PRAGMA user_version=${i + 1}; PRAGMA application_id=${APPLICATION_ID}`)
      })
  }

  close() {
    this.db.close()
  }

  get(sql: string, ...p: SQLInputValue[]): Row | undefined {
    return this.db.prepare(sql).get(...p) as Row | undefined
  }
  all(sql: string, ...p: SQLInputValue[]): Row[] {
    return this.db.prepare(sql).all(...p) as Row[]
  }
  run(sql: string, ...p: SQLInputValue[]) {
    const r = this.db.prepare(sql).run(...p)
    return { id: Number(r.lastInsertRowid), changes: Number(r.changes) }
  }

  tx<T>(fn: () => T, dryRun = false): T {
    this.db.exec('BEGIN IMMEDIATE')
    try {
      const r = fn()
      this.db.exec(dryRun ? 'ROLLBACK' : 'COMMIT')
      return r
    } catch (e) {
      if (this.db.isTransaction) this.db.exec('ROLLBACK')
      throw e
    }
  }

  setting<T>(key: string, fallback: T): T {
    const r = this.get('SELECT value FROM settings WHERE key=?', key)
    return r ? (JSON.parse(r.value) as T) : fallback
  }
  setSetting(key: string, value: unknown) {
    this.run('INSERT INTO settings VALUES (?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value', key, JSON.stringify(value))
  }
  audit(userId: number | null, action: string, target = '') {
    this.run('INSERT INTO audit (user_id,action,target,created_at) VALUES (?,?,?,?)', userId, action, target, now())
  }
}
