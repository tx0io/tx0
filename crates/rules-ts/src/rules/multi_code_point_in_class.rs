use std::fmt::Write as _;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, replace};

use super::info;
use crate::regex::patterns;

/// A character class matches one character. Without the `u` flag, an emoji or other
/// character outside the basic plane is two code units, and with or without it, a letter
/// with a combining mark or an emoji with a modifier is several code points. The class
/// then matches each part on its own, such as half of a surrogate pair.
///
/// Reported are literal patterns with a character outside the basic plane in a class and
/// no `u` or `v` flag, and classes with a combining mark, variation selector or zero width
/// joiner after another character.
///
/// A class of marks on their own, as the range `[\u0300-\u036f]` that removes accents
/// after `normalize("NFD")`, splits nothing. Written as raw characters, though, the marks
/// are invisible or attach to the bracket or dash before them. Such a class is reported
/// too, with a safe fix that writes the marks as `\u` escapes.
pub(crate) struct MultiCodePointInClass(RuleInfo);

impl MultiCodePointInClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "multi-code-point-in-class",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a character class contains a character made of several code units or code points, which it splits into separate members",
        ))
    }
}

impl Default for MultiCodePointInClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MultiCodePointInClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in patterns(cx).iter() {
            if !found.literal {
                continue;
            }
            let flags = found.flags.as_deref().unwrap_or("");
            let unicode = flags.contains('u') || flags.contains('v');
            let mut in_class = false;
            let mut escaped = false;
            // Whether the last member of the class is a character that a mark joins.
            let mut joined = false;
            let mut split = None;
            let mut raw_marks = false;
            for c in found.text.chars() {
                if escaped {
                    escaped = false;
                    joined = in_class;
                    continue;
                }
                match c {
                    '\\' => escaped = true,
                    '[' if !in_class => {
                        in_class = true;
                        joined = false;
                    }
                    ']' if in_class => in_class = false,
                    '^' | '-' if in_class => joined = false,
                    _ if in_class => {
                        if joiner(c) && joined {
                            split = Some("this class splits a character made of several code points");
                        } else if !unicode && u32::from(c) > 0xffff {
                            split = Some(
                                "without the `u` flag, this class splits a character into two code units",
                            );
                        } else if joiner(c) {
                            raw_marks = true;
                        }
                        joined |= !joiner(c);
                    }
                    _ => {}
                }
            }
            let node = cx.tree().node(found.node);
            if let Some(message) = split {
                cx.report(node, message).emit();
            } else if raw_marks {
                let escaped: String = cx.text_of(node).chars().map(escape).collect();
                cx.report(
                    node,
                    "this class lists combining marks as raw characters, which are invisible in the source",
                )
                .note("the class is right, but a reader cannot see which characters it holds")
                .fix(Applicability::Safe, "write them as `\\u` escapes", vec![replace(node, escaped)])
                .emit();
            }
        }
    }
}

/// Whether a character joins the one before it: a combining mark, a variation selector, the
/// zero width joiner or a skin tone modifier.
fn joiner(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{fe00}'..='\u{fe0f}' | '\u{200d}' | '\u{1f3fb}'..='\u{1f3ff}')
}

/// A joining character as an escape that means the same in a pattern with or without the
/// `u` flag, and any other character as it is.
fn escape(c: char) -> String {
    if !joiner(c) {
        return c.to_string();
    }
    let mut units = [0u16; 2];
    c.encode_utf16(&mut units).iter().fold(String::new(), |mut out, u| {
        let _ = write!(out, "\\u{u:04x}");
        out
    })
}
