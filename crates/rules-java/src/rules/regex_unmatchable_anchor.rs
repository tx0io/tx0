use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Node, consumes, items, matches_char, sites, walk};
use crate::scope::Scopes;

/// `a^b` can never match: `^` matches at the start of the input, where no `a` can come
/// before it. Likewise `$` matches only at the end, or before a final line terminator, so
/// `$b` followed by a character other than a line terminator never matches, and `\A` and
/// `\z` mark the very start and end. With the `MULTILINE` flag `^` and `$` also match at
/// line breaks, and are left alone.
///
/// Reported is `^` or `\A` after something that always consumes a character, and `$`, `\Z`
/// or `\z` before something that always consumes a character other than a line
/// terminator, within one sequence of the pattern.
pub(crate) struct RegexUnmatchableAnchor(RuleInfo);

impl RegexUnmatchableAnchor {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-unmatchable-anchor",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a ^ or $ in a regular expression stands where it can never match, so the pattern never matches",
        ))
    }
}

impl Default for RegexUnmatchableAnchor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexUnmatchableAnchor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            let multiline = !site.flags_known() || site.has_flag("MULTILINE", 'm');
            let mut bad = false;
            walk(root, &mut |node, _| {
                if !matches!(node, Node::Seq(_)) {
                    return;
                }
                let list = items(node);
                for (i, item) in list.iter().enumerate() {
                    let Node::Anchor(anchor) = item else { continue };
                    let before = list[..i].iter().any(consumes);
                    let after_any = list[i + 1..].iter().any(consumes);
                    let after_text = list[i + 1..].iter().any(|n| {
                        consumes(n)
                            && matches_char(n, '\n') == Some(false)
                            && matches_char(n, '\r') == Some(false)
                    });
                    bad |= match anchor {
                        '^' => before && !multiline,
                        'A' => before,
                        '$' => after_text && !multiline,
                        'Z' => after_text,
                        'z' => after_any,
                        _ => false,
                    };
                }
            });
            if bad {
                found.push((
                    site.node,
                    "an anchor of this regular expression stands where it can never match".to_owned(),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
