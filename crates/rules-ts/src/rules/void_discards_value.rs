use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{PREFIX_EXPR, VOID_KW};

use super::info;
use crate::syntax::{Constant, constant};

/// `void expr` evaluates the expression and gives `undefined`. It is mostly used to write
/// `undefined` in old code or to mark a promise as deliberately not awaited, both of which
/// are clearer written out.
///
/// Reported are `void` expressions other than `void 0`.
pub(crate) struct VoidDiscardsValue(RuleInfo);

impl VoidDiscardsValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "void-discards-value",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the `void` operator discards the value of an expression",
        ))
    }
}

impl Default for VoidDiscardsValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VoidDiscardsValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("void") {
            return;
        }
        for expr in cx.nodes_of(PREFIX_EXPR) {
            if expr.first_token().is_none_or(|t| t.kind() != VOID_KW) {
                continue;
            }
            if expr.first_child().and_then(constant) == Some(Constant::Number(0.0)) {
                continue;
            }
            cx.report(expr, "`void` discards this value").emit();
        }
    }
}
