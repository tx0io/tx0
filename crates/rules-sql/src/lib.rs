//! The SQL language pack: parsing, names and rules for SQL in several dialects.
//!
//! There is one pack per dialect, all with the same rules. Files with the extension `.sql`
//! go to a pack that finds the dialect from the content of each file; the extensions of one
//! dialect, such as `.pks` for Oracle, go to the pack of that dialect; and `[sql] dialect`
//! in `tx0.toml` sends every file of the family to the pack it names.
//!
//! The rules look at the syntax of one file, at the variables, cursors and tables declared
//! in it, as [`scope`] resolves them, and at the tables that `CREATE TABLE` statements in
//! the same file define. When a case depends on a schema the file does not show, a rule
//! stays silent.

// Rules name many kinds; importing them all reads better than listing them.
#![allow(clippy::wildcard_imports)]

use tx0_rule::LanguagePack;
use tx0_sql::Dialect;
use tx0_sql::kind::{
    CREATE_FUNCTION_STMT, CREATE_PACKAGE_BODY_STMT, CREATE_PACKAGE_STMT, CREATE_PROCEDURE_STMT,
    CREATE_TABLE_STMT, CREATE_TRIGGER_STMT, CREATE_VIEW_STMT, OBJECT_NAME, SUBPROGRAM,
};
use tx0_syntax::{Language, SyntaxNode, SyntaxTree};

mod flow;
mod rules;
pub mod scope;
mod syntax;

pub use rules::all as rules;

/// The packs of all dialects, with all rules: the one that finds the dialect of `.sql`
/// files from their content first, then one per dialect.
#[must_use]
pub fn packs() -> Vec<LanguagePack> {
    let mut packs = vec![pack(None)];
    packs.extend(Dialect::ALL.into_iter().map(|d| pack(Some(d))));
    packs
}

type Parse = fn(&[u8]) -> SyntaxTree;

/// The pack of a dialect, or with `None` the pack that finds the dialect of each file.
#[must_use]
pub fn pack(dialect: Option<Dialect>) -> LanguagePack {
    let (language, extensions, parse): (&'static Language, &'static [&'static str], Parse) = match dialect {
        None => (&tx0_sql::DETECTED, &["sql", "ddl"], tx0_sql::parse_detected),
        Some(Dialect::Ansi) => (&tx0_sql::ANSI, &[], parse_ansi),
        Some(Dialect::Postgres) => (&tx0_sql::POSTGRES, &["pgsql", "psql"], parse_postgres),
        Some(Dialect::MySql) => (&tx0_sql::MYSQL, &[], parse_mysql),
        Some(Dialect::Sqlite) => (&tx0_sql::SQLITE, &[], parse_sqlite),
        Some(Dialect::TSql) => (&tx0_sql::TSQL, &["tsql"], parse_tsql),
        Some(Dialect::PlSql) => (
            &tx0_sql::PLSQL,
            &["pls", "pkb", "pks", "plsql", "pck", "prc", "fnc", "trg", "tps", "tpb"],
            parse_plsql,
        ),
    };
    LanguagePack {
        language,
        extensions,
        parse,
        symbol,
        symbol_path: Some(SYMBOL),
        comment_body,
        skips,
        tests,
        generated,
        rules: tx0_rule::Rules::lazy(rules::all),
        summarize: None,
        recognizes: None,
        imports: None,
    }
}

/// The pack of a dialect with only the given rules, for tests.
#[must_use]
pub fn pack_with(dialect: Option<Dialect>, rules: impl Into<tx0_rule::Rules>) -> LanguagePack {
    LanguagePack { rules: rules.into(), ..pack(dialect) }
}

fn parse_ansi(text: &[u8]) -> SyntaxTree {
    tx0_sql::parse(text, Dialect::Ansi)
}

fn parse_postgres(text: &[u8]) -> SyntaxTree {
    tx0_sql::parse(text, Dialect::Postgres)
}

fn parse_mysql(text: &[u8]) -> SyntaxTree {
    tx0_sql::parse(text, Dialect::MySql)
}

fn parse_sqlite(text: &[u8]) -> SyntaxTree {
    tx0_sql::parse(text, Dialect::Sqlite)
}

fn parse_tsql(text: &[u8]) -> SyntaxTree {
    tx0_sql::parse(text, Dialect::TSql)
}

fn parse_plsql(text: &[u8]) -> SyntaxTree {
    tx0_sql::parse(text, Dialect::PlSql)
}

/// The names of the routines, packages, triggers, views and tables around a node,
/// outermost first, joined with dots: `emp_pkg.raise_salary`, `dbo.usp_transfer`. Names are
/// written as in the code, without quotes; statements outside any of them have an empty
/// path.
pub(crate) fn symbol(node: SyntaxNode<'_>) -> String {
    SYMBOL.of(node)
}

/// The symbol of [`symbol`] as a path, for findings to share its walks.
const SYMBOL: tx0_rule::SymbolPath = tx0_rule::SymbolPath { name: declared_name, separator: "." };

fn declared_name(node: SyntaxNode<'_>) -> Option<String> {
    let kind = node.kind();
    let named = [
        CREATE_FUNCTION_STMT,
        CREATE_PROCEDURE_STMT,
        CREATE_TRIGGER_STMT,
        CREATE_PACKAGE_STMT,
        CREATE_PACKAGE_BODY_STMT,
        CREATE_VIEW_STMT,
        CREATE_TABLE_STMT,
    ];
    if named.contains(&kind) {
        let name = node.child(OBJECT_NAME)?;
        return Some(syntax::parts(name).join("."));
    }
    if kind == SUBPROGRAM {
        return syntax::subprogram_name(node);
    }
    None
}

fn comment_body(comment: &str) -> &str {
    comment
        .strip_prefix("--")
        .or_else(|| comment.strip_prefix('#'))
        .or_else(|| comment.strip_prefix("/*").map(|c| c.strip_suffix("*/").unwrap_or(c)))
        .unwrap_or(comment)
}

/// Whether a path holds tests: the pack relies on no convention for it, so no file counts
/// as one.
fn tests(_path: &str) -> bool {
    false
}

/// Directories of installed packages and build output.
fn skips(path: &str) -> bool {
    path.split('/').any(|part| matches!(part, "node_modules" | "vendor" | "target" | "bin" | "obj"))
}

/// Whether the comment lines at the top of a file say that a tool wrote it: `Generated by`,
/// `Code generated`, `DO NOT EDIT`, `@generated`, or the header of a database dump. Only
/// comments before the first line of code count.
fn generated(text: &str) -> bool {
    text.lines()
        .take(12)
        .map(str::trim)
        .take_while(|line| {
            line.is_empty() || line.starts_with("--") || line.starts_with('#') || line.starts_with("/*")
        })
        .map(|line| comment_body(line).trim_start())
        .any(|body| {
            let lower = body.to_ascii_lowercase();
            [
                "generated by ",
                "code generated ",
                "auto-generated ",
                "autogenerated ",
                "automatically generated ",
            ]
            .iter()
            .any(|marker| lower.starts_with(marker))
                || body.contains("DO NOT EDIT")
                || body.contains("@generated")
                || lower.starts_with("postgresql database dump")
                || lower.starts_with("mysql dump ")
        })
}

#[cfg(test)]
mod tests {
    use super::{generated, skips};

    #[test]
    fn skipped_paths() {
        assert!(skips("node_modules/x/schema.sql"));
        assert!(skips("a/vendor/b.sql"));
        assert!(!skips("db/migrate/001.sql"));
        assert!(!skips("vendors.sql"));
    }

    #[test]
    fn generated_markers() {
        for text in [
            "-- Generated by sqlc. DO NOT EDIT.\nSELECT 1;\n",
            "--\n-- PostgreSQL database dump\n--\nSET x = 1;\n",
            "-- MySQL dump 10.13  Distrib 8.0\n",
            "/* @generated */\nSELECT 1;\n",
        ] {
            assert!(generated(text), "{text}");
        }
        for text in
            ["SELECT 1;\n-- Generated by hand\n", "-- The tables are generated by the app at runtime\n"]
        {
            assert!(!generated(text), "{text}");
        }
    }
}
