use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, VarKind};
use crate::syntax::*;

/// JDBC numbers the parameters of a `PreparedStatement` and the columns of a `ResultSet`
/// from 1. `statement.setString(0, name)` or `rows.getInt(0)` throws `SQLException` at
/// runtime, in code that the compiler accepts and that often only runs in production.
///
/// Reported for the setters, getters and updaters that take an index, when the index is a
/// literal of 0 or less and the receiver is known to be a statement or a result set: by
/// its declared type, by the call that made it (`prepareStatement`, `executeQuery` and the
/// like), or as the parameter of `use` on such a call. Files that import nothing from
/// `java.sql` are left alone.
pub(crate) struct JdbcIndexZero(RuleInfo);

impl JdbcIndexZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "jdbc-index-zero",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a JDBC parameter or column is addressed with index 0 or less, but they are numbered from 1",
        ))
    }
}

impl Default for JdbcIndexZero {
    fn default() -> Self {
        Self::new()
    }
}

/// Types and the calls that give them.
const TYPES: &[&str] = &["PreparedStatement", "CallableStatement", "ResultSet"];
const MAKERS: &[&str] = &[
    "prepareStatement",
    "prepareCall",
    "executeQuery",
    "getResultSet",
    "getGeneratedKeys",
    "resultSet",
    "generatedKeys",
];

impl Rule for JdbcIndexZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !Imports::of(cx).uses_package("java.sql") {
            return;
        }
        let scopes = Scopes::of(cx);
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            let setter = name.starts_with("set") && call.arg_count() >= 2;
            let getter = (name.starts_with("get") || name.starts_with("update")) && call.arg_count() >= 1;
            if !(setter || getter) || name.len() < 4 {
                continue;
            }
            let Some(first) = call.arg(0, "parameterIndex").or_else(|| call.arg(0, "columnIndex")) else {
                continue;
            };
            let Some(index) = int_value(first) else { continue };
            if index > 0 {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            if !is_jdbc(&scopes, receiver) {
                continue;
            }
            cx.report(first, format!("`{name}` is given index {index}, but JDBC counts from 1"))
                .note("the first parameter or column has index 1")
                .emit();
        }
    }
}

/// Whether an expression is a statement or result set, as far as the file shows.
fn is_jdbc(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        CALL_EXPR => Call::of(expr).and_then(Call::name).is_some_and(|n| MAKERS.contains(&n)),
        DOT_EXPR => expr.last_token().is_some_and(|t| MAKERS.contains(&token_text(t))),
        NAME_REF => {
            let Some(var) = scopes.var_of(expr) else { return false };
            if let Some(known) = known_type(scopes, var) {
                return TYPES.contains(&known.name.as_str());
            }
            let decl = scopes.node(var.decl);
            match var.kind {
                VarKind::Local | VarKind::Property | VarKind::TopLevel => {
                    initializer(decl).is_some_and(|i| is_jdbc(scopes, i))
                }
                VarKind::LambdaParam | VarKind::ImplicitIt => {
                    let lambda = if var.kind == VarKind::ImplicitIt {
                        Some(decl)
                    } else {
                        decl.ancestors().find(|a| a.kind() == LAMBDA_EXPR)
                    };
                    lambda.and_then(call_of_lambda).is_some_and(|c| {
                        matches!(c.name(), Some("use" | "let" | "also" | "run" | "apply"))
                            && c.receiver().is_some_and(|r| is_jdbc(scopes, r))
                    })
                }
                _ => false,
            }
        }
        _ => false,
    }
}
