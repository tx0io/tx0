use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, STRING_LIT, TSTRING};
use tx0_rule::{Context, Rule};

use crate::api::{Args, builtin_callee};
use crate::scope::Scopes;
use crate::syntax::unparen;

use super::info;

/// A t-string evaluates to a `Template` that keeps the literal parts and the values apart for
/// a processing function; `print(t"Hi {name}")` or `str(t"...")` shows its representation, not
/// the greeting. An f-string, or a function that renders the template, was meant.
pub(crate) struct TstringPrintedRaw(RuleInfo);

impl TstringPrintedRaw {
    pub(crate) fn new() -> Self {
        Self(info(
            "tstring-printed-raw",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a t-string is printed, logged or turned into a `str` directly, which shows the template object instead of the text",
        ))
    }
}

impl Default for TstringPrintedRaw {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TstringPrintedRaw {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("t\"") && !cx.text().contains("t'") {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(crate::api::callee_last(call), Some(b"print" | b"str")) {
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            let Some(template) = args
                .positional
                .iter()
                .map(|a| unparen(*a))
                .find(|a| a.kind() == STRING_LIT && a.children().any(|c| c.kind() == TSTRING))
            else {
                continue;
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if let Some(name) = builtin_callee(scopes, call) {
                cx.report(template, format!("`{name}` shows the template object, not the rendered text"))
                    .emit();
            }
        }
    }
}
