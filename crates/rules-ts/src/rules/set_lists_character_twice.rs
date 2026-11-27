use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::regex::{ClassItem, Kind, parse, patterns, walk};
use crate::syntax::recovered;

/// `/[a-zA-Z_a]/`, `/[.,;.]/`: a character that a class
/// already contains, alone or in a range, adds nothing when it is listed again. It often
/// shows a typo, as `[A-z]` for `[A-Za-z]` would, or a range that is wider than meant.
///
/// Characters and ranges are compared as written; classes such as `\d` are not expanded.
/// Letters are compared with their case, also under the `i` flag.
pub(crate) struct SetListsCharacterTwice(RuleInfo);

impl SetListsCharacterTwice {
    pub(crate) fn new() -> Self {
        Self(info(
            "set-lists-character-twice",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a `[...]` set in a pattern lists one character twice",
        ))
    }
}

impl Default for SetListsCharacterTwice {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SetListsCharacterTwice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in patterns(cx).iter() {
            let flags = found.flags.as_deref().unwrap_or("");
            if flags.contains('v') {
                continue;
            }
            let Some(parsed) = parse(&found.text, flags.contains('u')) else { continue };
            let mut nodes = Vec::new();
            walk(&parsed, &mut nodes);
            let duplicate = nodes.iter().find_map(|n| match &n.kind {
                Kind::Class { items, .. } => duplicate(items),
                _ => None,
            });
            let node = cx.tree().node(found.node);
            if let Some(c) = duplicate.filter(|_| !recovered(node)) {
                let shown = if c.is_ascii_graphic() || c == ' ' {
                    c.to_string()
                } else {
                    c.escape_unicode().to_string()
                };
                cx.report(
                    node,
                    format!("a character class in this pattern contains `{shown}` more than once"),
                )
                .emit();
            }
        }
    }
}

/// A character that a class contains twice.
fn duplicate(items: &[ClassItem]) -> Option<char> {
    let ranges: Vec<(char, char)> = items
        .iter()
        .filter_map(|i| match *i {
            ClassItem::Char(c) => Some((c, c)),
            ClassItem::Range(a, b) if a <= b => Some((a, b)),
            _ => None,
        })
        .collect();
    for (i, &(a, b)) in ranges.iter().enumerate() {
        for &(c, d) in &ranges[i + 1..] {
            if c <= b && a <= d {
                return Some(if c > a { c } else { a });
            }
        }
    }
    None
}
