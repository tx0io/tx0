use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{BINARY_EXPR, GT, GT_EQ, LT, LT_EQ};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, int_value, operation, unparen};

/// `count($items) < 0` and `strlen($s) >= 0`: a count or a length is never negative, so
/// the comparison always has the same result, and the check meant something else, usually
/// `== 0` or `> 0`.
pub(crate) struct ImpossibleLengthCheck(RuleInfo);

impl ImpossibleLengthCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "impossible-length-check",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a count or length is compared with zero in a way that is always true or always false",
        ))
    }
}

const LENGTH: [&str; 5] = ["count", "sizeof", "strlen", "mb_strlen", "iterator_count"];

impl Rule for ImpossibleLengthCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let length =
                |n| Call::of(unparen(n)).filter(|c| LENGTH.contains(&c.name())).map(|c| c.name().to_owned());
            // Normalize to `length OP 0`.
            let (name, kind) = match (length(op.left), length(op.right)) {
                (Some(name), None) if int_value(op.right) == Some(0) => (name, op.op.kind()),
                (None, Some(name)) if int_value(op.left) == Some(0) => {
                    let flipped = match op.op.kind() {
                        LT => GT,
                        GT => LT,
                        LT_EQ => GT_EQ,
                        GT_EQ => LT_EQ,
                        other => other,
                    };
                    (name, flipped)
                }
                _ => continue,
            };
            let always = match kind {
                LT => "false",
                GT_EQ => "true",
                _ => continue,
            };
            cx.report(expr, format!("this comparison of `{name}` with 0 is always {always}"))
                .note(format!("`{name}` is never negative"))
                .emit();
        }
    }
}
