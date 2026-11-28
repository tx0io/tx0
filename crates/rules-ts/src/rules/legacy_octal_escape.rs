use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{JSX_ATTRIBUTE, LITERAL, STRING};

use super::info;
use super::string_escapes::escapes;

/// `"\251"` is a legacy octal escape for `©`, and `"\8"` an escape of the digit itself.
/// Both are left over from early JavaScript: they are syntax errors in strict code,
/// modules and templates, and hard to read anywhere. `"\xA9"` or `"©"` say the same.
///
/// Reported are escapes of a digit other than `\0` alone in string literals.
pub(crate) struct LegacyOctalEscape(RuleInfo);

impl LegacyOctalEscape {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-octal-escape",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a string uses a legacy octal escape or escapes a digit",
        ))
    }
}

impl Default for LegacyOctalEscape {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LegacyOctalEscape {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            if literal.parent().is_some_and(|p| p.kind() == JSX_ATTRIBUTE) {
                continue;
            }
            let Some(token) = literal.first_token().filter(|t| t.kind() == STRING) else { continue };
            let Ok(text) = std::str::from_utf8(token.text()) else { continue };
            for escape in escapes(text) {
                let legacy = match escape.next {
                    '0' => escape.after.is_some_and(|c| c.is_ascii_digit()),
                    c => c.is_ascii_digit(),
                };
                if legacy {
                    let start = token.text_range().start + u32::try_from(escape.at).unwrap_or(0);
                    let message =
                        format!("`\\{}` is a legacy octal escape; write `\\x` or `\\u` instead", escape.next);
                    cx.report_span(Span::new(start, start + 2), crate::symbol(literal), message).emit();
                }
            }
        }
    }
}
