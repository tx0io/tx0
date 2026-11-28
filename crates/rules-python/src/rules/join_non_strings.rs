use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, CALL_EXPR, LIST_EXPR, LITERAL, SET_EXPR, STRING_LIT, TUPLE_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::api::{Args, callee_last};
use crate::syntax::{one_line, plain_string, unparen};

/// `", ".join([1, 2, 3])`: `str.join` only joins strings, and raises `TypeError` for the
/// first item that is not one. `", ".join(str(n) for n in numbers)` converts them first.
///
/// Reported are number, `True`, `False` and `None` literals among the items of a list,
/// tuple or set display passed to `join` on a string literal.
pub(crate) struct JoinNonStrings(RuleInfo);

impl JoinNonStrings {
    pub(crate) fn new() -> Self {
        Self(info(
            "join-non-strings",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`str.join` is given literals that are not strings",
        ))
    }
}

impl Default for JoinNonStrings {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JoinNonStrings {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            if callee_last(call) != Some(b"join") {
                continue;
            }
            let separator = call
                .first_child()
                .filter(|c| c.kind() == ATTRIBUTE_EXPR)
                .and_then(tx0_syntax::SyntaxNode::first_child);
            if !separator
                .map(unparen)
                .is_some_and(|s| s.kind() == STRING_LIT && plain_string(s) == Some(false))
            {
                continue;
            }
            let Some(items) = Args::of(call).and_then(|a| a.positional.first().copied()).map(unparen) else {
                continue;
            };
            if ![LIST_EXPR, TUPLE_EXPR, SET_EXPR].contains(&items.kind()) {
                continue;
            }
            let Some(bad) = items.children().map(unparen).find(|i| i.kind() == LITERAL) else { continue };
            let shown = one_line(cx, bad);
            cx.report(bad, format!("`str.join` raises `TypeError` for `{shown}`, which is not a string"))
                .emit();
        }
    }
}
