use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};
use tx0_ts::kind::INDEX_EXPR;

use super::info;
use crate::syntax::{Constant, constant, member, operation, same_tokens, unparen};

/// `list[list.length - 1]` repeats the array to read its last element; `list.at(-1)` does
/// the same without the repetition, and works on any expression.
///
/// Reported are index expressions whose index is the `length` of the same array minus a
/// number.
///
/// Not reported in a file whose `package.json` names an older Node in `engines.node`: `at`
/// came with Node 16.6.
pub(crate) struct IndexFromLength(RuleInfo);

impl IndexFromLength {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-from-length",
            Tier::All,
            Level::Warning,
            &["style"],
            "an element is read at `length - n` of the same array, where `at(-n)` says it",
        ))
    }
}

impl Default for IndexFromLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IndexFromLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PACKAGE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::api_before(cx, (16, 6)) {
            return;
        }
        if !cx.text_has(".length - ") {
            return;
        }
        for expr in cx.nodes_of(INDEX_EXPR) {
            let (Some(object), Some(index)) = (expr.first_child().map(unparen), expr.children().nth(1))
            else {
                continue;
            };
            let Some(op) = operation(unparen(index)).filter(|o| o.operator == "-") else { continue };
            let offset = matches!(constant(op.right), Some(Constant::Number(n)) if n >= 1.0);
            if offset
                && member(op.left)
                    .is_some_and(|(o, name)| name == "length" && same_tokens(unparen(o), object))
                && !crate::syntax::may_vary(object)
                && crate::scope::access(expr) == crate::scope::Access::Read
            {
                cx.report(
                    expr,
                    "this reads from the end of the array, which `at` with a negative index says",
                )
                .emit();
            }
        }
    }
}
