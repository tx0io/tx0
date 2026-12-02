use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_python::kind::{BANG_EQ, COMPARE_EXPR, EQ_EQ, LITERAL, NONE_KW};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use crate::syntax::unparen;

/// `x == None`: `None` is a single object, and `is None` asks the question directly,
/// while `==` asks the other operand, whose `__eq__` may answer differently.
///
/// The fix writes `is` or `is not`. It is unsafe, because for some values the answers
/// differ on purpose: arrays and data frames compare element by element. Comparisons that
/// build a query of an ORM (`select(User).where(User.locked_at != None)`) are left alone:
/// there `is not None` would be a plain `True` and the query would return every row.
pub(crate) struct NoneComparison(RuleInfo);

impl NoneComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "none-comparison",
            Tier::All,
            Level::Warning,
            &["style"],
            "a value is compared with `None` using `==` or `!=`",
        ))
    }
}

impl Default for NoneComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NoneComparison {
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
                let (written, better) = match op.kind() {
                    k if k == EQ_EQ => ("==", "is"),
                    k if k == BANG_EQ => ("!=", "is not"),
                    _ => continue,
                };
                let left = elements[..at].iter().rev().find_map(|e| e.into_node());
                let right = elements[at + 1..].iter().find_map(|e| e.into_node());
                if !left.into_iter().chain(right).any(is_none) {
                    continue;
                }
                if crate::syntax::builds_query(compare) {
                    continue;
                }
                let range = op.text_range();
                let edit = Edit { span: Span::new(range.start, range.end), replacement: better.to_owned() };
                cx.report(compare, format!("compare with `None` using `{better}` rather than `{written}`"))
                    .fix(Applicability::Unsafe, format!("write `{better}`"), vec![edit])
                    .emit();
            }
        }
    }
}

fn is_none(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    node.kind() == LITERAL && node.first_token().is_some_and(|t| t.kind() == NONE_KW)
}
