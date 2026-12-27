-- Neighbouring shops whose sales staff bring clients, and what each of those people is owed.
CREATE TABLE partners (
  id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, lead_fee INTEGER NOT NULL, active INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE partner_staff (
  id INTEGER PRIMARY KEY, partner_id INTEGER NOT NULL REFERENCES partners(id), name TEXT NOT NULL,
  active INTEGER NOT NULL DEFAULT 1, UNIQUE (partner_id, name)
);
ALTER TABLE customers ADD COLUMN partner_staff_id INTEGER REFERENCES partner_staff(id);
CREATE INDEX customers_partner_staff ON customers(partner_staff_id);
-- A deal depends on the package, so its amount is empty until the manager types it in.
-- At most one of each kind per client. revoked_at is set by the system, skipped_at by the manager.
CREATE TABLE commissions (
  id INTEGER PRIMARY KEY, staff_id INTEGER NOT NULL REFERENCES partner_staff(id), customer_id INTEGER NOT NULL REFERENCES customers(id),
  kind TEXT NOT NULL CHECK (kind IN ('lead','deal')), amount INTEGER CHECK (amount IS NOT NULL OR (kind='deal' AND paid_at IS NULL)), day TEXT NOT NULL,
  paid_at TEXT, paid_by INTEGER, revoked_at TEXT, skipped_at TEXT, UNIQUE (customer_id, kind)
);
CREATE INDEX commissions_staff ON commissions(staff_id);
ALTER TABLE sources ADD COLUMN is_partner INTEGER NOT NULL DEFAULT 0;
UPDATE sources SET is_partner=1 WHERE code='crossover' OR name='异业推荐';
