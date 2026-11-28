CREATE OR REPLACE FUNCTION set_updated() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE
    n integer := 0;
BEGIN
    IF NEW.updated_at IS NULL THEN
        NEW.updated_at := now();
    ELSIF NEW.updated_at < OLD.updated_at THEN
        RAISE EXCEPTION 'time went backwards: %', NEW.updated_at;
    END IF;
    FOR r IN SELECT id FROM items WHERE owner = NEW.id LOOP
        n := n + 1;
    END LOOP;
    EXECUTE format('UPDATE %I SET n = $1', TG_TABLE_NAME) USING n;
    RETURN NEW;
EXCEPTION
    WHEN unique_violation THEN
        RETURN NULL;
END;
$$;

CREATE FUNCTION add(a integer, b integer DEFAULT 1) RETURNS integer
    AS 'select a + b' LANGUAGE sql IMMUTABLE STRICT;

DO $$ BEGIN PERFORM pg_sleep(0); END $$;

SELECT data->>'name', tags @> ARRAY['x']::text[], id::bigint, ts AT TIME ZONE 'UTC'
FROM docs WHERE body ILIKE '%x%' AND name ~* '^a' LIMIT 5 OFFSET 10;

INSERT INTO counters (k, v) VALUES ('a', 1)
ON CONFLICT (k) DO UPDATE SET v = counters.v + EXCLUDED.v RETURNING v;

COPY items (id, name) FROM stdin;
1	first
2	second
\.

\set ON_ERROR_STOP on
