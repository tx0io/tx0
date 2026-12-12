use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    AND_KW, AWAIT_EXPR, BINARY_EXPR, CALL_EXPR, IF_STMT, NAME, NAMED_EXPR, OR_KW, YIELD_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_syntax::shape::SeenTokens;

use super::info;
use crate::api::builtin_callee;
use crate::scope::Scopes;
use crate::syntax::{If, unparen};

/// ```python
/// if isinstance(value, str):
///     ...
/// elif isinstance(value, str) and value == "":
///     ...
/// ```
/// The `elif` is reached only when `isinstance(value, str)` was false, so its condition,
/// which needs the same test to be true, is false whenever it is reached and its branch
/// never runs. Usually the more specific branch was meant to come first.
///
/// Reported is a condition of an `if`-`elif` chain that joins with `and` an expression
/// that an earlier condition of the chain tested alone or as one side of an `or`. The
/// chain is followed only while its conditions cannot change what a later one reads: it
/// ends at a condition that awaits, yields, assigns or calls anything other than
/// `isinstance`, `issubclass`, `len` or `callable`. A condition repeated whole is left to
/// `duplicate-condition`.
pub(crate) struct ConditionCoveredByEarlier(RuleInfo);

impl ConditionCoveredByEarlier {
    pub(crate) fn new() -> Self {
        Self(info(
            "condition-covered-by-earlier",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "an `elif` requires a test that an earlier branch of the chain already took, so it never runs",
        ))
    }
}

impl Default for ConditionCoveredByEarlier {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConditionCoveredByEarlier {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT]).text(&["elif "])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(IF_STMT).filter_map(If::of) {
            if stmt.branches.len() < 2 {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            // Each earlier condition's sides of `or`: if one of them was true, the chain stopped there.
            let mut taken = SeenTokens::default();
            for (at, &(condition, _)) in stmt.branches.iter().enumerate() {
                let condition = unparen(condition);
                if may_vary(scopes, condition) {
                    break;
                }
                if at > 0 {
                    let mut needed = Vec::new();
                    flatten(condition, AND_KW, &mut needed);
                    if needed.len() > 1 {
                        let covered = needed.iter().find_map(|n| taken.find(*n).map(|t| (*n, t)));
                        if let Some((part, earlier)) =
                            covered.filter(|(p, _)| p.descendants().any(|d| d.kind() == NAME))
                        {
                            let text = cx.one_line(part);
                            cx.report(
                                condition,
                                format!(
                                    "this branch needs `{text}`, which was false for the chain to get here"
                                ),
                            )
                            .label(earlier, "tested here")
                            .emit();
                        }
                    }
                }
                let mut sides = Vec::new();
                flatten(condition, OR_KW, &mut sides);
                for side in sides {
                    taken.push(side);
                }
            }
        }
    }
}

/// The operands of a chain of one boolean operator, in order.
fn flatten<'a>(expr: SyntaxNode<'a>, operator: tx0_syntax::SyntaxKind, out: &mut Vec<SyntaxNode<'a>>) {
    let expr = unparen(expr);
    if expr.kind() == BINARY_EXPR && expr.child_token(operator).is_some() {
        for child in expr.children() {
            flatten(child, operator, out);
        }
    } else {
        out.push(expr);
    }
}

/// Whether evaluating a condition may change state or give another value the next time.
fn may_vary(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    expr.descendants().any(|n| {
        let kind = n.kind();
        [AWAIT_EXPR, YIELD_EXPR, NAMED_EXPR].contains(&kind)
            || kind == CALL_EXPR
                && builtin_callee(scopes, n)
                    .is_none_or(|b| !["isinstance", "issubclass", "len", "callable"].contains(&b))
    })
}
