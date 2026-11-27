use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{SWITCH_EXPR, SWITCH_STMT};
use tx0_rule::{Context, Rule};

use crate::syntax::is_body;

use super::info;

/// A `switch` inside a case of another `switch` makes both hard to read: the cases of the
/// inner one look like those of the outer one, and a `break` in it only leaves the inner
/// one. A method for the inner `switch` keeps them apart.
///
/// A `switch` statement or expression is reported when another one contains it, unless a
/// lambda or class body lies between them.
pub(crate) struct NestedSwitch(RuleInfo);

impl NestedSwitch {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-switch",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `switch` is nested inside another `switch`",
        ))
    }
}

impl Default for NestedSwitch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedSwitch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [SWITCH_STMT, SWITCH_EXPR] {
            for switch in cx.nodes_of(kind) {
                let outer = switch
                    .ancestors()
                    .take_while(|a| !is_body(*a))
                    .any(|a| a.kind() == SWITCH_STMT || a.kind() == SWITCH_EXPR);
                if outer {
                    found.push(switch);
                }
            }
        }
        found.sort_by_key(|n| n.id());
        for switch in found {
            // The selector, so that the finding does not span the whole statement.
            let at = switch.first_child().unwrap_or(switch);
            cx.report(at, "this `switch` is nested inside another `switch`").emit();
        }
    }
}
