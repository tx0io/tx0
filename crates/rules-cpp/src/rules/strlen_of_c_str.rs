use tx0_diagnostics::{Applicability, Edit, Span};

use crate::cxx::{MemberCall, string_variable};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `strlen(s.c_str())` walks the characters to find the terminating zero, while `s.size()` is
/// stored; the two also differ when `s` holds a zero byte. The fix uses `size()`.
pub(crate) struct StrlenOfCStr(RuleInfo);

impl StrlenOfCStr {
    pub(crate) fn new() -> Self {
        Self(info(
            "strlen-of-c-str",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "`strlen` measures `c_str()` of a string, whose length the string already knows",
        ))
    }
}

impl Default for StrlenOfCStr {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StrlenOfCStr {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("c_str") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"strlen"]) {
            let Some(arguments) = call.arguments() else { continue };
            let [only] = arguments.as_slice() else { continue };
            let Some(inner) = MemberCall::of(unparen(*only)).filter(|c| c.name == b"c_str") else { continue };
            if !string_variable(cx, &scopes, inner.object) {
                continue;
            }
            let range = call.node.text_range();
            let replacement = format!("{}.size()", cx.text_of(inner.object));
            cx.report(call.node, "`strlen` measures a string whose length is known")
                .fix(
                    Applicability::Safe,
                    format!("write `{replacement}`"),
                    vec![Edit { span: Span::new(range.start, range.end), replacement: replacement.clone() }],
                )
                .emit();
        }
    }
}
