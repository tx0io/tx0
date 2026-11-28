use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};

use super::info;

/// Without `features`, Beautiful Soup picks the best parser it finds, `lxml`, `html5lib` or the
/// standard library's, and they build different trees from the same broken HTML. The same
/// code then behaves differently between machines; Beautiful Soup warns about it.
pub(crate) struct Bs4WithoutParser(RuleInfo);

impl Bs4WithoutParser {
    pub(crate) fn new() -> Self {
        Self(info(
            "bs4-without-parser",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`BeautifulSoup` is created without naming a parser, so the result depends on which parsers are installed",
        ))
    }
}

impl Default for Bs4WithoutParser {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for Bs4WithoutParser {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("BeautifulSoup") {
            return;
        }
        let mut scopes = None;
        for (call, _) in calls_named(cx, &mut scopes, &["bs4.BeautifulSoup"]) {
            let Some(args) = Args::of(call) else { continue };
            if args.positional.len() == 1 && args.keyword("features").is_none() && !args.unpacked {
                cx.report(call, "the parser is not named, so the tree depends on what is installed").emit();
            }
        }
    }
}
