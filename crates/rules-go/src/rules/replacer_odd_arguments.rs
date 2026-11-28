use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, spreads};

/// `strings.NewReplacer("a", "b", "c")`: the arguments are pairs of an old and a new
/// string, and `NewReplacer` panics when one is left over. A replacement is missing.
///
/// Reported is a call of `strings.NewReplacer` with an odd number of arguments and no
/// `args...`.
pub(crate) struct ReplacerOddArguments(RuleInfo);

impl ReplacerOddArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "replacer-odd-arguments",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`strings.NewReplacer` is given an odd number of strings, which panics",
        ))
    }
}

impl Default for ReplacerOddArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReplacerOddArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"strings") || !cx.text().contains("NewReplacer(") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"strings", b"NewReplacer")) || spreads(call) {
                continue;
            }
            let count = arguments(call).len();
            if count % 2 == 1 {
                cx.report(call, format!("{count} strings do not form pairs; `NewReplacer` panics")).emit();
            }
        }
    }
}
