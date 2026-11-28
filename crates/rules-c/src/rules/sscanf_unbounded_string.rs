use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::scanf_unbounded_string::unbounded;
use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::literal_string;

/// `sscanf(line, "%s %d", name, &n)`: `%s` and `%[` without a width copy a whole word of
/// the input, so a destination smaller than the input string can overflow. Code that
/// sizes the destination after the input is safe, which is why this is apart from
/// `scanf-unbounded-string`; a width makes the limit visible either way.
pub(crate) struct SscanfUnboundedString(RuleInfo);

impl SscanfUnboundedString {
    pub(crate) fn new() -> Self {
        Self(info(
            "sscanf-unbounded-string",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-120"],
            "`sscanf` copies a word of its input into a buffer with no limit on its length",
        ))
    }
}

impl Default for SscanfUnboundedString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SscanfUnboundedString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["sscanf"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"sscanf"]) {
            if !library_function(&scopes, call.name()) {
                continue;
            }
            let Some(args) = call.arguments() else { continue };
            let Some(format) = args.get(1).copied() else { continue };
            let Some(text) = literal_string(format) else { continue };
            let Some(conversion) = unbounded(&text) else { continue };
            if !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(format, format!("`{conversion}` lets `sscanf` copy a word of any length"))
                .note("give the conversion a width one less than the size of the buffer")
                .emit();
        }
    }
}
