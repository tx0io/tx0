use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, FUNCTION_DECL, FUNCTION_EXPR, METHOD, STAR, YIELD_EXPR};

use super::info;
use crate::syntax::{in_nested_function, token_span};

/// `function* ids() { return [1, 2, 3]; }`: a generator that never yields produces an
/// iterator with no values. What it returns goes to the `value` of the final result,
/// which `for-of` and spreading ignore. Either `yield` was left out or the `*` is
/// unintended.
///
/// Generators with an empty body, which some interfaces need as a placeholder, are left
/// alone.
pub(crate) struct GeneratorWithoutYield(RuleInfo);

impl GeneratorWithoutYield {
    pub(crate) fn new() -> Self {
        Self(info(
            "generator-without-yield",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a generator function contains no `yield`, so it produces no values",
        ))
    }
}

impl Default for GeneratorWithoutYield {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GeneratorWithoutYield {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [FUNCTION_DECL, FUNCTION_EXPR, METHOD] {
            for function in cx.nodes_of(kind) {
                let Some(star) = function.child_token(STAR) else { continue };
                let Some(body) = function.child(BLOCK) else { continue };
                if body.children().next().is_none() {
                    continue;
                }
                let yields =
                    body.descendants().any(|n| n.kind() == YIELD_EXPR && !in_nested_function(n, body));
                if yields || body.descendants().any(|n| n.kind() == tx0_syntax::SyntaxKind::ERROR) {
                    continue;
                }
                cx.report_span(token_span(star), crate::symbol(function), "this generator never yields")
                    .emit();
            }
        }
    }
}
