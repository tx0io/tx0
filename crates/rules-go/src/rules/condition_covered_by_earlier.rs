use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{AMP_AMP, BINARY_EXPR, IF_STMT, NAME, PIPE_PIPE};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::shape::SeenTokens;
use tx0_syntax::{SyntaxKind, SyntaxNode};

use super::info;
use crate::syntax::{If, may_vary_besides_len, operator, unparen};

/// ```go
/// if n > limit {
///     return errTooLarge
/// } else if n > limit && strict {
///     return errStrict
/// }
/// ```
/// The `else if` is reached only when `n > limit` was false, so its condition, which needs
/// the same test to be true, is false whenever it is reached and its branch never runs.
/// Usually the more specific branch was meant to come first.
///
/// Reported is a condition of an `if`-`else if` chain that joins with `&&` an expression
/// that an earlier condition of the chain tested alone or as one side of `||`. The chain
/// is followed only while its conditions cannot change what a later one reads: it ends at
/// a condition that calls anything other than `len` and `cap` or receives from a channel,
/// and at an `if` with a statement before its condition. A condition repeated whole is
/// left to `duplicate-condition`.
pub(crate) struct ConditionCoveredByEarlier(RuleInfo);

impl ConditionCoveredByEarlier {
    pub(crate) fn new() -> Self {
        Self(info(
            "condition-covered-by-earlier",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "an `else if` requires a test that an earlier branch of the chain already took, so it never runs",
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
        Triggers::nodes(&[IF_STMT]).text(&["else if"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for head in cx.nodes_of(IF_STMT).filter(|n| n.parent().is_none_or(|p| p.kind() != IF_STMT)) {
            let mut taken = SeenTokens::default();
            let mut link = If::of(head);
            let mut first = true;
            while let Some(stmt) = link {
                let condition = unparen(stmt.condition);
                if (stmt.init.is_some() && !first) || may_vary_besides_len(condition) {
                    break;
                }
                if !first {
                    let mut needed = Vec::new();
                    flatten(condition, AMP_AMP, &mut needed);
                    if needed.len() > 1 {
                        let covered =
                            needed.iter().find_map(|n| taken.find(*n).map(|t| (*n, t))).filter(|(p, _)| {
                                p.descendants().chain(std::iter::once(*p)).any(|d| d.kind() == NAME)
                            });
                        if let Some((part, earlier)) = covered {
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
                flatten(condition, PIPE_PIPE, &mut sides);
                for side in sides {
                    taken.push(side);
                }
                first = false;
                link = stmt.otherwise.filter(|n| n.kind() == IF_STMT).and_then(If::of);
            }
        }
    }
}

/// The operands of a chain of one boolean operator, in order.
fn flatten<'a>(expr: SyntaxNode<'a>, op: SyntaxKind, out: &mut Vec<SyntaxNode<'a>>) {
    let expr = unparen(expr);
    if expr.kind() == BINARY_EXPR && operator(expr) == Some(op) {
        for child in expr.children() {
            flatten(child, op, out);
        }
    } else {
        out.push(expr);
    }
}
