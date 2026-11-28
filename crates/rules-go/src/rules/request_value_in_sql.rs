use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, NAME};
use tx0_rule::{Context, Rule};

use super::info;
use crate::request::{RequestValues, Web};
use crate::scope::{self, Scopes, Target};
use crate::syntax::{arguments, method_call, unparen};

/// `db.Query("SELECT * FROM items WHERE owner = '" + c.Query("owner") + "'")`: a value
/// from the request becomes part of the text of the statement, so the client can close
/// the literal and append SQL of its own. Placeholders send the value apart from the
/// statement; names of columns or tables are picked from a fixed list.
///
/// The statement is the first argument of `Query`, `QueryRow`, `Exec` and `Prepare`, of
/// `Queryx`, `QueryRowx` and `MustExec` of sqlx and of `Raw`, `Where`, `Order` and
/// `Having` of gorm, the argument after the context for their `Context` forms (and for
/// the methods of pgx, whose first argument is a context), and the argument after the
/// destination for `Select` and `Get` of sqlx. The file imports `database/sql`, sqlx, gorm or pgx, and the statement holds
/// a request value: directly, in a concatenation, through `fmt.Sprintf`, or through a
/// local variable built so that the function does not check in a condition, as described
/// for the request values of the pack, including those of gin, echo, fiber, chi and
/// gorilla/mux.
pub(crate) struct RequestValueInSql(RuleInfo);

impl RequestValueInSql {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-value-in-sql",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-89"],
            "the text of an SQL statement contains a value taken from an HTTP request",
        ))
    }
}

impl Default for RequestValueInSql {
    fn default() -> Self {
        Self::new()
    }
}

const DRIVERS: [&[u8]; 7] = [
    b"database/sql",
    b"github.com/jmoiron/sqlx",
    b"gorm.io/gorm",
    b"github.com/jinzhu/gorm",
    b"github.com/jackc/pgx/v4",
    b"github.com/jackc/pgx/v5",
    b"github.com/jackc/pgx/v5/pgxpool",
];

/// The index of the statement among the arguments of a method that runs SQL. The names
/// that other packages use too count only where sqlx or gorm is imported.
fn statement(method: &[u8], sqlx: bool, gorm: bool) -> Option<usize> {
    match method {
        b"Query" | b"QueryRow" | b"Exec" | b"Prepare" => Some(0),
        b"QueryContext" | b"QueryRowContext" | b"ExecContext" | b"PrepareContext" => Some(1),
        b"Queryx" | b"QueryRowx" | b"MustExec" if sqlx => Some(0),
        b"QueryxContext" | b"QueryRowxContext" | b"MustExecContext" | b"Select" | b"Get" if sqlx => Some(1),
        b"SelectContext" | b"GetContext" if sqlx => Some(2),
        b"Raw" | b"Where" | b"Order" | b"Having" if gorm => Some(0),
        _ => None,
    }
}

impl Rule for RequestValueInSql {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !DRIVERS.iter().any(|d| scope::imports(tree, d)) {
            return;
        }
        if !scope::imports(tree, b"net/http") && !Web::of(tree).any() {
            return;
        }
        let scopes = Scopes::of(cx);
        let values = RequestValues::of(cx);
        let pgx = DRIVERS[4..].iter().any(|d| scope::imports(tree, d));
        let sqlx = scope::imports(tree, DRIVERS[1]);
        let gorm = DRIVERS[2..4].iter().any(|d| scope::imports(tree, d));
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, method)) = method_call(call) else { continue };
            let Some(mut at) = statement(method, sqlx, gorm) else { continue };
            // A package such as `sql`, a handler context or a request is not a database.
            if matches!(scopes.resolve(unparen(receiver)), Target::Import(_))
                || values.context(&scopes, receiver).is_some()
            {
                continue;
            }
            let args = arguments(call);
            if at == 0 && pgx && args.len() > 1 && context_like(args[0]) {
                at = 1;
            }
            let Some(&query) = args.get(at) else { continue };
            if !values.holds(&scopes, query) {
                continue;
            }
            cx.report(query, "the statement contains a value taken from the request")
                .note("pass the value as a parameter with a placeholder instead")
                .emit();
        }
    }
}

/// Whether an argument looks like a context: `ctx`, a name ending in `Ctx`, or a call of
/// `context.Background()` or `context.TODO()`.
fn context_like(arg: tx0_syntax::SyntaxNode<'_>) -> bool {
    let arg = unparen(arg);
    let text = arg.text();
    (arg.kind() == NAME && (text == b"ctx" || text.ends_with(b"Ctx")))
        || text.starts_with(b"context.Background(")
        || text.starts_with(b"context.TODO(")
}
