-- Shops that already typed this in themselves keep their own entry.
INSERT OR IGNORE INTO sources (code, name, is_referral, sort) VALUES ('crossover', '异业推荐', 0, 6);
-- The default theme color is now pale gray. Saving the shop name used to store the old default along with it.
UPDATE settings SET value=json_set(value, '$.color', '#c2c0bc') WHERE key='branding' AND json_extract(value, '$.color')='#695a3b';
