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
            let node = cx.tree().node(found.node);
            if (partial_start || partial_end) && !recovered(node) {
                cx.report(node, "the anchors in this pattern apply only to the first or last alternative")
                    .note("group the alternatives, as in `^(?:a|b)$`, to anchor all of them")
                    .emit();
            }
        }
    }
}
