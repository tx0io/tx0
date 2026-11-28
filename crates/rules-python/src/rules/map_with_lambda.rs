use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, LAMBDA_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::{Args, builtin_callee, only_argument};
use crate::scope::Scopes;
use crate::syntax::unparen;

use super::info;

/// `list(map(lambda x: x + 1, xs))` calls a function per item and needs the reader to match
/// the lambda's parameter with the iterable; `[x + 1 for x in xs]` says the same in one
/// expression and runs faster. The same holds for `filter` with a lambda.
pub(crate) struct MapWithLambda(RuleInfo);

impl MapWithLambda {
    pub(crate) fn new() -> Self {
        Self(info(
            "map-with-lambda",
            Tier::Strict,
            Level::Note,
            &["style"],
            "`map` or `filter` is given a lambda and its result turned into a collection, where a comprehension reads directly",
        ))
    }
}

impl Default for MapWithLambda {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MapWithLambda {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("lambda") {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(crate::api::callee_last(call), Some(b"list" | b"set" | b"tuple")) {
                continue;
            }
            let Some(inner) = only_argument(call).map(unparen).filter(|a| a.kind() == CALL_EXPR) else {
                continue;
            };
            if !matches!(crate::api::callee_last(inner), Some(b"map" | b"filter")) {
                continue;
            }
            let Some(args) = Args::of(inner) else { continue };
            if args.positional.len() != 2 || args.positional[0].kind() != LAMBDA_EXPR {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if builtin_callee(scopes, call).is_some()
                && let Some(name) = builtin_callee(scopes, inner)
            {
                cx.report(inner, format!("`{name}` with a lambda reads better as a comprehension")).emit();
            }
        }
    }
}
