use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{INT_LITERAL, LITERAL};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `int code = 010;` is eight, not ten: a leading zero makes an integer literal octal.
/// Lining numbers up with zeros, or copying a code such as a ZIP or a permission, changes
/// the value without any warning.
///
/// Reported are integer literals of two or more digits that start with `0`. Where octal is
/// meant, as for file permissions such as `0644`, a suppression with a reason says so.
pub(crate) struct OctalLiteral(RuleInfo);

impl OctalLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "octal-literal",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an integer literal starts with `0`, which makes it octal",
        ))
    }
}

impl Default for OctalLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OctalLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == INT_LITERAL) else { continue };
            let text = token.text();
            let digits: Vec<u8> = text.iter().copied().filter(|b| *b != b'_').collect();
            let digits = digits.strip_suffix(b"L").or_else(|| digits.strip_suffix(b"l")).unwrap_or(&digits);
            let octal = digits.len() > 1 && digits[0] == b'0' && digits[1..].iter().all(u8::is_ascii_digit);
            if !octal {
                continue;
            }
            let shown = String::from_utf8_lossy(text).into_owned();
            let value = crate::syntax::int_literal(text).map_or(String::from("?"), |(v, _)| v.to_string());
            cx.report(literal, format!("`{shown}` is octal, so its value is {value}"))
                .note("drop the leading zero for a decimal number, or say in a comment that octal is meant")
                .emit();
        }
    }
}
