use tx0_c::kind::{LITERAL, STRING_LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `"\x1bE"` meant as escape followed by `E`: a `\x` escape takes in every hexadecimal
/// digit after it, so the string holds one character, `\x1be`, out of range for `char`,
/// rather than two. Splitting the literal, `"\x1b" "E"`, ends the escape.
pub(crate) struct HexEscapeSwallowsDigits(RuleInfo);

impl HexEscapeSwallowsDigits {
    pub(crate) fn new() -> Self {
        Self(info(
            "hex-escape-swallows-digits",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a hexadecimal escape in a string is followed by more hexadecimal digits, which it takes in too",
        ))
    }
}

impl Default for HexEscapeSwallowsDigits {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HexEscapeSwallowsDigits {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(LITERAL)
            .filter_map(|l| l.first_token().filter(|t| t.kind() == STRING_LITERAL).map(|t| (l, t)))
            .collect();
        for (literal, token) in found {
            let text = token.text();
            // Plain strings only: wide and Unicode strings hold wider characters.
            if !text.starts_with(b"\"") || !text.contains(&b'\\') {
                continue;
            }
            let mut i = 1;
            let mut long = None;
            while i + 1 < text.len() {
                if text[i] == b'\\' {
                    if text[i + 1] == b'x' {
                        let digits = text[i + 2..].iter().take_while(|b| b.is_ascii_hexdigit()).count();
                        if digits > 2 {
                            long = Some(String::from_utf8_lossy(&text[i..i + 2 + digits]).into_owned());
                            break;
                        }
                        i += 2 + digits;
                        continue;
                    }
                    i += 2;
                    continue;
                }
                i += 1;
            }
            let Some(escape) = long else { continue };
            cx.report(literal, format!("the escape `{escape}` takes in all its hexadecimal digits"))
                .note("end the escape by splitting the string")
                .emit();
        }
    }
}
