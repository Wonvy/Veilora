-- Positions the owner can add and change, each with what its people may do.
-- A built-in one keeps its code until it is renamed, so the interface can translate it. The owner's cannot be changed.
CREATE TABLE roles (
  id INTEGER PRIMARY KEY, code TEXT UNIQUE, name TEXT NOT NULL UNIQUE, perms TEXT NOT NULL DEFAULT '[]'
);
INSERT INTO roles (id,code,name,perms) VALUES
  (1,'owner','老板','[]'),
  (2,'manager','店长','["customers.view","customers.edit","customers.all","customers.phone","customers.delete","customers.merge","products.view","products.cost","products.edit","orders.view","orders.edit","orders.refund","board","partners","rewards","lists","import","export"]'),
  (3,'sales','销售','["customers.view","customers.edit","customers.phone","products.view","orders.view","orders.edit","board"]'),
  (4,'fitter','礼服师','["products.view"]');
ALTER TABLE users ADD COLUMN role_id INTEGER REFERENCES roles(id);
UPDATE users SET role_id=(SELECT id FROM roles r WHERE r.code=users.role);
ALTER TABLE users DROP COLUMN role;
