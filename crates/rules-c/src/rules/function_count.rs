use tx0_c::kind::FUNCTION_DEF;
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// A file with very many functions mixes several concerns and is hard to find one's way
/// in. The count is that of function definitions; the first one over the maximum is
/// reported.
pub(crate) struct FunctionCount(RuleInfo);

impl FunctionCount {
    pub(crate) fn new() -> Self {
        Self(super::info_with(
            "function-count",
            Tier::Strict,
            &["maintainability"],
            "a file defines more functions than the configured maximum",
            &[("max", 60, "the most function definitions a file may hold")],
        ))
    }
}

impl Default for FunctionCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FunctionCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let Some(over) = cx.nodes_of(FUNCTION_DEF).nth(max) else { return };
        let count = cx.nodes_of(FUNCTION_DEF).count();
        let Some((_, name)) = super::defined_name(over) else { return };
        cx.report(name, format!("this file defines {count} functions, more than {max}")).emit();
    }
}
