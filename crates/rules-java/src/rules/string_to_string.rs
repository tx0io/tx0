use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::calls_named;
use crate::scope::Scopes;
use crate::types::{STRING, type_of};

/// `name.toString()` on a `String` returns the string itself, so the call only adds noise.
/// The fix removes it; it is unsafe because the call throws for `null`, and code could rely
/// on that.
pub(crate) struct StringToString(RuleInfo);

impl StringToString {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-to-string",
            Tier::Recommended,
            Level::Warning,
            &["style"],
            "a `String` is converted to a `String` with `toString()`",
        ))
    }
}

impl Default for StringToString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringToString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["toString"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["toString"]) {
            let Some(receiver) = call.receiver else { continue };
            if call.arg_count() == 0 && type_of(&scopes, receiver) == Some(STRING) {
                found.push((node, receiver));
            }
        }
        for (node, receiver) in found {
            let span = Span::new(receiver.text_range().end, node.text_range().end);
            let edit = Edit { span, replacement: String::new() };
            cx.report(node, "`toString()` is called on a `String`")
                .fix(Applicability::Unsafe, "remove the call", vec![edit])
                .emit();
        }
    }
}
