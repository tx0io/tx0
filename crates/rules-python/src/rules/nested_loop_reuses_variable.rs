use std::collections::BTreeSet;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, CLASS_DEF, FOR_STMT, FUNCTION_DEF, LAMBDA_EXPR, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;

/// `for i in rows:` with `for i in cols:` inside: the inner loop overwrites the outer
/// loop's variable, so code after the inner loop, in the same pass of the outer one, sees
/// the inner value. Usually the second name was meant to be different.
pub(crate) struct NestedLoopReusesVariable(RuleInfo);

impl NestedLoopReusesVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-loop-reuses-variable",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an inner `for` loop assigns the variable of an outer one",
        ))
    }
}

impl Default for NestedLoopReusesVariable {
    fn default() -> Self {
        Self::new()
    }
}

fn targets(stmt: SyntaxNode<'_>) -> BTreeSet<&[u8]> {
    let Some(target) = stmt.first_child() else { return BTreeSet::new() };
    target
        .descendants()
        .filter(|n| n.kind() == NAME)
        .map(tx0_syntax::SyntaxNode::text)
        .filter(|t| *t != b"_")
        .collect()
}

impl Rule for NestedLoopReusesVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for inner in cx.nodes_of(FOR_STMT) {
            let names = targets(inner);
            if names.is_empty() {
                continue;
            }
            // The loops around this one, within the same function, whose body holds it.
            let outer = inner
                .ancestors()
                .take_while(|a| ![FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&a.kind()))
                .filter(|a| a.kind() == FOR_STMT)
                .find(|a| {
                    a.child(BLOCK).is_some_and(|b| {
                        b.text_range().start <= inner.text_range().start
                            && inner.text_range().end <= b.text_range().end
                    }) && targets(*a).intersection(&names).next().is_some()
                });
            let Some(outer) = outer else { continue };
            let Some(name) =
                targets(outer).intersection(&names).next().map(|n| String::from_utf8_lossy(n).into_owned())
            else {
                continue;
            };
            let Some(target) = inner.first_child() else { continue };
            cx.report(target, format!("this loop assigns `{name}`, the variable of an enclosing loop"))
                .label(outer.first_child().unwrap_or(outer), "the enclosing loop's variable")
                .emit();
        }
    }
}
