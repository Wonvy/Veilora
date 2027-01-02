-- Customer stages: the six built-in ones keep their keys so orders and appointments still recognise them;
-- shops can rename, recolor, disable or add their own.
CREATE TABLE stages (
  id INTEGER PRIMARY KEY,
  code TEXT NOT NULL UNIQUE,
  builtin INTEGER NOT NULL DEFAULT 0,
  translated INTEGER NOT NULL DEFAULT 0,
  name TEXT NOT NULL UNIQUE,
  color TEXT NOT NULL DEFAULT 'blue',
  active INTEGER NOT NULL DEFAULT 1,
  sort INTEGER NOT NULL DEFAULT 0
);
INSERT INTO stages (code, builtin, translated, name, color, sort) VALUES
  ('new',       1, 1, '新客资', 'blue',   1),
  ('following', 1, 1, '跟进中', 'amber',  2),
  ('appointed', 1, 1, '已预约', 'orange', 3),
  ('visited',   1, 1, '已到店', 'teal',   4),
  ('won',       1, 1, '已成交', 'green',  5),
  ('lost',      1, 1, '已流失', 'gray',   6);
