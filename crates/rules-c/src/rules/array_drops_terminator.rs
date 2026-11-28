use tx0_c::kind::{ARRAY_DECLARATOR, CHAR_KW, DECLARATION, EQ, INIT_DECLARATOR, NAME, SPECIFIERS};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::facts::constant;
use crate::scope::Scopes;
use crate::syntax::literal_string;

/// `char code[3] = "abc";`: C allows a string literal to fill an array exactly, dropping
/// its terminating zero, so the array is not a string, and `strlen` or `printf("%s")` on it
/// read past its end. An array one longer, or `char code[] = "abc"`, keeps the zero.
///
/// The length must be written with literals and the initializer with string literals
/// only. Arrays declared `const`, which are tables of characters filled exactly on
/// purpose, and arrays marked `nonstring` are left alone.
pub(crate) struct ArrayDropsTerminator(RuleInfo);

impl ArrayDropsTerminator {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-drops-terminator",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-170"],
            "a character array is initialized with a string exactly as long as the array, leaving out the terminating zero",
        ))
    }
}

impl Default for ArrayDropsTerminator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrayDropsTerminator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INIT_DECLARATOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for init in cx.nodes_of(INIT_DECLARATOR) {
            let Some(array) = init.first_child().filter(|d| d.kind() == ARRAY_DECLARATOR) else { continue };
            let mut parts = array.children();
            let (Some(name), Some(size)) = (parts.next(), parts.next()) else { continue };
            if name.kind() != NAME || init.child_token(EQ).is_none() {
                continue;
            }
            let Some(length) = constant(size).filter(|l| *l > 0) else { continue };
            let Some(text) = init.children().last().and_then(literal_string) else { continue };
            let specifiers =
                init.parent().filter(|p| p.kind() == DECLARATION).and_then(|d| d.child(SPECIFIERS));
            if !specifiers.is_some_and(|s| s.child_tokens().any(|t| t.kind() == CHAR_KW)) {
                continue;
            }
            // Constant tables of characters, and arrays marked as not being strings, are
            // filled exactly on purpose.
            let constant_table =
                specifiers.is_some_and(|s| s.child_tokens().any(|t| t.kind() == tx0_c::kind::CONST_KW));
            let marked = cx.text_of(init).contains("nonstring");
            if constant_table || marked {
                continue;
            }
            let Some(chars) = decoded_length(&text) else { continue };
            if chars != length || !as_written(&scopes, init) {
                continue;
            }
            cx.report(
                init,
                format!("the string fills all {length} bytes of the array, so it has no terminating zero"),
            )
            .note("make the array one byte longer, or leave its length out, if it is meant to be a string")
            .emit();
        }
    }
}

/// The number of characters a string literal's contents stand for, escapes decoded.
/// `None` for escapes whose width is not plain, such as universal character names.
fn decoded_length(text: &[u8]) -> Option<i128> {
    let mut count = 0;
    let mut i = 0;
    while i < text.len() {
        if text[i] == b'\\' {
            let next = *text.get(i + 1)?;
            i += 2;
            if next == b'x' {
                while i < text.len() && text[i].is_ascii_hexdigit() {
                    i += 1;
                }
            } else if (b'0'..=b'7').contains(&next) {
                let mut digits = 1;
                while digits < 3 && i < text.len() && (b'0'..=b'7').contains(&text[i]) {
                    i += 1;
                    digits += 1;
                }
            } else if next == b'u' || next == b'U' {
                return None;
            }
        } else if !text[i].is_ascii() {
            return None;
        } else {
            i += 1;
        }
        count += 1;
    }
    Some(count)
}
