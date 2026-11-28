use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{COMPARE_EXPR, DICT_EXPR, IN_KW, LIST_EXPR, NOT_KW, TUPLE_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use crate::syntax::{one_line, unparen};

/// `if key in []:`, `x not in ()`: nothing is a member of an empty list, tuple or dict, so
/// `in` is always false and `not in` always true. The collection was probably meant to
/// hold something, or the test to go elsewhere.
pub(crate) struct EmptyMembership(RuleInfo);

impl EmptyMembership {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-membership",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value is looked up with `in` in an empty display",
        ))
    }
}

impl Default for EmptyMembership {
    fn default() -> Self {
        Self::new()
    }
}

fn empty_display(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    [LIST_EXPR, TUPLE_EXPR, DICT_EXPR].contains(&node.kind()) && node.first_child().is_none()
}

impl Rule for EmptyMembership {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPARE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for compare in cx.nodes_of(COMPARE_EXPR) {
            let elements: Vec<Element<'_>> = compare.elements().collect();
            for (at, element) in elements.iter().enumerate() {
                let Element::Token(op) = *element else { continue };
                if op.kind() != IN_KW {
                    continue;
                }
                let negated = at > 0 && elements[at - 1].into_token().is_some_and(|t| t.kind() == NOT_KW);
                let Some(right) = elements[at + 1..].iter().find_map(|e| e.into_node()) else { continue };
                if !empty_display(right) {
                    continue;
                }
                let shown = one_line(cx, right);
                let always = if negated { "true" } else { "false" };
                cx.report(compare, format!("nothing is in `{shown}`, so this test is always {always}"))
                    .emit();
            }
        }
    }
}
