use tx0_c::kind::ASM_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `asm("mfence")`: assembly ties the code to one architecture and one compiler's
/// syntax, and the compiler cannot check it; a builtin or an intrinsic says the same
/// portably where one exists.
pub(crate) struct InlineAssembly(RuleInfo);

impl InlineAssembly {
    pub(crate) fn new() -> Self {
        Self(info(
            "inline-assembly",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "code is written in assembly with an `asm` statement",
        ))
    }
}

impl Default for InlineAssembly {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InlineAssembly {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(ASM_STMT).collect();
        for stmt in found {
            let Some(keyword) = stmt.first_token() else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(stmt),
                "this code is written in assembly",
            )
            .emit();
        }
    }
}
