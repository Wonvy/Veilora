-- What was measured at a visit: centimetres, and weight in jin (half a kilogram), the way the shop writes it.
CREATE TABLE sizes (
  fitting_id INTEGER PRIMARY KEY REFERENCES fittings(id) ON DELETE CASCADE,
  height REAL, weight REAL, bust REAL, waist REAL, hips REAL, shoulder REAL, shoe REAL,
  note TEXT NOT NULL DEFAULT '', updated_by INTEGER REFERENCES users(id), updated_at TEXT NOT NULL
);
-- Pictures taken at a visit. The pictures themselves are files in the folder photos, so that not every backup holds all of them.
CREATE TABLE fitting_photos (
  id INTEGER PRIMARY KEY, fitting_id INTEGER NOT NULL REFERENCES fittings(id) ON DELETE CASCADE,
  file TEXT NOT NULL UNIQUE, mime TEXT NOT NULL, created_by INTEGER REFERENCES users(id), created_at TEXT NOT NULL
);
CREATE INDEX fitting_photos_fitting ON fitting_photos(fitting_id);
UPDATE roles SET perms=json_insert(perms,'$[#]','fittings.body','$[#]','fittings.photos') WHERE code IN ('manager','fitter');
