use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::{info, testing};

/// A regular expression with the `g` flag keeps the position of its last match in
/// `lastIndex` and starts the next search from there. Testing Library tests it against
/// one element after another, so it fails on elements it should match.
///
/// Reported are `getBy`, `queryBy`, `findBy` and the `All` forms whose argument is a
/// regular expression literal with the `g` flag.
pub(crate) struct GlobalRegexInQuery(RuleInfo);

impl GlobalRegexInQuery {
    pub(crate) fn new() -> Self {
        Self(info(
            "global-regex-in-query",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a Testing Library query is given a regular expression with the `g` flag, which matches only every other time",
        ))
    }
}

impl Default for GlobalRegexInQuery {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GlobalRegexInQuery {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("@testing-library/") {
            return;
        }
        if !cx.text().contains("By") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = testing::query(call) else { continue };
            for arg in crate::syntax::arguments(call) {
                if crate::regex::literal(arg).is_some_and(|l| l.flags.contains('g')) {
                    cx.report(arg, format!("`{name}` with a `g` regular expression skips every other match"))
                        .emit();
                }
            }
        }
    }
}
