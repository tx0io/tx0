use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BINARY_EXPR, CALL_EXPR, FSTRING, PERCENT, PLUS, STRING_LIT};
use tx0_rule::{Context, Rule, Triggers};

use crate::api::{method_call, only_argument};

use super::info;

/// `mark_safe` tells Django that a string is finished HTML and must not be escaped. When the
/// string is built with an f-string, `%`, `format` or `+`, the values put into it, which may
/// come from users, end up in the page unescaped. `format_html` escapes the values and marks
/// the result safe.
pub(crate) struct MarkSafeFormatted(RuleInfo);

impl MarkSafeFormatted {
    pub(crate) fn new() -> Self {
        Self(info(
            "mark-safe-formatted",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-79"],
            "`mark_safe` is given a string built by formatting, so the values put into it are not escaped",
        ))
    }
}

impl Default for MarkSafeFormatted {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MarkSafeFormatted {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child() else { continue };
            if callee.text() != b"mark_safe" && !callee.text().ends_with(b".mark_safe") {
                continue;
            }
            let Some(arg) = only_argument(call) else { continue };
            let formatted = (arg.kind() == STRING_LIT && arg.child(FSTRING).is_some())
                || (arg.kind() == BINARY_EXPR
                    && arg.child_tokens().any(|t| t.kind() == PERCENT || t.kind() == PLUS))
                || method_call(arg).is_some_and(|(_, m)| m == b"format");
            if formatted {
                cx.report(
                    arg,
                    "this string is built by formatting, so `mark_safe` lets the values in unescaped",
                )
                .emit();
            }
        }
    }
}
