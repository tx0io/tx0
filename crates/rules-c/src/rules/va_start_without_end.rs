use super::info;
use crate::facts::{Calls, function_of};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// Every `va_start` and `va_copy` needs a `va_end` in the same function before it
/// returns; without it the behaviour is undefined, and on some platforms memory or
/// registers saved for the list are not released.
pub(crate) struct VaStartWithoutEnd(RuleInfo);

impl VaStartWithoutEnd {
    pub(crate) fn new() -> Self {
        Self(info(
            "va-start-without-end",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a function starts reading its variable arguments with `va_start` or `va_copy` but never calls `va_end`",
        ))
    }
}

impl Default for VaStartWithoutEnd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VaStartWithoutEnd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let starts = Calls::named(cx, &[b"va_start", b"va_copy"]);
        if starts.is_empty() {
            return;
        }
        let ends = Calls::named(cx, &[b"va_end"]);
        for start in starts {
            let Some(function) = function_of(start.node) else { continue };
            let range = function.text_range();
            let ended = ends.iter().any(|e| {
                let r = e.node.text_range();
                r.start >= range.start && r.end <= range.end
            });
            if ended || crate::syntax::has_directive(function) {
                continue;
            }
            let name = String::from_utf8_lossy(start.name()).into_owned();
            cx.report(start.node, format!("`{name}` has no `va_end` in this function")).emit();
        }
    }
}
