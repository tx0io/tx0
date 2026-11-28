use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::syntax::{arguments, callee_name};

/// `text.replace(/-/g, "+")` replaces every occurrence of a fixed string, which
/// `text.replaceAll("-", "+")` says without a regular expression or escapes.
///
/// Reported are `replace` calls whose pattern is a literal with only the `g` flag and no
/// characters with a special meaning.
pub(crate) struct ReplaceWithGlobalRegex(RuleInfo);

impl ReplaceWithGlobalRegex {
    pub(crate) fn new() -> Self {
        Self(info(
            "replace-with-global-regex",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`replace` is given a regular expression with only the `g` flag and no special characters, where `replaceAll` with a string does the same",
        ))
    }
}

impl Default for ReplaceWithGlobalRegex {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReplaceWithGlobalRegex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("replace(") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if callee_name(call) != Some("replace") {
                continue;
            }
            let Some(pattern) = arguments(call).first().and_then(|a| crate::regex::literal(*a)) else {
                continue;
            };
            let plain = !pattern.pattern.is_empty()
                && pattern.pattern.chars().all(|c| !"\\^$.*+?()[]{}|/".contains(c));
            if pattern.flags == "g" && plain {
                cx.report(
                    call,
                    "this replaces a fixed string everywhere, which `replaceAll` with a string does",
                )
                .emit();
            }
        }
    }
}
