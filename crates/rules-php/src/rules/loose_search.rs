use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::TRUE_KW;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{calls, literal_keyword};

/// `in_array($value, $list)`: without `true` as the third argument, the search compares
/// loosely, so `in_array('abc', [0])` was true before PHP 8 and `in_array(null, [0])`
/// still is. `array_search` and `array_keys` with a search value behave alike.
pub(crate) struct LooseSearch(RuleInfo);

impl LooseSearch {
    pub(crate) fn new() -> Self {
        Self(info(
            "loose-search",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an array is searched with loose comparison",
        ))
    }
}

impl Rule for LooseSearch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = calls(cx)
            .filter(|c| {
                let strict_at = match c.name() {
                    "in_array" | "array_search" => 2,
                    "array_keys" if c.arg_count() >= 2 => 2,
                    _ => return false,
                };
                !c.has_unusual_args() && c.arg(strict_at).and_then(literal_keyword) != Some(TRUE_KW)
            })
            .map(|c| (c.node, c.name().to_owned()))
            .collect();
        for (node, name) in found {
            cx.report(node, format!("`{name}` compares loosely"))
                .note("pass `true` as the strict argument")
                .emit();
        }
    }
}
