use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::regex::{ClassItem, Kind, escape_char, parse, patterns, walk};
use crate::syntax::recovered;

/// `/\x1f/`, `/\u0000/`: control characters other than tab and line breaks hardly ever
/// appear in text a program matches. A pattern with one usually comes from a string with
/// a single backslash where two were meant, as `new RegExp("\x1b")`, or matches binary data
/// that a byte array handles better.
///
/// Characters below U+0020 count, except tab, line feed and carriage return, whether
/// written as an escape or literally. Ranges such as `[\x00-\x7f]`, which select a block of
/// characters on purpose, are left alone.
pub(crate) struct PatternControlCode(RuleInfo);

impl PatternControlCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "pattern-control-code",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a pattern matches a control code below U+0020 other than tab or a line break",
        ))
    }
}

impl Default for PatternControlCode {
    fn default() -> Self {
        Self::new()
    }
}

fn control(c: char) -> bool {
    u32::from(c) < 0x20 && !['\t', '\n', '\r'].contains(&c)
}

impl Rule for PatternControlCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in patterns(cx).iter() {
            let flags = found.flags.as_deref().unwrap_or("");
            let Some(parsed) = parse(&found.text, flags.contains('u') || flags.contains('v')) else {
                continue;
            };
            let mut nodes = Vec::new();
            walk(&parsed, &mut nodes);
            let hit = nodes.iter().any(|n| match &n.kind {
                Kind::Char(c) => control(*c),
                Kind::Escape(e) => {
                    (e.starts_with('x') || e.starts_with('u')) && escape_char(e).is_some_and(control)
                }
                Kind::Class { items, .. } => items.iter().any(|i| match i {
                    ClassItem::Char(c) => control(*c),
                    ClassItem::Range(..) | ClassItem::Set(_) => false,
                }),
                _ => false,
            });
            let node = cx.tree().node(found.node);
            if hit && !recovered(node) {
                cx.report(node, "this pattern matches a control character").emit();
            }
        }
    }
}
