use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `map.getValue(key)` throws `NoSuchElementException` naming the key, which says more than
/// the `NullPointerException` of `map[key]!!`. Reported when the index is a string or the
/// receiver's name mentions a map.
pub(crate) struct MapGetAsserted(RuleInfo);

impl MapGetAsserted {
    pub(crate) fn new() -> Self {
        Self(info(
            "map-index-asserted",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`map[key]!!` asserts a missing key into a `NullPointerException`, where `getValue` says which key was missing",
        ))
    }
}

impl Default for MapGetAsserted {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MapGetAsserted {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(POSTFIX_EXPR) {
            if node.last_token().is_none_or(|t| t.kind() != BANG2) {
                continue;
            }
            let Some(inner) = node.first_child() else { continue };
            if inner.kind() != INDEX_EXPR || inner.children().count() != 2 {
                continue;
            }
            let Some(receiver) = inner.first_child() else { continue };
            let string_key = inner.children().nth(1).is_some_and(|k| k.kind() == STRING_TEMPLATE);
            if !string_key && !text(receiver).to_ascii_lowercase().contains("map") {
                continue;
            }
            cx.report(node, "`getValue(key)` would name the missing key").emit();
        }
    }
}
