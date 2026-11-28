use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, SWITCH_GROUP};
use tx0_rule::{Context, Rule};

use super::info;

/// A block that stands on its own among statements, `{ ... }` with no `if` or loop before
/// it, only limits the scope of the variables inside. It is often a sign that the code
/// inside wants to be a method of its own, or a leftover of a removed condition.
pub(crate) struct BareBlock(RuleInfo);

impl BareBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "bare-block",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a block stands among statements without a statement that owns it",
        ))
    }
}

impl Default for BareBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BareBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(BLOCK)
            .filter(|b| b.parent().is_some_and(|p| p.kind() == BLOCK || p.kind() == SWITCH_GROUP))
            .collect();
        for block in found {
            let Some(brace) = block.first_token() else { continue };
            let range = brace.text_range();
            let span = tx0_diagnostics::Span::new(range.start, range.end);
            cx.report_span(span, crate::symbol(block), "this block belongs to no statement").emit();
        }
    }
}
