use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, GENERATOR_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::{builtin_callee, only_argument};
use crate::scope::Scopes;

use super::info;

/// `list(x * 2 for x in xs)` and `set(f(x) for x in xs)` are comprehensions written the long way;
/// `[x * 2 for x in xs]` and `{f(x) for x in xs}` are shorter and slightly faster. For `dict`, a
/// generator of pairs becomes a dict comprehension.
pub(crate) struct ConstructorAroundGenerator(RuleInfo);

impl ConstructorAroundGenerator {
    pub(crate) fn new() -> Self {
        Self(info(
            "constructor-around-generator",
            Tier::Strict,
            Level::Note,
            &["style"],
            "`list`, `set` or `dict` is called on a generator expression, where a comprehension says the same",
        ))
    }
}

impl Default for ConstructorAroundGenerator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstructorAroundGenerator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(crate::api::callee_last(call), Some(b"list" | b"set" | b"dict")) {
                continue;
            }
            if only_argument(call).is_none_or(|a| a.kind() != GENERATOR_EXPR) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if let Some(name) = builtin_callee(scopes, call) {
                cx.report(call, format!("`{name}` of a generator is a comprehension written the long way"))
                    .emit();
            }
        }
    }
}
