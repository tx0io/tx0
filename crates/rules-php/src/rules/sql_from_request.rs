use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ARG_LIST, IDENT, METHOD_CALL, PROPERTY_FETCH, STATIC_CALL, VARIABLE};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{info, report_input};
use crate::syntax::{Call, calls, method_name, only_assignment, plain_name, variable_name};

/// `mysqli_query($db, "SELECT * FROM users WHERE id = $_GET[id]")`: an SQL query built
/// from what the request sent lets the sender change the query. The query functions of
/// the `mysqli`, `mysql`, `pg` and `sqlite` extensions, the `query`, `exec` and `prepare`
/// methods of PDO and similar objects, `WordPress`'s `$wpdb` methods and the raw-query
/// methods of Laravel's query builder and the `DB` facade (`DB::select`, `DB::statement`,
/// `DB::unprepared` and the like), Doctrine's DBAL (`executeQuery`, `fetchAllAssociative`
/// and the like), `createQuery` and the conditions of its query builder (`where`,
/// `andWhere`, `having`, ...) are checked; values belong in bound parameters.
/// Input that a condition checked on the way, as a table prefix matched against a
/// pattern with `preg_match` before the query, and numbers put in with `%d` of
/// `sprintf`, do not count.
pub(crate) struct SqlFromRequest(RuleInfo);

impl SqlFromRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "sql-from-request",
            Tier::Default,
            Level::Error,
            &["security", "cwe-89"],
            "an SQL query is built from request input",
        ))
    }
}

/// The query argument of a query function, by position.
fn query_arg<'a>(call: &Call<'a>) -> Option<SyntaxNode<'a>> {
    match call.name() {
        "mysqli_query" | "mysqli_real_query" | "mysqli_multi_query" | "mysqli_prepare" | "sqlsrv_query"
        | "odbc_exec" | "db2_exec" => call.arg(1),
        "mysql_query" | "mysql_unbuffered_query" | "sqlite_query" => call.arg(0),
        "pg_query" | "pg_send_query" => call.arg(call.arg_count().saturating_sub(1)),
        "pg_prepare" => call.arg(2),
        _ => None,
    }
}

const METHODS: [&str; 17] = [
    "query",
    "exec",
    "prepare",
    "multi_query",
    "real_query",
    "get_results",
    "get_row",
    "get_var",
    "get_col",
    "raw",
    "selectraw",
    "whereraw",
    "orwhereraw",
    "havingraw",
    "orderbyraw",
    "groupbyraw",
    "statement",
];

/// The methods of Laravel's database connection that run the SQL text they are given.
/// The query builder has methods of the same names that take columns or values, so these
/// count only on the `DB` facade or a connection it returns.
const DATABASE: [&str; 9] = [
    "select",
    "selectone",
    "scalar",
    "cursor",
    "insert",
    "update",
    "delete",
    "unprepared",
    "affectingstatement",
];

/// Whether an `exec` call runs SQL: its receiver is named like a database connection
/// (`$pdo`, `$db`, `$conn`, `$this->db`, ...), or its text starts with an SQL keyword.
fn database_exec(call: SyntaxNode<'_>) -> bool {
    let receiver = call.first_child().map(|r| {
        let name = match r.kind() {
            PROPERTY_FETCH => {
                r.child_tokens().filter(|t| t.kind() == IDENT).last().map(|t| t.text().to_vec())
            }
            _ => variable_name(r).map(|v| v.as_bytes().to_vec()),
        };
        name.unwrap_or_default().to_ascii_lowercase()
    });
    let database = receiver.is_some_and(|name| {
        [b"pdo".as_slice(), b"db", b"dbh", b"conn", b"connection", b"mysqli", b"sqlite", b"database", b"sql"]
            .iter()
            .any(|w| name.starts_with(w) || name.ends_with(w))
    });
    let first = call.child(ARG_LIST).and_then(SyntaxNode::first_child);
    // `$sql = 'DELETE FROM t WHERE id = ' . $id; $handle->exec($sql);`
    let first = first.map(|a| if a.kind() == VARIABLE { only_assignment(a).unwrap_or(a) } else { a });
    let text = first.and_then(|a| match crate::urls::parts(a).into_iter().next() {
        Some(crate::urls::Part::Text(t)) => Some(t),
        _ => None,
    });
    let sql = text.is_some_and(|t| {
        let word: Vec<u8> = t
            .iter()
            .skip_while(|b| b.is_ascii_whitespace() || **b == b'(')
            .take_while(|b| b.is_ascii_alphabetic())
            .map(u8::to_ascii_uppercase)
            .collect();
        SQL_WORDS.contains(&word.as_slice())
    });
    database || sql
}

/// The keywords SQL statements start with.
const SQL_WORDS: [&[u8]; 18] = [
    b"SELECT",
    b"INSERT",
    b"UPDATE",
    b"DELETE",
    b"REPLACE",
    b"CREATE",
    b"DROP",
    b"ALTER",
    b"TRUNCATE",
    b"WITH",
    b"PRAGMA",
    b"SET",
    b"BEGIN",
    b"COMMIT",
    b"ROLLBACK",
    b"GRANT",
    b"VACUUM",
    b"ATTACH",
];

/// The methods of Doctrine's DBAL connection that run SQL text, and the entity manager's
/// `createQuery`, which takes DQL.
const DOCTRINE: [&str; 11] = [
    "executequery",
    "executestatement",
    "executeupdate",
    "fetchallassociative",
    "fetchassociative",
    "fetchallnumeric",
    "fetchnumeric",
    "fetchone",
    "fetchfirstcolumn",
    "fetchallkeyvalue",
    "createquery",
];

/// The methods of Doctrine's query builder whose argument is a DQL or SQL condition.
const CONDITIONS: [&str; 6] = ["where", "andwhere", "orwhere", "having", "andhaving", "orhaving"];

/// Whether a call is made on Doctrine's query builder: at the end of a chain through
/// `createQueryBuilder(...)`, or on a variable named `$qb` or `$queryBuilder`. Laravel's
/// builder has methods of the same names, which take a column and a value.
fn on_query_builder(call: SyntaxNode<'_>) -> bool {
    let mut current = call.first_child();
    while let Some(node) = current {
        if node.kind() != METHOD_CALL {
            return variable_name(node)
                .is_some_and(|v| v.eq_ignore_ascii_case("qb") || v.eq_ignore_ascii_case("querybuilder"));
        }
        if method_name(node).as_deref() == Some("createquerybuilder") {
            return true;
        }
        current = node.first_child();
    }
    false
}

/// Whether a call is made on Laravel's `DB` facade, `DB::select(...)`, or on a connection
/// it names, `DB::connection('x')->select(...)`.
fn on_database(call: SyntaxNode<'_>) -> bool {
    let facade = |n: SyntaxNode<'_>| {
        plain_name(n).is_some_and(|c| c == "db" || c == "illuminate\\support\\facades\\db")
    };
    let Some(receiver) = call.first_child() else { return false };
    match call.kind() {
        STATIC_CALL => facade(receiver),
        METHOD_CALL => {
            receiver.kind() == STATIC_CALL
                && method_name(receiver).as_deref() == Some("connection")
                && receiver.first_child().is_some_and(facade)
        }
        _ => false,
    }
}

impl Rule for SqlFromRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut sinks: Vec<(SyntaxNode<'_>, SyntaxNode<'_>)> = Vec::new();
        for call in calls(cx) {
            if let Some(arg) = query_arg(&call) {
                sinks.push((call.node, arg));
            }
        }
        let methods: Vec<_> = [METHOD_CALL, STATIC_CALL].into_iter().flat_map(|k| cx.nodes_of(k)).collect();
        for call in methods {
            let Some(name) = method_name(call) else { continue };
            // `exec` also runs commands, as `$ssh->exec(...)` of phpseclib: it counts on a
            // database object or with SQL text only.
            if name == "exec" && !database_exec(call) {
                continue;
            }
            // `Mail::raw(...)` sends a mail; `raw` is SQL on the `DB` facade and the query builder.
            if name == "raw" && call.kind() == STATIC_CALL && !on_database(call) {
                continue;
            }
            let sql = METHODS.contains(&name.as_str())
                || DOCTRINE.contains(&name.as_str())
                || DATABASE.contains(&name.as_str()) && on_database(call)
                || CONDITIONS.contains(&name.as_str()) && on_query_builder(call);
            if !sql {
                continue;
            }
            if let Some(arg) = call.children().last().and_then(tx0_syntax::SyntaxNode::first_child) {
                sinks.push((call, arg));
            }
        }
        for (call, arg) in sinks {
            report_input(cx, call, arg, "the SQL query", "use a prepared statement with bound parameters");
        }
    }
}
