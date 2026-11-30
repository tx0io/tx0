use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::regex::{Kind, Node, parse, patterns};
use crate::syntax::recovered;

/// `/^yes|no$/`: `|` binds weaker than anything else in a pattern, so `^` applies to the
/// first alternative only and `$` to the last. The pattern matches any text that starts
/// with `yes` or ends with `no`, not the two words alone; `/^(?:yes|no)$/` was meant.
///
/// A pattern is reported when it has several alternatives at the top level, the first
/// starts with `^` or the last ends with `$`, and some alternative is not anchored on that
/// side.
///
/// Two forms say that the anchors are meant for single alternatives and are left alone: a
/// pattern with the `g` flag whose every alternative is anchored at one end, as in
/// `s.replace(/^"|"$/g, "")`, which trims both ends, and a pattern with an alternative
/// anchored at both ends, as in `/^b$|base64/`.
pub(crate) struct RegexAnchorScope(RuleInfo);

impl RegexAnchorScope {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-anchor-scope",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`^` or `$` applies to one alternative of a regular expression while it looks meant for all",
        ))
    }
}

impl Default for RegexAnchorScope {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexAnchorScope {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in patterns(cx).iter() {
            let flags = found.flags.as_deref().unwrap_or("");
            let Some(parsed) = parse(&found.text, flags.contains('u') || flags.contains('v')) else {
                continue;
            };
            if parsed.len() < 2 {
                continue;
            }
            let starts = |alt: &Vec<Node>| alt.first().is_some_and(|n| n.kind == Kind::Anchor('^'));
            let ends = |alt: &Vec<Node>| alt.last().is_some_and(|n| n.kind == Kind::Anchor('$'));
            let partial_start = parsed.first().is_some_and(starts) && !parsed.iter().all(starts);
            let partial_end = parsed.last().is_some_and(ends) && !parsed.iter().all(ends);
            let trims = flags.contains('g') && parsed.iter().all(|a| starts(a) || ends(a));
            let whole = parsed.iter().any(|a| starts(a) && ends(a));
            if trims || whole {
                continue;
            }
            let node = cx.tree().node(found.node);
            if (partial_start || partial_end) && !recovered(node) {
                cx.report(node, "the anchors in this pattern apply only to the first or last alternative")
                    .note("group the alternatives, as in `^(?:a|b)$`, to anchor all of them")
                    .emit();
            }
        }
    }
}
