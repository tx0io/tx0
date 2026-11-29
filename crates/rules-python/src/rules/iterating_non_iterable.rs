use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ASSIGN_STMT, COMP_FOR, FLOAT, FOR_STMT, FROM_KW, INT, LIST_EXPR, LITERAL, STARRED_EXPR, TUPLE_EXPR,
    YIELD_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::unparen;

use super::info;

/// `for x in 10`, `a, b = 0`, `yield from None` and `[*5]` ask Python to iterate a value that
/// has no items. The code was probably meant to use `range(10)` or a collection.
pub(crate) struct IteratingNonIterable(RuleInfo);

impl IteratingNonIterable {
    pub(crate) fn new() -> Self {
        Self(info(
            "iterating-non-iterable",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a number, `None` or a boolean is iterated or unpacked, which raises `TypeError`",
        ))
    }
}

impl Default for IteratingNonIterable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IteratingNonIterable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found: Vec<SyntaxNode<'_>> = Vec::new();
        for stmt in cx.nodes_of(FOR_STMT).chain(cx.nodes_of(COMP_FOR)) {
            found.extend(stmt.children().nth(1));
        }
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            let parts: Vec<_> = stmt.children().collect();
            if let [target, value] = parts.as_slice()
                && (target.kind() == TUPLE_EXPR || target.kind() == LIST_EXPR)
            {
                found.push(*value);
            }
        }
        for expr in cx.nodes_of(YIELD_EXPR) {
            if expr.child_token(FROM_KW).is_some() {
                found.extend(expr.first_child());
            }
        }
        for expr in cx.nodes_of(STARRED_EXPR) {
            found.extend(expr.first_child());
        }
        for value in found {
            let value = unparen(value);
            if value.kind() != LITERAL {
                continue;
            }
            let what = match value.first_token().map(tx0_syntax::SyntaxToken::kind) {
                Some(k) if k == INT || k == FLOAT => "a number",
                Some(k) if k == tx0_python::kind::NONE_KW => "`None`",
                Some(k) if k == tx0_python::kind::TRUE_KW || k == tx0_python::kind::FALSE_KW => "a boolean",
                _ => continue,
            };
            cx.report(value, format!("{what} cannot be iterated")).emit();
        }
    }
}
