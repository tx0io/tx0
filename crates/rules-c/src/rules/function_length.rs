use tx0_c::kind::FUNCTION_DEF;
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{defined_name, info_with};

/// A long function does many things, and is hard to read, test and change. The length is
/// the number of lines of the body, braces included, that hold code; blank lines and
/// lines with only comments do not count. The maximum is the parameter `max`, 100 by
/// default.
pub(crate) struct FunctionLength(RuleInfo);

impl FunctionLength {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "function-length",
            Tier::Strict,
            &["maintainability"],
            "a function body has more lines of code than the configured maximum",
            &[("max", 100, "the most lines with code a function body may have")],
        ))
    }
}

impl Default for FunctionLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FunctionLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for def in cx.nodes_of(FUNCTION_DEF) {
            let Some(body) = def.children().last() else { continue };
            if super::surely_within(cx.text(), body, max) {
                continue;
            }
            let lines = super::code_lines(cx.text(), body);
            if i64::try_from(lines).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let Some((name, at)) = defined_name(def) else { continue };
            cx.report(at, format!("`{name}` has {lines} lines of code, more than {max}"))
                .note("split it into functions that each do one thing")
                .emit();
        }
    }
}
