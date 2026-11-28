use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARRAY_EXPR, DELETE_KW, INDEX_EXPR, NAME, NAME_REF, PREFIX_EXPR};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{Constant, constant, unparen};

/// `delete arr[i]` removes the property `i` but keeps the length, so the array gets a hole
/// that iteration methods skip and `length` still counts. `splice` removes the element and
/// shifts the rest.
///
/// Reported are `delete` expressions on an element given by a number, or on an element of
/// a local `const` or `let` initialized with an array literal.
pub(crate) struct DeleteLeavesArrayHole(RuleInfo);

impl DeleteLeavesArrayHole {
    pub(crate) fn new() -> Self {
        Self(info(
            "delete-leaves-array-hole",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`delete` removes an array element and leaves a hole, without shortening the array",
        ))
    }
}

impl Default for DeleteLeavesArrayHole {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeleteLeavesArrayHole {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("delete") {
            return;
        }
        let mut scopes = None;
        for expr in cx.nodes_of(PREFIX_EXPR) {
            if expr.first_token().is_none_or(|t| t.kind() != DELETE_KW) {
                continue;
            }
            let Some(index) = expr.first_child().map(unparen).filter(|i| i.kind() == INDEX_EXPR) else {
                continue;
            };
            let (Some(object), Some(key)) = (index.first_child().map(unparen), index.children().nth(1))
            else {
                continue;
            };
            let numeric = matches!(constant(key), Some(Constant::Number(_)));
            let array = object.kind() == NAME_REF && {
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                match scopes.resolve(object) {
                    Target::Variable(var) => scopes.bindings(var).any(|b| {
                        b.node.first_child().is_some_and(|n| n.kind() == NAME)
                            && b.node.children().last().map(unparen).is_some_and(|v| v.kind() == ARRAY_EXPR)
                    }),
                    _ => false,
                }
            };
            if numeric || array {
                cx.report(expr, "`delete` leaves a hole in the array; `splice` removes the element").emit();
            }
        }
    }
}
