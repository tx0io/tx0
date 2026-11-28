use tx0_c::kind::INCLUDE_DIRECTIVE;
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// A file that includes very many headers depends on much of the project and is
/// rebuilt whenever any of them changes; it usually does too many things.
pub(crate) struct IncludeCount(RuleInfo);

impl IncludeCount {
    pub(crate) fn new() -> Self {
        Self(super::info_with(
            "include-count",
            Tier::Strict,
            &["maintainability"],
            "a file includes more headers than the configured maximum",
            &[("max", 30, "the most `#include` directives a file may hold")],
        ))
    }
}

impl Default for IncludeCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IncludeCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let Some(over) = cx.nodes_of(INCLUDE_DIRECTIVE).nth(max) else { return };
        let count = cx.nodes_of(INCLUDE_DIRECTIVE).count();
        cx.report(over, format!("this file has {count} includes, more than {max}")).emit();
    }
}
