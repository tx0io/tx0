use tx0_cpp::kind::{
    BREAK_STMT, EXPR_STMT, FOR_STMT, GOTO_STMT, MINUS2, PLUS2, POSTFIX_EXPR, PREFIX_EXPR, RETURN_STMT,
    THROW_EXPR,
};

use crate::cxx::{MemberCall, text};
use crate::scope::Scopes;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `v.erase(it)` invalidates `it`; the loop's `++it` then steps from a dangling iterator. The
/// iterator that `erase` returns is the next valid one: `it = v.erase(it);` with the increment
/// moved to the other branch. Loops that leave right after the erase are left alone.
pub(crate) struct EraseInvalidatesLoopIterator(RuleInfo);

impl EraseInvalidatesLoopIterator {
    pub(crate) fn new() -> Self {
        Self(info(
            "erase-invalidates-loop-iterator",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a loop erases the element its iterator points to and then increments that iterator, which is no longer valid",
        ))
    }
}

impl Default for EraseInvalidatesLoopIterator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EraseInvalidatesLoopIterator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("erase") {
            return;
        }
        let scopes = Scopes::of(cx);
        for statement in cx.nodes_of(FOR_STMT) {
            let children: Vec<_> = statement.children().collect();
            let [.., step, body] = children.as_slice() else { continue };
            let step = unparen(*step);
            let stepping = (step.kind() == POSTFIX_EXPR || step.kind() == PREFIX_EXPR)
                && step.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2);
            let Some(iterator) = step.first_child().filter(|_| stepping).and_then(|o| scopes.decl_of(o))
            else {
                continue;
            };
            if body
                .descendants()
                .any(|n| [BREAK_STMT, RETURN_STMT, THROW_EXPR, GOTO_STMT].contains(&n.kind()))
            {
                continue;
            }
            let erase = body.descendants().filter_map(MemberCall::of).find(|c| {
                c.name == b"erase"
                    && c.call.parent().is_some_and(|p| p.kind() == EXPR_STMT)
                    && c.arguments().is_some_and(|a| a.len() == 1 && scopes.decl_of(a[0]) == Some(iterator))
            });
            let Some(erase) = erase else { continue };
            let container = text(cx, erase.object);
            cx.report(erase.call, format!("`{container}.erase` invalidates the iterator the loop then increments"))
                .note("continue from the iterator `erase` returns, as in `it = v.erase(it);`, and increment only otherwise")
                .emit();
        }
    }
}
