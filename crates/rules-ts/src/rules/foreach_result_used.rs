use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{ARROW_FUNCTION, ASSIGN_EXPR, CALL_EXPR, DECLARATOR, FUNCTION_EXPR, PAREN_EXPR};

use super::info;
use crate::syntax::{callee_name, member, recovered};

/// `const names = users.forEach((u) => u.name)`: `forEach` always returns `undefined`, so
/// a variable or return value taken from it is `undefined`. `map` was meant.
///
/// Reported are `forEach` calls whose result initializes a variable or is assigned.
/// The first argument must be a function literal, as the callback of the array method is;
/// `return items.forEach(f)`, a common way to run the loop and leave a function that
/// returns nothing, is left alone. Libraries have `forEach` methods that return their
/// collection, which is why the rule is recommended rather than on by default.
pub(crate) struct ForeachResultUsed(RuleInfo);

impl ForeachResultUsed {
    pub(crate) fn new() -> Self {
        Self(info(
            "foreach-result-used",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the result of `forEach`, which is always `undefined`, is stored",
        ))
    }
}

impl Default for ForeachResultUsed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ForeachResultUsed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["forEach"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Only calls of `forEach` are looked at.
        let text = cx.text();
        if !text.contains("forEach") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if callee_name(call) != Some("forEach") || call.first_child().and_then(member).is_none() {
                continue;
            }
            let callback = crate::syntax::arguments(call).first().map(|a| crate::syntax::unparen(*a));
            if !callback.is_some_and(|c| c.kind() == ARROW_FUNCTION || c.kind() == FUNCTION_EXPR) {
                continue;
            }
            let Some(how) = used(call) else { continue };
            if recovered(call) {
                continue;
            }
            cx.report(call, format!("`forEach` returns `undefined`, which is {how} here"))
                .note("use `map` to collect the results")
                .emit();
        }
    }
}

/// How the value of an expression is kept, if it is.
fn used(expr: SyntaxNode<'_>) -> Option<&'static str> {
    let mut node = expr;
    while let Some(parent) = node.parent().filter(|p| p.kind() == PAREN_EXPR) {
        node = parent;
    }
    let parent = node.parent()?;
    match parent.kind() {
        k if k == DECLARATOR && parent.first_child() != Some(node) => Some("stored"),
        k if k == ASSIGN_EXPR && parent.first_child() != Some(node) => Some("assigned"),
        _ => None,
    }
}
