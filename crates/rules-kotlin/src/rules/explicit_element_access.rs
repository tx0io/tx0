use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `map.get(key)` and `map.set(key, value)` are what `map[key]` and `map[key] = value`
/// mean. Receivers that look like reflection or references, such as a `field` or a `ref`,
/// are left out, as their `get` is not an index.
pub(crate) struct ExplicitElementAccess(RuleInfo);

impl ExplicitElementAccess {
    pub(crate) fn new() -> Self {
        Self(info(
            "get-or-set-call-for-index",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`get(key)` or `set(key, value)` is called by name where the index operator reads more naturally",
        ))
    }
}

impl Default for ExplicitElementAccess {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExplicitElementAccess {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let (name, args) = match call.name() {
                Some("get") if call.arg_count() == 1 => ("get", 1),
                Some("set") if call.arg_count() == 2 && call.is_statement() => ("set", 2),
                _ => continue,
            };
            if call.callee.kind() != DOT_EXPR || !call.lambdas().is_empty() || call.args().len() != args {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            let lower = text(receiver).to_ascii_lowercase();
            if [
                "field", "property", "ref", "method", "array", "handle", "local", "atomic", "prefs",
                "bundle", "intent",
            ]
            .iter()
            .any(|w| lower.contains(w))
                || receiver.kind() == SUPER_EXPR
                || receiver.kind() == THIS_EXPR
                || call.node.child(ARG_LIST).is_some_and(|l| text(l).contains('='))
            {
                continue;
            }
            let shown = if name == "get" { "[key]" } else { "[key] = value" };
            cx.report(call.callee, format!("`{name}` reads more naturally as `{shown}`")).emit();
        }
    }
}
