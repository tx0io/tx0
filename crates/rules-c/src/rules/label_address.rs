use tx0_c::kind::{AMP2, PREFIX_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `void *next = &&done; goto *next;`: labels as values are a GNU extension that other
/// compilers reject, and the jumps they allow are invisible in the structure of the code.
pub(crate) struct LabelAddress(RuleInfo);

impl LabelAddress {
    pub(crate) fn new() -> Self {
        Self(info(
            "label-address",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the address of a label is taken with `&&`, for a computed `goto`, an extension of GNU C",
        ))
    }
}

impl Default for LabelAddress {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LabelAddress {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> =
            cx.nodes_of(PREFIX_EXPR).filter(|e| e.first_token().is_some_and(|t| t.kind() == AMP2)).collect();
        for expr in found {
            cx.report(expr, "taking the address of a label is an extension of GNU C").emit();
        }
    }
}
