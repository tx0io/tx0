use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{LITERAL, STRING};

use super::info;
use crate::syntax::recovered;

/// `"Hello ${name}"`: placeholders are only replaced in template literals, written with
/// backticks. In a string with quotes, `${name}` is kept as it is.
///
/// A string is reported when it contains `${` followed by a name or a member access and a
/// closing `}`, as a placeholder would be written. Some libraries use the same syntax for
/// templates of their own that they fill in later, as editors and build tools do for
/// their variables, which is why the rule is strict.
pub(crate) struct TemplateInString(RuleInfo);

impl TemplateInString {
    pub(crate) fn new() -> Self {
        Self(info(
            "template-in-string",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a string with quotes contains a `${...}` placeholder, which is not replaced",
        ))
    }
}

impl Default for TemplateInString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TemplateInString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == STRING) else { continue };
            if !has_placeholder(token.text()) || recovered(literal) {
                continue;
            }
            cx.report(literal, "this string contains a placeholder that is not replaced")
                .note("placeholders work only in template literals, written with backticks")
                .emit();
        }
    }
}

/// Whether the text has `${name}` or `${a.b}`.
fn has_placeholder(text: &[u8]) -> bool {
    let mut rest = text;
    while let Some(at) = rest.windows(2).position(|w| w == b"${") {
        let after = &rest[at + 2..];
        let Some(end) = after.iter().position(|&b| b == b'}') else { return false };
        let inner = after[..end].trim_ascii();
        let first_ok = inner.first().is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_' || *b == b'$');
        if first_ok && inner.iter().all(|b| b.is_ascii_alphanumeric() || b"_$.".contains(b)) {
            return true;
        }
        rest = &after[end..];
    }
    false
}
