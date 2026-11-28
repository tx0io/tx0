use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, operation, unparen};

/// Comparison methods promise only the sign of their result: `string.Compare` and many
/// `CompareTo` implementations return other negative and positive numbers. `x.CompareTo(y) ==
/// 1` is then false for a greater `x`. Compare with zero instead.
pub(crate) struct CompareToSign(RuleInfo);

impl CompareToSign {
    pub(crate) fn new() -> Self {
        Self(info(
            "compare-to-sign",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the result of `CompareTo` or `Compare` is tested for being exactly 1 or -1",
        ))
    }
}

impl Default for CompareToSign {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CompareToSign {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            for (call, value) in [(op.left, op.right), (op.right, op.left)] {
                let Some(call) = Call::of(unparen(call)) else { continue };
                if !(call.named("CompareTo") || call.named("Compare") || call.named("CompareOrdinal")) {
                    continue;
                }
                let shown = value.text();
                if shown == b"1" || shown == b"-1" {
                    let shown = String::from_utf8_lossy(shown).into_owned();
                    cx.report(
                        expr,
                        format!("the result of a comparison is tested for being exactly {shown}"),
                    )
                    .note("comparisons promise only the sign; compare with 0 instead")
                    .emit();
                }
            }
        }
    }
}
