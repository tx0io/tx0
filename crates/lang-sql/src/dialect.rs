//! SQL dialects and how a file's dialect is found: from configuration, then from the
//! extension of the file, then from what the text uses.

use tx0_syntax::{Language, SyntaxTree};

use crate::{ANSI, MYSQL, PLSQL, POSTGRES, SQLITE, TSQL};

/// A dialect of SQL. The parser accepts the union of what the supported versions of each
/// database accept; the dialect decides where they conflict.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Dialect {
    /// The common core of the standard, for files whose dialect is not known.
    Ansi,
    Postgres,
    /// MySQL and MariaDB.
    MySql,
    Sqlite,
    /// Microsoft SQL Server and Azure SQL.
    TSql,
    /// Oracle SQL and PL/SQL.
    PlSql,
}

impl Dialect {
    pub const ALL: [Self; 6] =
        [Self::Ansi, Self::Postgres, Self::MySql, Self::Sqlite, Self::TSql, Self::PlSql];

    /// The name used in configuration.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ansi => "ansi",
            Self::Postgres => "postgresql",
            Self::MySql => "mysql",
            Self::Sqlite => "sqlite",
            Self::TSql => "tsql",
            Self::PlSql => "plsql",
        }
    }

    /// The dialect of a configured name, which may also be a common alias such as
    /// `mariadb`, `mssql` or `oracle`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        Some(match name.as_str() {
            "ansi" | "sql" | "standard" => Self::Ansi,
            "postgresql" | "postgres" | "pgsql" | "plpgsql" => Self::Postgres,
            "mysql" | "mariadb" => Self::MySql,
            "sqlite" | "sqlite3" => Self::Sqlite,
            "tsql" | "t-sql" | "mssql" | "sqlserver" | "sql-server" => Self::TSql,
            "plsql" | "pl/sql" | "oracle" => Self::PlSql,
            _ => return None,
        })
    }

    /// The language that trees of this dialect carry. All share the kinds of
    /// [`crate::kind`]; the names differ, so that caches keep them apart.
    #[must_use]
    pub fn language(self) -> &'static Language {
        match self {
            Self::Ansi => &ANSI,
            Self::Postgres => &POSTGRES,
            Self::MySql => &MYSQL,
            Self::Sqlite => &SQLITE,
            Self::TSql => &TSQL,
            Self::PlSql => &PLSQL,
        }
    }

    /// The dialect a tree was parsed in.
    #[must_use]
    pub fn of(tree: &SyntaxTree) -> Self {
        let language = tree.language();
        Self::ALL.into_iter().find(|d| std::ptr::eq(d.language(), language)).unwrap_or(Self::Ansi)
    }

    /// The dialect an extension stands for, if it stands for one.
    #[must_use]
    pub fn from_path(path: &str) -> Option<Self> {
        let extension = path.rsplit_once('.')?.1.to_ascii_lowercase();
        Some(match extension.as_str() {
            "pls" | "pkb" | "pks" | "plsql" | "pck" | "prc" | "fnc" | "trg" | "tps" | "tpb" => Self::PlSql,
            "tsql" => Self::TSql,
            "pgsql" | "psql" => Self::Postgres,
            _ => return None,
        })
    }

    /// The dialect of a file: by its extension, else by its content.
    #[must_use]
    pub fn detect(path: &str, text: &[u8]) -> Self {
        Self::from_path(path).unwrap_or_else(|| Self::sniff(text))
    }

    /// The dialect whose characteristic syntax the start of a text uses most, or
    /// [`Dialect::Ansi`] when none stands out.
    #[must_use]
    pub fn sniff(text: &[u8]) -> Self {
        const LIMIT: usize = 64 << 10;
        let text = &text[..text.len().min(LIMIT)];
        let mut scores = [0u32; 6];
        let mut add = |dialect: Self, points: u32| scores[dialect as usize] += points;
        for line in text.split(|&b| b == b'\n') {
            let trimmed = line.trim_ascii();
            if trimmed.eq_ignore_ascii_case(b"go") {
                add(Self::TSql, 6);
            } else if trimmed == b"/" {
                add(Self::PlSql, 4);
            } else if trimmed.len() > 10 && trimmed[..10].eq_ignore_ascii_case(b"delimiter ") {
                add(Self::MySql, 10);
            } else if trimmed.len() > 7 && trimmed[..7].eq_ignore_ascii_case(b"source ") {
                add(Self::MySql, 3);
            } else if trimmed.starts_with(b"# ") {
                add(Self::MySql, 2);
            } else if trimmed.starts_with(b"\\") {
                add(Self::Postgres, 3);
            } else if trimmed.len() > 1
                && trimmed.ends_with(b"-")
                && !trimmed.ends_with(b"--")
                && !trimmed.starts_with(b"--")
            {
                add(Self::PlSql, 1);
            }
        }
        let mut i = 0;
        while i < text.len() {
            let b = text[i];
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                while i < text.len() && (text[i].is_ascii_alphanumeric() || text[i] == b'_') {
                    i += 1;
                }
                let word = &text[start..i];
                let before = start.checked_sub(1).map_or(b' ', |at| text[at]);
                if before == b'%' {
                    if word.eq_ignore_ascii_case(b"type") || word.eq_ignore_ascii_case(b"rowtype") {
                        add(Self::PlSql, 4);
                    }
                    continue;
                }
                if let Some((dialect, points)) = word_score(word) {
                    add(dialect, points);
                }
                continue;
            }
            match b {
                b'`' => add(Self::MySql, 1),
                b'/' if text[i + 1..].starts_with(b"*!") => add(Self::MySql, 3),
                b'$' if text.get(i + 1) == Some(&b'$') => {
                    add(Self::Postgres, 4);
                    i += 1;
                }
                b':' if text.get(i + 1) == Some(&b':') => {
                    add(Self::Postgres, 2);
                    i += 1;
                }
                b'@' if text.get(i + 1) == Some(&b'@') => {
                    // System variables: `@@global.x` and `@@session.x` are MySQL's.
                    let rest = &text[i + 2..];
                    let scoped = [b"global".as_slice(), b"session", b"local"].iter().any(|w| {
                        rest.len() > w.len()
                            && rest[..w.len()].eq_ignore_ascii_case(w)
                            && rest[w.len()] == b'.'
                    });
                    if scoped {
                        add(Self::MySql, 3);
                    } else {
                        add(Self::TSql, 1);
                    }
                    i += 1;
                }
                b'[' if text[i + 1..].starts_with(b"dbo]") => add(Self::TSql, 4),
                b'[' if text.get(i + 1).is_some_and(u8::is_ascii_alphabetic) => {
                    let name = text[i + 1..].iter().take(64).position(|&b| b == b']' || b == b'\n');
                    if name.is_some_and(|end| text[i + 1 + end] == b']') {
                        add(Self::TSql, 1);
                    }
                }
                b'@' if text.get(i + 1).is_some_and(u8::is_ascii_alphabetic) => add(Self::TSql, 1),
                _ => {}
            }
            i += 1;
        }
        let best = (0..6).max_by_key(|&d| (scores[d], std::cmp::Reverse(d))).unwrap_or(0);
        if scores[best] < 4 { Self::Ansi } else { Self::ALL[best] }
    }
}

/// Words that point to one dialect, with how strongly.
fn word_score(word: &[u8]) -> Option<(Dialect, u32)> {
    if word.len() < 3 || word.len() > 24 {
        return None;
    }
    let mut buffer = [0u8; 24];
    let lower = &mut buffer[..word.len()];
    lower.copy_from_slice(word);
    lower.make_ascii_lowercase();
    let lower: &[u8] = lower;
    if lower.starts_with(b"dbms_") || lower.starts_with(b"utl_") {
        return Some((Dialect::PlSql, 3));
    }
    if lower.starts_with(b"pg_") {
        return Some((Dialect::Postgres, 2));
    }
    if lower.starts_with(b"sqlite_") {
        return Some((Dialect::Sqlite, 4));
    }
    if lower.starts_with(b"sp_") {
        return Some((Dialect::TSql, 1));
    }
    Some(match lower {
        b"nvarchar" | b"datetime2" | b"sysname" | b"uniqueidentifier" | b"getdate" | b"object_id" => {
            (Dialect::TSql, 2)
        }
        b"nocount" | b"raiserror" | b"nolock" | b"scope_identity" | b"newid" => (Dialect::TSql, 4),
        b"tran" | b"isnull" | b"datediff" | b"dateadd" => (Dialect::TSql, 1),
        b"varchar2"
        | b"nvarchar2"
        | b"pls_integer"
        | b"authid"
        | b"raise_application_error"
        | b"binary_integer" => (Dialect::PlSql, 4),
        b"elsif" | b"sysdate" | b"rownum" | b"nvl" | b"dual" | b"bulk" | b"systimestamp" | b"varray"
        | b"unistr" | b"nvl2" => (Dialect::PlSql, 2),
        b"number" | b"clob" => (Dialect::PlSql, 1),
        b"auto_increment" | b"mediumtext" | b"longtext" | b"tinytext" | b"mediumint" => (Dialect::MySql, 4),
        b"engine" | b"unsigned" | b"charset" | b"ifnull" | b"tinyint" | b"zerofill" | b"definer" => {
            (Dialect::MySql, 2)
        }
        b"plpgsql" | b"timestamptz" | b"bigserial" | b"jsonb" | b"bytea" | b"search_path" => {
            (Dialect::Postgres, 4)
        }
        b"serial" | b"ilike" | b"nextval" | b"regclass" | b"tsvector" | b"inet" => (Dialect::Postgres, 2),
        b"returning" | b"extension" => (Dialect::Postgres, 1),
        b"autoincrement" => (Dialect::Sqlite, 4),
        b"rowid" | b"glob" => (Dialect::Sqlite, 1),
        _ => return None,
    })
}
