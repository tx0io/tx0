use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{COMP_FOR, FOR_STMT};
use tx0_rule::{Context, Rule};

use crate::api::{Args, method_call};
use crate::syntax::unparen;

use super::info;

/// Iterating a dict yields its keys, so `for k in d.keys()` makes a view for nothing. `for k in
/// d` says the same.
pub(crate) struct KeysCallInLoop(RuleInfo);

impl KeysCallInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "keys-call-in-loop",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a loop or comprehension iterates `d.keys()`, where iterating the dict gives the same keys",
        ))
    }
}

impl Default for KeysCallInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for KeysCallInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".keys()") {
            return;
        }
        for stmt in cx.nodes_of(FOR_STMT).chain(cx.nodes_of(COMP_FOR)) {
            let Some(iterable) = stmt.children().nth(1).map(unparen) else { continue };
            if !matches!(method_call(iterable), Some((_, b"keys"))) {
                continue;
            }
            if Args::of(iterable).is_some_and(|a| a.positional.is_empty() && a.keywords.is_empty()) {
                cx.report(iterable, "iterating the dict itself gives the same keys").emit();
            }
        }
    }
}
