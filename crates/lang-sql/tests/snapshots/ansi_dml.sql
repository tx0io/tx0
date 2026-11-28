INSERT INTO accounts (id, name, balance) VALUES (1, 'a', 0), (2, 'b', 10);
INSERT INTO archive SELECT * FROM accounts WHERE closed;
UPDATE accounts SET balance = balance - 10, updated = CURRENT_TIMESTAMP WHERE id = 1;
DELETE FROM accounts WHERE id NOT IN (SELECT account_id FROM owners);
MERGE INTO target t USING source s ON t.id = s.id
WHEN MATCHED THEN UPDATE SET t.v = s.v
WHEN NOT MATCHED THEN INSERT (id, v) VALUES (s.id, s.v);
TRUNCATE TABLE staging;
