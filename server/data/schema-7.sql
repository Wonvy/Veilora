-- A small square picture of each member of staff.
CREATE TABLE avatars (user_id INTEGER PRIMARY KEY REFERENCES users(id), mime TEXT NOT NULL, data BLOB NOT NULL, updated_at TEXT NOT NULL);
-- Visits to try on gowns. They stand apart from the clients. customer_id and from_id only say where
-- a visit was copied from, a client or an earlier visit; later changes on either side stay there.
-- time is HH:MM, or am, noon, pm or eve when only that much is known. A row may be nothing but a note for the day.
-- reporter_name keeps a name from an old file that no account has. turn: the stylist was chosen by taking turns.
CREATE TABLE fittings (
  id INTEGER PRIMARY KEY, date TEXT NOT NULL, time TEXT NOT NULL DEFAULT '', name TEXT NOT NULL DEFAULT '', name_key TEXT NOT NULL DEFAULT '',
  phone TEXT NOT NULL DEFAULT '', wedding_date TEXT, wedding_tbd INTEGER NOT NULL DEFAULT 0, channel TEXT NOT NULL DEFAULT '', note TEXT NOT NULL DEFAULT '',
  reporter_id INTEGER REFERENCES users(id), reporter_name TEXT NOT NULL DEFAULT '', stylist_id INTEGER REFERENCES users(id), turn INTEGER NOT NULL DEFAULT 0,
  seen INTEGER NOT NULL DEFAULT 1, result TEXT NOT NULL DEFAULT 'booked',
  customer_id INTEGER REFERENCES customers(id), from_id INTEGER REFERENCES fittings(id) ON DELETE SET NULL,
  version INTEGER NOT NULL DEFAULT 1, created_by INTEGER REFERENCES users(id), created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);
-- The visit a client was added from.
ALTER TABLE customers ADD COLUMN from_fitting_id INTEGER REFERENCES fittings(id) ON DELETE SET NULL;
CREATE INDEX fittings_from ON fittings(from_id);
CREATE INDEX customers_from_fitting ON customers(from_fitting_id);
CREATE INDEX fittings_date ON fittings(date);
CREATE INDEX fittings_stylist ON fittings(stylist_id, date);
CREATE INDEX fittings_phone ON fittings(phone);
-- Who takes turns, in which order, how many each has had, and the days they are off.
CREATE TABLE turns (user_id INTEGER PRIMARY KEY REFERENCES users(id), sort INTEGER NOT NULL, count INTEGER NOT NULL DEFAULT 0);
CREATE TABLE turn_offs (user_id INTEGER NOT NULL REFERENCES users(id), date TEXT NOT NULL, PRIMARY KEY (user_id, date)) WITHOUT ROWID;
UPDATE roles SET perms=json_insert(perms,'$[#]','fittings.view','$[#]','fittings.all','$[#]','fittings.edit','$[#]','fittings.phone','$[#]','fittings.delete','$[#]','fittings.turns') WHERE code='manager';
UPDATE roles SET perms=json_insert(perms,'$[#]','fittings.view','$[#]','fittings.all','$[#]','fittings.edit') WHERE code='fitter';
INSERT OR IGNORE INTO roles (code,name,perms) VALUES ('inviter','网邀','["fittings.view","fittings.all","fittings.edit"]');
