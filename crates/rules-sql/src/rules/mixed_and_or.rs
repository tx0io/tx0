use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{AND_KW, BINARY_EXPR, OR_KW};

use super::info;
use crate::syntax::binary;

/// `a OR b AND c` means `a OR (b AND c)`, since `AND` binds tighter, which is often not what
/// the writer had in mind. Parentheses make the grouping visible.
pub(crate) struct MixedAndOr(RuleInfo);

impl MixedAndOr {
    pub(crate) fn new() -> Self {
        Self(info(
            "mixed-and-or",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "`AND` and `OR` are mixed without parentheses",
        ))
    }
}

impl Default for MixedAndOr {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MixedAndOr {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(b) = binary(node) else { continue };
            if b.op.kind() != OR_KW {
                continue;
            }
            let and_child = [b.left, b.right]
                .into_iter()
                .find(|c| binary(*c).is_some_and(|inner| inner.op.kind() == AND_KW));
            if let Some(child) = and_child {
                super::report(cx, child, "`AND` binds tighter than the `OR` around it; add parentheses")
                    .emit();
            }
        }
    }
}
