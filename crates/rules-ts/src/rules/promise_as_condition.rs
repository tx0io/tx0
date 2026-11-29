use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    BANG, CALL_EXPR, CONDITIONAL_EXPR, DO_STMT, FOR_STMT, IF_STMT, PAREN_EXPR, PREFIX_EXPR, WHILE_STMT,
};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{calls_local_async, operation, recovered};

/// `if (isAllowed(user))` where `isAllowed` is an async function: a promise is an object,
/// and every object is true, so the condition holds whatever the function decides. `await`
/// was left out.
///
/// Conditions of `if`, loops and `?:`, operands of `!`, `&&` and `||` in them, are
/// checked; the call must certainly return a promise, as a call of an async function or
/// method of this file that is not reassigned does.
pub(crate) struct PromiseAsCondition(RuleInfo);

impl PromiseAsCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "promise-as-condition",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a condition tests the promise of an async call, which is always true",
        ))
    }
}

impl Default for PromiseAsCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PromiseAsCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if !in_condition(call) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if !calls_local_async(scopes, call) || recovered(call) {
                continue;
            }
            cx.report(call, "this async call gives a promise, which is always true here")
                .note("`await` the call to test its result")
                .emit();
        }
    }
}

/// Whether the value of an expression is used only as a truth value of a condition,
/// directly or through `!`, `&&`, `||` and parentheses.
fn in_condition(expr: SyntaxNode<'_>) -> bool {
    let mut node = expr;
    loop {
        let Some(parent) = node.parent() else { return false };
        let kind = parent.kind();
        let first = parent.children().next() == Some(node);
        if kind == PAREN_EXPR
            || (kind == PREFIX_EXPR && parent.first_token().is_some_and(|t| t.kind() == BANG))
        {
            node = parent;
            continue;
        }
        if operation(parent).is_some_and(|op| op.operator == "&&" || op.operator == "||") {
            node = parent;
            continue;
        }
        return match kind {
            k if k == IF_STMT || k == WHILE_STMT || k == CONDITIONAL_EXPR => first,
            k if k == DO_STMT => parent.children().nth(1) == Some(node),
            k if k == FOR_STMT => for_condition(parent) == Some(node),
            _ => false,
        };
    }
}

/// The condition of a `for` statement: the node between its two semicolons.
fn for_condition(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut semicolons = 0;
    for element in stmt.elements() {
        match element {
            tx0_syntax::Element::Token(t) if t.kind() == tx0_ts::kind::SEMICOLON => semicolons += 1,
            tx0_syntax::Element::Node(n) if semicolons == 1 => return Some(n),
            _ => {}
        }
    }
    None
}
