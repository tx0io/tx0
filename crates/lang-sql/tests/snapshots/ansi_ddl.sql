CREATE TABLE users (
    id INTEGER PRIMARY KEY,
    email VARCHAR(255) NOT NULL UNIQUE,
    name CHARACTER VARYING(100) DEFAULT 'anonymous',
    created TIMESTAMP WITH TIME ZONE NOT NULL,
    score DOUBLE PRECISION CHECK (score >= 0),
    team_id INTEGER REFERENCES teams (id),
    CONSTRAINT users_email_key UNIQUE (email),
    FOREIGN KEY (team_id) REFERENCES teams (id) ON DELETE CASCADE
);
CREATE VIEW active_users AS SELECT * FROM users WHERE active;
CREATE UNIQUE INDEX users_name ON users (lower(name)) WHERE deleted IS NULL;
ALTER TABLE users ADD COLUMN age INTEGER, DROP COLUMN nickname;
DROP TABLE IF EXISTS old_users, older_users CASCADE;
GRANT SELECT ON users TO PUBLIC;
