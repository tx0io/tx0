use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_TYPE, DECLARATOR, LOCAL_VAR_DECL, METHOD_CALL, NAME, NAME_REF};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::facts::static_call;
use super::info;
use crate::decl::names_type;
use crate::scope::{Scopes, Target, VarKind, Variable};
use crate::syntax::{Call, enclosing, unparen};

/// ```java
/// void rename(long id, String name) throws SQLException {
///     PreparedStatement update = connection.prepareStatement("UPDATE item SET name = ? WHERE id = ?");
///     update.setString(1, name);
///     update.setLong(2, id);
///     update.executeUpdate();
/// }
/// ```
///
/// A JDBC statement holds a cursor and memory in the database until it is closed, and a
/// connection holds a session there. A statement made on a connection that lives on, as
/// a field or a parameter, and never closed, leaves its cursor open every time the method
/// runs, until the database refuses new ones; a connection never closed leaks a session,
/// or a connection of a pool, which then runs dry. `try`-with-resources closes them on
/// every path.
///
/// Reported is a local variable that holds a statement made by `createStatement`,
/// `prepareStatement` or `prepareCall` on a connection that the method does not hold in a
/// local variable of its own, or a connection of `DriverManager.getConnection` or of a
/// `DataSource`, whose every use is a call of a method other than `close` on it, in the
/// method that declares it, and the same made and used in one expression. A statement on
/// a connection that the method opens itself is closed with the connection; one that is
/// passed on, returned or stored is someone else's to close, and so is the result set of a
/// statement made in one expression when it is returned, stored or passed on. Test code is
/// left alone.
pub(crate) struct UnclosedJdbcResource(RuleInfo);

impl UnclosedJdbcResource {
    pub(crate) fn new() -> Self {
        Self(info(
            "unclosed-jdbc-resource",
            Tier::Recommended,
            Level::Warning,
            &["bug", "resources", "cwe-772"],
            "a JDBC statement or connection is opened and never closed nor handed on",
        ))
    }
}

impl Default for UnclosedJdbcResource {
    fn default() -> Self {
        Self::new()
    }
}

const STATEMENTS: [&str; 3] = ["createStatement", "prepareStatement", "prepareCall"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Opened {
    Statement,
    Connection,
}

impl Rule for UnclosedJdbcResource {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL]).tokens(&[
            "createStatement",
            "prepareStatement",
            "prepareCall",
            "getConnection",
        ])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Test code opens throwaway files and databases; what it leaks dies with the test run.
        if cx.in_test_file() {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found: Vec<(SyntaxNode<'_>, String)> = Vec::new();
        let mut candidates = Vec::new();
        for decl in cx.nodes_of(LOCAL_VAR_DECL) {
            for declarator in decl.children().filter(|d| d.kind() == DECLARATOR) {
                let Some(init) = declarator.children().last().map(unparen) else { continue };
                if let Some(what) = opened(&scopes, init) {
                    candidates.push((declarator, what));
                }
            }
        }
        if !candidates.is_empty() {
            for var in scopes.variables().filter(|v| v.kind == VarKind::Local) {
                let Some(&(declarator, what)) = candidates.iter().find(|(d, _)| *d == var.node) else {
                    continue;
                };
                let Some(name) = declarator.child(NAME) else { continue };
                if !only_called(&scopes, var, declarator) {
                    continue;
                }
                let noun = if what == Opened::Statement { "statement" } else { "connection" };
                let text = String::from_utf8_lossy(var.name.text()).into_owned();
                found.push((name, format!("the {noun} `{text}` is opened but never closed")));
            }
        }
        for node in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(node) else { continue };
            let Some(receiver) = call.receiver.map(unparen) else { continue };
            if call.named("close") || call.named("unwrap") {
                continue;
            }
            // A result set returned or kept holds the statement for the one who closes it.
            if !used_on_the_spot(node) {
                continue;
            }
            if let Some(what) = opened(&scopes, receiver) {
                let noun = if what == Opened::Statement { "statement" } else { "connection" };
                found.push((
                    receiver,
                    format!("this {noun} is opened and used in one expression, and nothing closes it"),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message)
                .note("open it in a `try`-with-resources statement, which closes it on every path")
                .emit();
        }
    }
}

/// Whether the value of a call is used where it is made: not returned, stored, assigned
/// or passed on, so nothing else can close what it came from.
fn used_on_the_spot(call: SyntaxNode<'_>) -> bool {
    let Some(parent) = call.parent() else { return true };
    let k = parent.kind();
    !(k == tx0_java::kind::RETURN_STMT
        || k == tx0_java::kind::ASSIGN_EXPR
        || k == DECLARATOR
        || k == tx0_java::kind::ARG_LIST
        || k == tx0_java::kind::LAMBDA_EXPR)
}

/// What an expression opens that the method must close.
fn opened(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<Opened> {
    let call = Call::of(expr)?;
    if STATEMENTS.iter().any(|m| call.named(m)) {
        let connection = unparen(call.receiver?);
        return (!held_here(scopes, connection) && is_connection(scopes, connection))
            .then_some(Opened::Statement);
    }
    if call.named("getConnection") {
        let from_driver = static_call(scopes, expr, "java.sql.DriverManager", &["getConnection"]);
        let from_source = call
            .receiver
            .and_then(|r| scopes.variable_of(r))
            .and_then(|v| v.ty)
            .is_some_and(|t| t.kind() == CLASS_TYPE && names_type(scopes, t, "javax.sql.DataSource"));
        return (from_driver || from_source).then_some(Opened::Connection);
    }
    None
}

/// Whether an expression is a connection: a variable declared as `java.sql.Connection`.
fn is_connection(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    scopes
        .variable_of(expr)
        .and_then(|v| v.ty)
        .is_some_and(|t| t.kind() == CLASS_TYPE && names_type(scopes, t, "java.sql.Connection"))
}

/// Whether a connection is a local variable or resource of the method, which then closes
/// it, hands it on or leaks it itself; its statements go with it.
fn held_here(scopes: &Scopes<'_>, connection: SyntaxNode<'_>) -> bool {
    if connection.kind() != NAME_REF {
        return false;
    }
    matches!(scopes.resolve(connection), Target::Variable(v) if matches!(v.kind, VarKind::Local | VarKind::Resource))
}

/// Whether every use of a local variable is the receiver of a call other than `close`, in
/// the body that declares it.
fn only_called(scopes: &Scopes<'_>, var: Variable<'_>, declarator: SyntaxNode<'_>) -> bool {
    let body = enclosing(declarator).last();
    let mut uses = 0;
    for token in scopes.references(var) {
        let name = token.parent();
        if name.kind() != NAME_REF {
            return false;
        }
        let Some(parent) = name.parent().filter(|p| p.kind() == METHOD_CALL) else { return false };
        if parent.first_child() != Some(name) || enclosing(name).last() != body {
            return false;
        }
        let Some(call) = Call::of(parent) else { return false };
        // `unwrap` gives the same object under another type, which may be closed instead.
        if call.named("close") || call.named("unwrap") {
            return false;
        }
        uses += 1;
    }
    uses > 0
}
