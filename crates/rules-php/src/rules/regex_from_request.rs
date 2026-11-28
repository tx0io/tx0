use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::regex_delimiter::PREG;
use super::{info, report_input};
use crate::syntax::calls;

/// `preg_match('/' . $_GET['q'] . '/', $text)`: a pattern built from the request lets the
/// sender write a pattern that takes the server a very long time to match, or change what
/// it matches. `preg_quote` around the value makes it literal.
pub(crate) struct RegexFromRequest(RuleInfo);

impl RegexFromRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-from-request",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-1333"],
            "a regular expression is built from request input",
        ))
    }
}

impl Rule for RegexFromRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let sinks: Vec<_> = calls(cx)
            .filter(|c| PREG.contains(&c.name()))
            .filter_map(|c| Some((c.node, c.arg(0)?)))
            .collect();
        for (call, arg) in sinks {
            report_input(cx, call, arg, "the pattern", "quote the value with `preg_quote`");
        }
    }
}
