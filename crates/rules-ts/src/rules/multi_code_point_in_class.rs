use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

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
            let mut previous: Option<char> = None;
            let mut problem = None;
            for c in found.text.chars() {
                if escaped {
                    escaped = false;
                    previous = Some(c);
                    continue;
                }
                match c {
                    '\\' => escaped = true,
                    '[' if !in_class => in_class = true,
                    ']' if in_class => in_class = false,
                    _ if in_class => {
                        let joiner = matches!(c, '\u{300}'..='\u{36f}' | '\u{fe00}'..='\u{fe0f}' | '\u{200d}' | '\u{1f3fb}'..='\u{1f3ff}');
                        if joiner && previous.is_some_and(|p| p != '[') {
                            problem = Some("this class splits a character made of several code points");
                        } else if !unicode && u32::from(c) > 0xffff {
                            problem = Some(
                                "without the `u` flag, this class splits a character into two code units",
                            );
                        }
                    }
                    _ => {}
                }
                previous = Some(c);
            }
            if let Some(message) = problem {
                cx.report(cx.tree().node(found.node), message).emit();
            }
        }
    }
}
