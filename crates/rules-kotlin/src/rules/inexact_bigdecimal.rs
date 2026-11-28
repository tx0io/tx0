use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `BigDecimal(0.1)` holds 0.1000000000000000055511151231257827..., the exact value of the
/// nearest double, not one tenth. `BigDecimal("0.1")` holds the decimal as written.
pub(crate) struct InexactBigDecimal(RuleInfo);

impl InexactBigDecimal {
    pub(crate) fn new() -> Self {
        Self(info(
            "decimal-from-binary-fraction",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `BigDecimal` is made from a double literal and holds its binary approximation",
        ))
    }
}

impl Default for InexactBigDecimal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InexactBigDecimal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.callee.kind() != NAME_REF || call.name() != Some("BigDecimal") {
                continue;
            }
            let args = call.args();
            let [arg] = args.as_slice() else { continue };
            let arg = unparen(*arg);
            if !is_literal(arg, &[FLOAT_LITERAL]) {
                continue;
            }
            let digits = text(arg).trim_end_matches(['f', 'F', 'd', 'D']).to_owned();
            cx.report(
                node,
                format!("`BigDecimal({})` holds the binary approximation of the literal", text(arg)),
            )
            .fix(
                Applicability::Safe,
                "pass the digits as a string",
                vec![tx0_rule::replace(arg, format!("\"{digits}\""))],
            )
            .emit();
        }
    }
}
