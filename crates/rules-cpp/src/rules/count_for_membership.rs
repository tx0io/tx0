use tx0_cpp::kind::{BINARY_EXPR, GT, IF_STMT, NEQ};

use crate::cxx::{member_calls, std_type, text};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `m.count(k) > 0` and `if (m.count(k))` ask whether a key is present; since C++20,
/// `m.contains(k)` says so, and for multimaps it does not count all equal keys.
pub(crate) struct CountForMembership(RuleInfo);

impl CountForMembership {
    pub(crate) fn new() -> Self {
        Self(info(
            "count-for-membership",
            Tier::Strict,
            Level::Note,
            &["style"],
            "membership in a map or set is tested with `count`, where `contains` says it directly",
        ))
    }
}

impl Default for CountForMembership {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CountForMembership {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = member_calls(cx, &[b"count"]);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        let maps = ["map", "set", "unordered_map", "unordered_set", "multimap", "multiset"];
        for call in calls {
            if call.arguments().is_none_or(|a| a.len() != 1) {
                continue;
            }
            if scopes.decl_of(call.object).is_none_or(|d| std_type(cx, d.specifiers, &maps).is_none()) {
                continue;
            }
            let mut node = call.call;
            while let Some(p) = node.parent().filter(|p| p.kind() == tx0_cpp::kind::PAREN_EXPR) {
                node = p;
            }
            let Some(parent) = node.parent() else { continue };
            let test = match parent.kind() {
                k if k == IF_STMT => true,
                k if k == BINARY_EXPR => operation(parent)
                    .is_some_and(|o| (o.op() == GT || o.op() == NEQ) && unparen(o.right).text() == b"0"),
                _ => false,
            };
            if !test {
                continue;
            }
            let object = text(cx, call.object);
            cx.report(call.call, format!("`{object}.count` tests membership"))
                .note("use `contains` (C++20)")
                .emit();
        }
    }
}
