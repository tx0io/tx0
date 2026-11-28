use tx0_c::kind::{FUNCTION_DEF, INCLUDE_DIRECTIVE, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// An `#include` below a function definition: the declarations it brings are invisible
/// to the code above, and a header included in the middle of a file is easy to miss when
/// reading what the file depends on.
///
/// Only includes at the top level count, not those inside a declaration, as tables built
/// from an included list are.
pub(crate) struct IncludeAfterCode(RuleInfo);

impl IncludeAfterCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "include-after-code",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `#include` comes after the first function definition of the file",
        ))
    }
}

impl Default for IncludeAfterCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IncludeAfterCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let Some(first) =
            cx.nodes_of(FUNCTION_DEF).find(|f| f.parent().is_some_and(|p| p.kind() == TRANSLATION_UNIT))
        else {
            return;
        };
        let after = first.text_range().end;
        let late: Vec<_> = cx
            .nodes_of(INCLUDE_DIRECTIVE)
            .filter(|d| {
                d.text_range().start > after && d.parent().is_some_and(|p| p.kind() == TRANSLATION_UNIT)
            })
            .collect();
        for directive in late {
            cx.report(directive, "this `#include` comes after code that cannot see what it declares").emit();
        }
    }
}
