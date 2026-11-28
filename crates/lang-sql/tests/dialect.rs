//! Finding the dialect of a file from its extension and its content.

use tx0_sql::Dialect;

#[test]
fn names_and_aliases() {
    for dialect in Dialect::ALL {
        assert_eq!(Dialect::from_name(dialect.name()), Some(dialect));
    }
    assert_eq!(Dialect::from_name("MariaDB"), Some(Dialect::MySql));
    assert_eq!(Dialect::from_name("mssql"), Some(Dialect::TSql));
    assert_eq!(Dialect::from_name("oracle"), Some(Dialect::PlSql));
    assert_eq!(Dialect::from_name("postgres"), Some(Dialect::Postgres));
    assert_eq!(Dialect::from_name("db2"), None);
}

#[test]
fn extensions_name_a_dialect() {
    for path in ["a/pkg.pks", "a/pkg.pkb", "x.pls", "x.PLSQL", "x.pck"] {
        assert_eq!(Dialect::from_path(path), Some(Dialect::PlSql), "{path}");
    }
    assert_eq!(Dialect::from_path("proc.tsql"), Some(Dialect::TSql));
    assert_eq!(Dialect::from_path("f.pgsql"), Some(Dialect::Postgres));
    assert_eq!(Dialect::from_path("schema.sql"), None);
    assert_eq!(Dialect::detect("x.pks", b"SELECT 1 FROM t `a`"), Dialect::PlSql);
}

#[test]
fn content_points_to_a_dialect() {
    let cases: [(&str, Dialect); 9] = [
        ("SET NOCOUNT ON;\nSELECT TOP 10 * FROM [dbo].[Users] WITH (NOLOCK)\nGO\n", Dialect::TSql),
        (
            "CREATE PROCEDURE [WebApi].[DeleteCity](@CityID int)\nAS BEGIN\n DELETE c WHERE id = @CityID\nEND",
            Dialect::TSql,
        ),
        ("CREATE OR REPLACE PACKAGE p AS\n  v VARCHAR2(10);\nEND;\n/\n", Dialect::PlSql),
        ("DECLARE\n  n emp.sal%TYPE;\nBEGIN\n  NULL;\nEND;\n/\n", Dialect::PlSql),
        ("CREATE TABLE `t` (`id` int unsigned NOT NULL AUTO_INCREMENT) ENGINE=InnoDB;", Dialect::MySql),
        (
            "DELIMITER $$\nCREATE DEFINER='root'@'localhost' FUNCTION f () RETURNS TEXT\n-- uses @@datadir and @@tmpdir\nBEGIN\n RETURN 1;\nEND$$\nDELIMITER ;\n",
            Dialect::MySql,
        ),
        (
            "CREATE FUNCTION f() RETURNS trigger AS $$ BEGIN RETURN NEW; END $$ LANGUAGE plpgsql;",
            Dialect::Postgres,
        ),
        ("CREATE TABLE t (id INTEGER PRIMARY KEY AUTOINCREMENT) WITHOUT ROWID;", Dialect::Sqlite),
        ("SELECT a, b FROM t WHERE a = 1;", Dialect::Ansi),
    ];
    for (text, dialect) in cases {
        assert_eq!(Dialect::sniff(text.as_bytes()), dialect, "{text}");
    }
}

#[test]
fn trees_carry_their_dialect() {
    for dialect in Dialect::ALL {
        let tree = tx0_sql::parse(b"SELECT 1;", dialect);
        assert_eq!(Dialect::of(&tree), dialect);
    }
}
