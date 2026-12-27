-- The shop that sent a client is known even when nobody remembers which of its people it was.
ALTER TABLE customers ADD COLUMN partner_id INTEGER REFERENCES partners(id);
UPDATE customers SET partner_id=(SELECT partner_id FROM partner_staff t WHERE t.id=customers.partner_staff_id) WHERE partner_staff_id IS NOT NULL;
CREATE INDEX customers_partner ON customers(partner_id);
