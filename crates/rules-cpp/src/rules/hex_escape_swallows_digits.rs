use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{LITERAL, STRING_LITERAL};
use tx0_rule::{Context, Rule};

use super::info;

/// `"\x01FIND"` meant as the byte 1 followed by `FIND`: a `\x` escape takes in every
/// hexadecimal digit after it, so the string holds `\x01F` and then `IND`. Splitting the
/// literal, `"\x01" "FIND"`, ends the escape.
///
/// A narrow string accepts only escapes whose value fits a byte, so in code that compiles
/// the extra digits follow leading zeros. Such an escape, `"\x0ff"`, may be meant as written;
/// the rule reports it only when a letter that is no hexadecimal digit follows right after
/// the digits, so that the escape cuts a word in two.
pub(crate) struct HexEscapeSwallowsDigits(RuleInfo);

impl HexEscapeSwallowsDigits {
    pub(crate) fn new() -> Self {
        Self(info(
            "hex-escape-swallows-digits",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a hexadecimal escape in a string takes in the first letters of the word after it",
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
                        let end = i + 2 + digits;
                        if digits > 2 && text.get(end).is_some_and(u8::is_ascii_alphabetic) {
                            long = Some((
                                String::from_utf8_lossy(&text[i..end]).into_owned(),
                                String::from_utf8_lossy(&text[i + 4..end]).into_owned(),
                            ));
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
            let Some((escape, taken)) = long else { continue };
            cx.report(
                literal,
                format!("the escape `{escape}` takes in `{taken}`, the start of the word after it"),
            )
            .note("end the escape by splitting the string")
            .emit();
        }
    }
}
