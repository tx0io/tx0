use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    BLOCK, CALL_EXPR, DICT_EXPR, EXCEPT_CLAUSE, FROM_KW, LIST_EXPR, LITERAL, RAISE_STMT, SET_EXPR,
    STRING_LIT, TUPLE_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use crate::api::{Keyword, keyword_constant};
use crate::exceptions::is_builtin_exception;
use crate::scope::Scopes;
use crate::syntax::{one_line, unparen};

/// `raise "failed"`, `except int:`: only classes deriving from `BaseException`, and their
/// instances, can be raised, and only such classes can be caught. Raising anything else
/// raises `TypeError` instead, and an `except` clause naming something else raises
/// `TypeError` as soon as an exception reaches it. The cause after `raise ... from` must
/// be an exception or `None`.
///
/// Reported are literals, displays, and builtins that are not exceptions, such as `str`
/// or `int` and calls of them, in those places. `tuple(...)` in an `except` clause is a
/// tuple of classes, which is fine.
pub(crate) struct NotAnException(RuleInfo);

impl NotAnException {
    pub(crate) fn new() -> Self {
        Self(info(
            "not-an-exception",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value that is not an exception is raised, caught or given as a cause",
        ))
    }
}

impl Default for NotAnException {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NotAnException {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RAISE_STMT, EXCEPT_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(RAISE_STMT) {
            let mut raised = None;
            let mut cause = None;
            let mut after_from = false;
            for element in stmt.elements() {
                match element {
                    Element::Token(t) if t.kind() == FROM_KW => after_from = true,
                    Element::Node(n) if after_from => cause = Some(n),
                    Element::Node(n) => raised = Some(n),
                    Element::Token(_) => {}
                }
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if let Some(raised) = raised.filter(|r| what(scopes, *r, false).is_some()) {
                let shown = one_line(cx, raised);
                cx.report(raised, format!("`{shown}` is not an exception, so raising it raises `TypeError`"))
                    .emit();
            }
            if let Some(cause) = cause.filter(|c| what(scopes, *c, true).is_some()) {
                let shown = one_line(cx, cause);
                cx.report(cause, format!("`{shown}` is not an exception or `None`, so it cannot be a cause"))
                    .emit();
            }
        }
        for clause in cx.nodes_of(EXCEPT_CLAUSE) {
            let Some(types) = clause.first_child().filter(|t| t.kind() != BLOCK).map(unparen) else {
                continue;
            };
            let items: Vec<SyntaxNode<'_>> =
                if types.kind() == TUPLE_EXPR { types.children().collect() } else { vec![types] };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            for item in items {
                if what(scopes, item, false).is_some() || is_call_of_builtin(scopes, item) {
                    let shown = one_line(cx, item);
                    cx.report(
                        item,
                        format!("`{shown}` is not an exception class, so this clause raises `TypeError`"),
                    )
                    .emit();
                }
            }
        }
    }
}

/// What kind of non-exception a raised value or cause is, if it is known to be one.
fn what(scopes: &Scopes<'_>, node: SyntaxNode<'_>, none_allowed: bool) -> Option<&'static str> {
    let node = unparen(node);
    match node.kind() {
        k if k == STRING_LIT => Some("string"),
        k if [LIST_EXPR, DICT_EXPR, SET_EXPR, TUPLE_EXPR].contains(&k) => Some("display"),
        k if k == LITERAL => match keyword_constant(node) {
            Some(Keyword::None) if none_allowed => None,
            _ => Some("literal"),
        },
        k if k == CALL_EXPR => {
            let callee = node.first_child()?;
            scopes.builtin(callee).filter(|b| !is_builtin_exception(b) && is_value_class(b)).map(|_| "value")
        }
        _ => scopes.builtin(node).filter(|b| !is_builtin_exception(b) && is_value_class(b)).map(|_| "class"),
    }
}

fn is_call_of_builtin(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    node.kind() == CALL_EXPR && node.first_child().and_then(|c| scopes.builtin(c)).is_some_and(is_value_class)
}

/// Builtin classes of plain values, which are never exceptions.
fn is_value_class(name: &str) -> bool {
    matches!(
        name,
        "int"
            | "str"
            | "bytes"
            | "float"
            | "bool"
            | "list"
            | "dict"
            | "set"
            | "frozenset"
            | "object"
            | "complex"
            | "bytearray"
            | "type"
    )
}
