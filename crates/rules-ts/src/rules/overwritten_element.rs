use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, EXPR_STMT, INDEX_EXPR};

use super::info;
use crate::syntax::{arguments, callee, may_vary, member, operation, same_tokens, unparen};

/// `a[k] = 1; a[k] = 2;` or `map.set(k, 1); map.set(k, 2);` overwrites the first value
/// before anything reads it. Usually one of the keys was meant to be different.
///
/// Reported are two consecutive statements that assign to the same element by index or
/// call `set` with the same key on the same object, when the key and object involve no
/// calls and the second value neither reads the first nor calls anything.
pub(crate) struct OverwrittenElement(RuleInfo);

impl OverwrittenElement {
    pub(crate) fn new() -> Self {
        Self(info(
            "overwritten-element",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an element or map entry is set twice in a row, so the first value is lost",
        ))
    }
}

impl Default for OverwrittenElement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverwrittenElement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        fn target(
            stmt: tx0_syntax::SyntaxNode<'_>,
        ) -> Option<(tx0_syntax::SyntaxNode<'_>, tx0_syntax::SyntaxNode<'_>)> {
            let expr = unparen(stmt.first_child()?);
            if let Some(op) = operation(expr).filter(|o| o.operator == "=") {
                let left = unparen(op.left);
                if left.kind() == INDEX_EXPR {
                    return Some((left, op.right));
                }
            }
            if expr.kind() == CALL_EXPR && callee(expr).and_then(member).is_some_and(|(_, n)| n == "set") {
                let args = arguments(expr);
                if args.len() == 2 {
                    return Some((args[0], args[1]));
                }
            }
            None
        }
        for stmt in cx.nodes_of(EXPR_STMT) {
            if stmt.parent().is_none_or(|p| {
                ![
                    tx0_ts::kind::BLOCK,
                    tx0_ts::kind::SOURCE_FILE,
                    tx0_ts::kind::MODULE_BLOCK,
                    tx0_ts::kind::CASE_CLAUSE,
                    tx0_ts::kind::DEFAULT_CLAUSE,
                ]
                .contains(&p.kind())
            }) {
                continue;
            }
            let Some(next) = stmt.next_sibling().filter(|n| n.kind() == EXPR_STMT) else { continue };
            let (Some((first, _)), Some((second, value))) = (target(stmt), target(next)) else { continue };
            let first_expr = unparen(stmt.first_child().expect("a statement has an expression"));
            let second_expr = unparen(next.first_child().expect("a statement has an expression"));
            let same_object = if first_expr.kind() == CALL_EXPR {
                second_expr.kind() == CALL_EXPR
                    && callee(first_expr).zip(callee(second_expr)).is_some_and(|(a, b)| same_tokens(a, b))
            } else {
                second_expr.kind() != CALL_EXPR
            };
            let reads = value
                .descendants()
                .chain(std::iter::once(value))
                .any(|n| same_tokens(n, first) || n.kind() == CALL_EXPR);
            if same_object && same_tokens(first, second) && !may_vary(first) && !reads {
                cx.report(next, "this overwrites the value set by the statement before").emit();
            }
        }
    }
}
