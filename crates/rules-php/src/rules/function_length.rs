use tx0_config::{RuleInfo, Tier};
use tx0_php::kind::{ARROW_FN, BLOCK};
use tx0_rule::{Context, Rule};

use super::info_with;
use super::metrics::{code_lines, functions};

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

impl Rule for FunctionLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let mut found = Vec::new();
        for (function, name, at) in functions(cx) {
            if function.kind() == ARROW_FN {
                continue;
            }
            let Some(body) = function.child(BLOCK) else { continue };
            let lines = code_lines(cx, body);
            if i64::try_from(lines).unwrap_or(i64::MAX) > max {
                found.push((at, name, lines));
            }
        }
        for (at, name, lines) in found {
            cx.report(at, format!("{name} has {lines} lines of code, more than {max}"))
                .note("split it into functions that each do one thing")
                .emit();
        }
    }
}
