use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARRAY_EXPR, FOR_IN_STMT, NAME, NAME_REF};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::unparen;

/// `for...in` visits the keys of an object: for an array, the indexes as strings, in an
/// order that is not guaranteed for all engines, plus any other enumerable properties.
/// `for...of` visits the elements.
///
/// Reported are `for...in` loops over an array literal, or over a local variable initialized
/// with one.
pub(crate) struct ForInOverArray(RuleInfo);

impl ForInOverArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "for-in-over-array",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`for...in` iterates over an array, giving its indexes as strings and any extra properties",
        ))
    }
}

impl Default for ForInOverArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ForInOverArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(FOR_IN_STMT) {
            let Some(iterated) = stmt.children().nth(1).map(unparen) else { continue };
            let array = iterated.kind() == ARRAY_EXPR
                || iterated.kind() == NAME_REF && {
                    let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                    match scopes.resolve(iterated) {
                        Target::Variable(var) => scopes.bindings(var).any(|b| {
                            b.node.first_child().is_some_and(|n| n.kind() == NAME)
                                && b.node
                                    .children()
                                    .last()
                                    .map(unparen)
                                    .is_some_and(|v| v.kind() == ARRAY_EXPR)
                        }),
                        _ => false,
                    }
                };
            if array {
                cx.report(
                    iterated,
                    "`for...in` gives the indexes of this array as strings; `for...of` gives the elements",
                )
                .emit();
            }
        }
    }
}
