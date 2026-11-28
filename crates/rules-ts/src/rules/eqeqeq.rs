use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, PREFIX_EXPR, TYPEOF_KW};

use super::info;
use crate::syntax::{Constant, constant, operation, unparen};

/// `a == b` converts its operands when their types differ, by rules that are easy to get
/// wrong: `'' == 0` and `'0' == false` are true. `===` compares without converting.
///
/// Comparisons with `null`, as in `x == null`, are left alone: they are the common way to
/// test for both `null` and `undefined`. The fix to `===` or `!==` is safe when both
/// operands have the same type for certain, as for two literals of one type or `typeof x`
/// and a string, since then the two operators agree; otherwise it is offered as unsafe.
pub(crate) struct Eqeqeq(RuleInfo);

impl Eqeqeq {
    pub(crate) fn new() -> Self {
        Self(info(
            "eqeqeq",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`==` or `!=` compares with type conversion",
        ))
    }
}

impl Default for Eqeqeq {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for Eqeqeq {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let strict = match op.operator {
                "==" => "===",
                "!=" => "!==",
                _ => continue,
            };
            if is_null(op.left) || is_null(op.right) {
                continue;
            }
            let safe = match (type_of(op.left), type_of(op.right)) {
                (Some(a), Some(b)) => a == b,
                _ => false,
            };
            let applicability = if safe { Applicability::Safe } else { Applicability::Unsafe };
            let range = op.token.text_range();
            let span = Span::new(range.start, range.end);
            cx.report(expr, format!("use `{strict}` instead of `{}`", op.operator))
                .fix(
                    applicability,
                    format!("use `{strict}`"),
                    vec![Edit { span, replacement: strict.to_owned() }],
                )
                .emit();
        }
    }
}

fn is_null(expr: SyntaxNode<'_>) -> bool {
    constant(expr) == Some(Constant::Null)
}

/// The type of an expression when it is certain from its syntax: that of a literal, or
/// `string` for a `typeof` expression.
fn type_of(expr: SyntaxNode<'_>) -> Option<&'static str> {
    let expr = unparen(expr);
    if expr.kind() == PREFIX_EXPR && expr.first_token().is_some_and(|t| t.kind() == TYPEOF_KW) {
        return Some("string");
    }
    constant(expr).map(|c| c.type_name())
}
