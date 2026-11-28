use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BINARY_EXPR, LITERAL, REAL_LITERAL};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{one_line, operation, unparen};
use crate::types::type_of;

use super::info;

/// Most decimal fractions have no exact binary form: `0.1 + 0.2 == 0.3` is false. Comparing a
/// computed `double` with a fractional literal therefore depends on rounding. A comparison
/// within a tolerance, or `decimal` for amounts, gives stable results. Comparisons with whole
/// numbers, which are exact, are left alone.
pub(crate) struct FloatingPointEquality(RuleInfo);

impl FloatingPointEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "floating-point-equality",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a floating-point value is compared with `==` or `!=` to a fractional literal, which rounding rarely matches exactly",
        ))
    }
}

impl Default for FloatingPointEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FloatingPointEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["."]) {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let (value, literal) = if fractional(op.right) {
                (op.left, op.right)
            } else if fractional(op.left) {
                (op.right, op.left)
            } else {
                continue;
            };
            let _ = literal;
            if matches!(type_of(value).as_deref(), Some("double" | "float")) {
                let shown = one_line(cx, expr);
                cx.report(expr, format!("`{shown}` compares a floating-point value exactly")).emit();
            }
        }
    }
}

fn fractional(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL
        && expr.first_token().is_some_and(|t| {
            t.kind() == REAL_LITERAL && {
                let text = String::from_utf8_lossy(t.text()).to_ascii_lowercase();
                let digits = text.trim_end_matches(['f', 'd', 'm']);
                !text.ends_with('m')
                    && digits.split_once('.').is_some_and(|(_, frac)| {
                        frac.trim_start_matches('0').chars().next().is_some_and(|c| c.is_ascii_digit())
                    })
            }
        })
}
