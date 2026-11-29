use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, LITERAL, STRING};

use super::info;
use crate::syntax::{operation, recovered, string_value};

/// `"Hello, " + "world"` on one line: two string literals joined with `+` are one string
/// split for no reason. Splitting a long string over several lines is fine and left alone.
///
/// The fix joins the two literals into one with the quotes of the first, when neither
/// contains that quote or a backslash; it is safe.
pub(crate) struct GluedQuotedStrings(RuleInfo);

impl GluedQuotedStrings {
    pub(crate) fn new() -> Self {
        Self(info(
            "glued-quoted-strings",
            Tier::All,
            Level::Warning,
            &["style"],
            "two quoted strings on one line are glued with `+`",
        ))
    }
}

impl Default for GluedQuotedStrings {
    fn default() -> Self {
        Self::new()
    }
}

fn string(node: SyntaxNode<'_>) -> Option<&[u8]> {
    (node.kind() == LITERAL)
        .then(|| node.first_token())
        .flatten()
        .filter(|t| t.kind() == STRING)
        .map(tx0_syntax::SyntaxToken::text)
}

impl Rule for GluedQuotedStrings {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.operator == "+") else { continue };
            // `a + "x" + "y"` parses as `(a + "x") + "y"`; the literal on the left is then
            // the right operand of the inner `+`.
            let left = operation(op.left).filter(|o| o.operator == "+").map_or(op.left, |o| o.right);
            let (Some(a), Some(b)) = (string(left), string(op.right)) else { continue };
            // In a run of literals `"a" + "b" + "c"` only the first pair is reported: a finding
            // for every pair of a long run would cost time in the square of its length.
            let earlier = operation(op.left).filter(|o| o.operator == "+").is_some_and(|inner| {
                let before =
                    operation(inner.left).filter(|o| o.operator == "+").map_or(inner.left, |o| o.right);
                string(before).is_some() && string(inner.right).is_some()
            });
            if earlier {
                continue;
            }
            // Only the text from one literal to the other: in a long chain the expression is
            // the whole chain before it.
            let Some(between) =
                cx.text().get(left.text_range().start as usize..op.right.text_range().end as usize)
            else {
                continue;
            };
            if between.contains('\n') || recovered(expr) {
                continue;
            }
            let joined_ok = left == op.left
                && a[0] == b[0]
                && !a[1..a.len() - 1].contains(&b'\\')
                && !b[1..b.len() - 1].contains(&b'\\')
                && string_value(a).is_some()
                && string_value(b).is_some();
            let report = cx.report(expr, "these two string literals can be written as one");
            if joined_ok {
                let quote = char::from(a[0]);
                let text = format!(
                    "{quote}{}{}{quote}",
                    String::from_utf8_lossy(&a[1..a.len() - 1]),
                    String::from_utf8_lossy(&b[1..b.len() - 1])
                );
                report.fix(Applicability::Safe, "join the literals", vec![replace(expr, text)]).emit();
            } else {
                report.emit();
            }
        }
    }
}
