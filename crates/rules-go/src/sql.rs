//! What the rules about `database/sql` share: the calls that run a statement given as a
//! constant.

use std::collections::BTreeSet;

use tx0_go::kind::{CALL_EXPR, IDENT, NAME, SELECTOR_EXPR};
use tx0_rule::{Context, ProjectFile};
use tx0_syntax::SyntaxNode;

use crate::scope::{self, Scopes, Target};
use crate::syntax::{arguments, method_call, spreads, unparen};

/// A call of `Query`, `QueryRow`, `Exec` or their `Context` forms whose statement is a
/// constant string.
pub(crate) struct Statement<'a> {
    pub(crate) call: SyntaxNode<'a>,
    pub(crate) method: &'a [u8],
    /// The text of the statement.
    pub(crate) text: Vec<u8>,
    /// The arguments after the statement, unless the call passes `args...`.
    pub(crate) args: Option<usize>,
}

/// The calls of a file that imports `database/sql` that run a constant statement on a
/// value, not a package.
pub(crate) fn statements<'a>(cx: &Context<'a>, scopes: &Scopes<'_>) -> Vec<Statement<'a>> {
    if !scope::imports(cx.tree(), b"database/sql") {
        return Vec::new();
    }
    let mut out = Vec::new();
    for call in cx.nodes_of(CALL_EXPR) {
        let Some((receiver, method)) = method_call(call) else { continue };
        let at = match method {
            b"Query" | b"QueryRow" | b"Exec" => 0,
            b"QueryContext" | b"QueryRowContext" | b"ExecContext" => 1,
            _ => continue,
        };
        if matches!(scopes.resolve(unparen(receiver)), Target::Import(_)) {
            continue;
        }
        let args = arguments(call);
        let Some(text) = args.get(at).and_then(|s| scopes.constant_string(*s)) else { continue };
        let rest = (!spreads(call)).then(|| args.len() - at - 1);
        out.push(Statement { call, method, text, args: rest });
    }
    out
}

/// The project file of the rules that need to know which values are handles of
/// `database/sql` or sqlx: the Go files of the checked file's directory, which make up its
/// package. Its fact names the fields and variables declared in the package with the type
/// `sql.DB`, `sql.Tx`, `sql.Conn` or `sql.Stmt`, or with a handle type of sqlx such as
/// `sqlx.DB`, `sqlx.Tx` or `sqlx.Ext`, so that a method in a file without the import, such
/// as `d.db.Query(q)` on a field declared in another file, is known to run a statement.
pub(crate) const PACKAGE: ProjectFile = ProjectFile { names: &["*.go"], fact: handle_names, inherit: true };

/// The types of `database/sql` and sqlx whose methods run statements. The prepared
/// statements of sqlx are not among them: their methods take only the arguments.
const HANDLE_TYPES: [&str; 13] = [
    "sql.DB",
    "sql.Tx",
    "sql.Conn",
    "sql.Stmt",
    "sqlx.DB",
    "sqlx.Tx",
    "sqlx.Conn",
    "sqlx.Ext",
    "sqlx.ExtContext",
    "sqlx.Queryer",
    "sqlx.QueryerContext",
    "sqlx.Execer",
    "sqlx.ExecerContext",
];

/// The import paths whose handle types [`HANDLE_TYPES`] names.
const HANDLE_IMPORTS: [&str; 2] = ["\"database/sql\"", "\"github.com/jmoiron/sqlx\""];

/// The names of the package's files, read together, that are declared with a type of
/// [`HANDLE_TYPES`] and never with another, as `sql:` followed by them separated by commas.
/// The fact is never empty, so that the package of a directory above is not read with it.
///
/// The files are read line by line, not parsed: a line that starts with a list of names
/// followed by a type, as a field, a `var` or a parameter on its own line does, declares
/// those names with that type. A name also declared with another type somewhere in the
/// package is left out, since a call on it may be on either.
fn handle_names(text: &str) -> String {
    let mut handles = BTreeSet::new();
    let mut others = BTreeSet::new();
    if HANDLE_IMPORTS.iter().any(|i| text.contains(i)) {
        for line in text.lines() {
            let Some((names, ty)) = declaration(line) else { continue };
            let set = if HANDLE_TYPES.contains(&ty) { &mut handles } else { &mut others };
            set.extend(names);
        }
    }
    let names: Vec<&str> = handles.difference(&others).copied().collect();
    format!("sql:{}", names.join(","))
}

/// The names and the type, without a leading `*`, of a line that starts with a declaration
/// of names with a type, as `a, b *sql.DB`, `var db *sql.DB` or a field with a tag.
fn declaration(line: &str) -> Option<(Vec<&str>, &str)> {
    let line = line.trim_start();
    let mut rest = line.strip_prefix("var ").unwrap_or(line);
    let mut names = Vec::new();
    loop {
        rest = rest.trim_start();
        let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
        let name = &rest[..end];
        if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) || KEYWORDS.contains(&name) {
            return None;
        }
        names.push(name);
        rest = &rest[end..];
        match rest.trim_start().strip_prefix(',') {
            Some(after) => rest = after,
            None => break,
        }
    }
    if !rest.starts_with([' ', '\t']) {
        return None;
    }
    let ty = rest.trim_start();
    let ty = ty.strip_prefix('*').unwrap_or(ty);
    let end = ty.find([' ', '\t', '`', ',', ')', ';', '/']).unwrap_or(ty.len());
    let ty = &ty[..end];
    (!ty.is_empty() && ty.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '['))
        .then_some((names, ty))
}

/// The keywords of Go, which start statements rather than declarations of names.
const KEYWORDS: [&str; 25] = [
    "break",
    "case",
    "chan",
    "const",
    "continue",
    "default",
    "defer",
    "else",
    "fallthrough",
    "for",
    "func",
    "go",
    "goto",
    "if",
    "import",
    "interface",
    "map",
    "package",
    "range",
    "return",
    "select",
    "struct",
    "switch",
    "type",
    "var",
];

/// Which receivers of calls in the checked file are handles of `database/sql` or sqlx.
pub(crate) enum Handles<'a> {
    /// The file imports `database/sql` or sqlx: any value may be one.
    File,
    /// The file does not, but the fields and variables of these names, declared in other
    /// files of its package, are.
    Package(Vec<&'a [u8]>),
    /// None.
    None,
}

impl<'a> Handles<'a> {
    pub(crate) fn of(cx: &Context<'a>) -> Self {
        if scope::imports(cx.tree(), b"database/sql") || scope::imports(cx.tree(), SQLX) {
            return Self::File;
        }
        let names = cx.project().and_then(|fact| fact.strip_prefix("sql:")).unwrap_or_default();
        if names.is_empty() {
            return Self::None;
        }
        Self::Package(names.split(',').map(str::as_bytes).collect())
    }

    /// Whether there are any.
    pub(crate) fn any(&self) -> bool {
        !matches!(self, Self::None)
    }

    /// Whether the receiver of a method call may be a handle: in a file with the import any
    /// value that is not a package; otherwise a field of one of the names, as `d.db`, or a
    /// variable of one of the names that this file does not declare.
    pub(crate) fn receives(&self, scopes: &Scopes<'_>, receiver: SyntaxNode<'_>) -> bool {
        match self {
            Self::File => true,
            Self::None => false,
            Self::Package(names) => {
                let receiver = unparen(receiver);
                let candidate = match receiver.kind() {
                    SELECTOR_EXPR => true,
                    NAME => matches!(scopes.resolve(receiver), Target::Unknown),
                    _ => false,
                };
                candidate
                    && receiver.child_token(IDENT).is_some_and(|name| names.iter().any(|n| *n == name.text()))
            }
        }
    }
}

/// The import path of sqlx.
pub(crate) const SQLX: &[u8] = b"github.com/jmoiron/sqlx";

/// The index of the statement among the arguments of a method of sqlx that runs one and
/// that `database/sql` does not have: `Queryx`, `QueryRowx`, `MustExec`, `NamedExec` and
/// `NamedQuery` take it first, `Select` and `Get` after the destination, and the `Context`
/// forms after the context.
pub(crate) fn sqlx_statement(method: &[u8]) -> Option<usize> {
    match method {
        b"Queryx" | b"QueryRowx" | b"MustExec" | b"NamedExec" | b"NamedQuery" => Some(0),
        b"QueryxContext" | b"QueryRowxContext" | b"MustExecContext" | b"NamedExecContext"
        | b"NamedQueryContext" | b"Select" | b"Get" => Some(1),
        b"SelectContext" | b"GetContext" => Some(2),
        _ => None,
    }
}

/// Whether an argument looks like a context: `ctx`, a name ending in `Ctx`, or a call of
/// `context.Background()` or `context.TODO()`.
pub(crate) fn context_like(arg: SyntaxNode<'_>) -> bool {
    let arg = unparen(arg);
    let text = arg.text();
    (arg.kind() == NAME && (text == b"ctx" || text.ends_with(b"Ctx")))
        || text.starts_with(b"context.Background(")
        || text.starts_with(b"context.TODO(")
}

/// The first keyword of a statement, in upper case, after spaces and comments.
pub(crate) fn keyword(text: &[u8]) -> Vec<u8> {
    let mut rest = text;
    loop {
        rest = rest.trim_ascii_start();
        if let Some(line) = rest.strip_prefix(b"--") {
            rest = line.iter().position(|&b| b == b'\n').map_or(&[][..], |i| &line[i..]);
        } else if let Some(block) = rest.strip_prefix(b"/*") {
            rest = block.windows(2).position(|w| w == b"*/").map_or(&[][..], |i| &block[i + 2..]);
        } else {
            break;
        }
    }
    rest.iter().take_while(|b| b.is_ascii_alphabetic()).map(u8::to_ascii_uppercase).collect()
}

/// Whether a statement starts with a keyword of SQL that reads or changes data.
pub(crate) fn is_sql(text: &[u8]) -> bool {
    matches!(
        keyword(text).as_slice(),
        b"SELECT" | b"INSERT" | b"UPDATE" | b"DELETE" | b"WITH" | b"REPLACE" | b"MERGE" | b"CALL" | b"UPSERT"
    )
}

#[cfg(test)]
mod tests {
    use super::handle_names;

    #[test]
    fn handles_are_the_names_declared_with_a_type_of_database_sql() {
        let package = "package store\n\nimport \"database/sql\"\n\ntype DB struct {\n\tdb *sql.DB `json:\"-\"`\n\
                       \ttx, other *sql.Tx // the open transaction\n\tconn sql.Conn\n\trows *sql.Rows\n\tname string\n}\n\n\
                       var pool *sql.DB\n\nvar (\n\tstmt *sql.Stmt\n)\n\n\
                       func (d *DB) f() {\n\tdb := d.db\n\treturn db\n}\n";
        assert_eq!(handle_names(package), "sql:conn,db,other,pool,stmt,tx");
        let index = "package store\n\ntype Index struct {\n\tdb *bolt.DB\n}\n";
        assert_eq!(
            handle_names(&format!("{package}{index}")),
            "sql:conn,other,pool,stmt,tx",
            "a name of two types"
        );
        assert_eq!(handle_names("package store\n\ntype DB struct {\n\tdb *sql.DB\n}\n"), "sql:", "no import");
        assert_eq!(handle_names(""), "sql:");
        let sqlx = "package app\n\nimport \"github.com/jmoiron/sqlx\"\n\ntype App struct {\n\tdb *sqlx.DB\n\
                    \tq sqlx.Ext\n\tqueries *Queries\n}\n";
        assert_eq!(handle_names(sqlx), "sql:db,q", "handles of sqlx");
    }
}
