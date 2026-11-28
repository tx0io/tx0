use tx0_c::kind::{CHAR_LITERAL, LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `c == 'ab'` or `'\n\r'`: a character constant with more than one character is an `int`
/// whose value the compiler chooses, so it compares equal to no single character. A string
/// or two constants was meant.
///
/// Plain constants count, without a prefix, whose characters are ASCII; an escape sequence
/// is one character. Four-character codes such as `'RIFF'` are written so on purpose in
/// some code, so the rule is not in the default set.
pub(crate) struct MultiCharacterConstant(RuleInfo);

impl MultiCharacterConstant {
    pub(crate) fn new() -> Self {
        Self(info(
            "multi-character-constant",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a character constant holds several characters, which gives a value the compiler chooses",
        ))
    }
}

impl Default for MultiCharacterConstant {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MultiCharacterConstant {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == CHAR_LITERAL) else { continue };
            let Some(count) = characters(token.text()).filter(|c| *c > 1) else { continue };
            cx.report(literal, format!("this character constant holds {count} characters"))
                .note("its value is up to the compiler; use a string, or one character per constant")
                .emit();
        }
    }
}

/// The number of characters of a plain character constant written in ASCII, an escape
/// sequence counting as one; `None` for other spellings.
fn characters(text: &[u8]) -> Option<usize> {
    let inner = text.strip_prefix(b"'")?.strip_suffix(b"'")?;
    if !inner.is_ascii() {
        return None;
    }
    let mut count = 0;
    let mut i = 0;
    while i < inner.len() {
        if inner[i] == b'\\' {
            i += 1;
            match inner.get(i)? {
                b'x' => {
                    i += 1;
                    while inner.get(i).is_some_and(u8::is_ascii_hexdigit) {
                        i += 1;
                    }
                }
                b'0'..=b'7' => {
                    let start = i;
                    while i < start + 3 && inner.get(i).is_some_and(|b| (b'0'..=b'7').contains(b)) {
                        i += 1;
                    }
                }
                b'u' | b'U' => return None,
                _ => i += 1,
            }
        } else {
            i += 1;
        }
        count += 1;
    }
    Some(count)
}

#[cfg(test)]
mod tests {
    use super::characters;

    #[test]
    fn counting() {
        assert_eq!(characters(b"'a'"), Some(1));
        assert_eq!(characters(b"'\\n'"), Some(1));
        assert_eq!(characters(b"'\\x41'"), Some(1));
        assert_eq!(characters(b"'\\101'"), Some(1));
        assert_eq!(characters(b"'ab'"), Some(2));
        assert_eq!(characters(b"'\\n\\r'"), Some(2));
        assert_eq!(characters(b"L'ab'"), None);
    }
}
