use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, EXPR_LIST, RANGE_CLAUSE, SLICE_TYPE};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::unparen;

/// `for _, r := range []rune(s)`: ranging over a string already decodes it rune by rune,
/// so the conversion only allocates a slice of every rune first. `for _, r := range s`
/// gives the same runes.
///
/// Reported is a `range` over a conversion `[]rune(...)` whose index is `_` or absent,
/// since with an index the two loops count differently: runes against bytes.
pub(crate) struct RangeOverRuneConversion(RuleInfo);

impl RangeOverRuneConversion {
    pub(crate) fn new() -> Self {
        Self(info(
            "range-over-rune-conversion",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a string is converted to runes only to range over them, which ranging over the string does",
        ))
    }
}

impl Default for RangeOverRuneConversion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RangeOverRuneConversion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("[]rune(") {
            return;
        }
        for clause in cx.nodes_of(RANGE_CLAUSE) {
            let Some(over) = clause.children().last().map(unparen) else { continue };
            let conversion = over.kind() == CALL_EXPR
                && over.first_child().is_some_and(|t| t.kind() == SLICE_TYPE && t.text() == b"[]rune");
            if !conversion {
                continue;
            }
            let index = clause
                .children()
                .find(|c| c.kind() == EXPR_LIST)
                .and_then(tx0_syntax::SyntaxNode::first_child);
            if index.is_some_and(|i| i.text() != b"_") {
                continue;
            }
            cx.report(over, "ranging over the string gives the same runes without the slice")
                .note("range over the string itself")
                .emit();
        }
    }
}
