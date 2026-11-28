use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARROW_FUNCTION, BLOCK, OBJECT_EXPR, RETURN_STMT};

use super::info;
use crate::syntax::unparen;

/// `(x) => { return x * 2; }` and `(x) => x * 2` are the same function. The shorter form
/// says at a glance that the function only computes a value.
///
/// Reported are arrow functions whose block body consists of a single `return` with a value
/// that is not an object literal, without comments.
pub(crate) struct ArrowBlockWithOnlyReturn(RuleInfo);

impl ArrowBlockWithOnlyReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "arrow-block-with-only-return",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an arrow function's block body only returns an expression, which the expression body writes directly",
        ))
    }
}

impl Default for ArrowBlockWithOnlyReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrowBlockWithOnlyReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("=>") {
            return;
        }
        for arrow in cx.nodes_of(ARROW_FUNCTION) {
            let Some(block) = arrow.child(BLOCK) else { continue };
            let statements: Vec<_> = block.children().collect();
            let [ret] = statements.as_slice() else { continue };
            if ret.kind() != RETURN_STMT || crate::syntax::contains_comment(block) {
                continue;
            }
            let Some(value) = ret.first_child() else { continue };
            if unparen(value).kind() != OBJECT_EXPR && !value.text().contains(&b'\n') {
                cx.report(block, "this block only returns a value, which an expression body says directly")
                    .emit();
            }
        }
    }
}
