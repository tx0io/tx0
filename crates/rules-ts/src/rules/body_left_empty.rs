use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARROW_FUNCTION, BLOCK, CONSTRUCTOR};

use super::{info, shape};

/// An empty function either stands for work that was never written or is a deliberate
/// no-op. A comment inside tells readers which, and keeps the no-op from being
/// "completed" by mistake.
///
/// Reported are function declarations, function expressions, methods and accessors with an
/// empty block body and no comment, except constructors, which have their own rule, and
/// arrow functions, which are the usual way to write a no-op callback.
pub(crate) struct BodyLeftEmpty(RuleInfo);

impl BodyLeftEmpty {
    pub(crate) fn new() -> Self {
        Self(info(
            "body-left-empty",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a function or method has an empty body without a comment that says why",
        ))
    }
}

impl Default for BodyLeftEmpty {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BodyLeftEmpty {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for function in shape::functions(cx).collect::<Vec<_>>() {
            if function.kind() == ARROW_FUNCTION || function.kind() == CONSTRUCTOR {
                continue;
            }
            let Some(block) = function.child(BLOCK) else { continue };
            if block.children().next().is_some()
                || crate::syntax::contains_comment(block)
                || block.text().contains(&b'/')
            {
                continue;
            }
            let Some(head) = shape::head(function) else { continue };
            let message = format!("{} has an empty body", shape::function_label(function));
            cx.report_span(shape::span_of(head), crate::symbol(function), message).emit();
        }
    }
}
