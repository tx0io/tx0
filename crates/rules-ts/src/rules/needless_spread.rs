use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARG_LIST, ARRAY_EXPR, OBJECT_EXPR, SPREAD_ELEMENT};

use super::info;
use crate::syntax::unparen;

/// `[...[a, b], c]`, `{ ...{ a: 1 } }` and `f(...[a, b])` spread a literal that was only
/// built to be spread. Writing its elements in place says the same.
///
/// Reported are spread elements whose argument is an array literal inside an array literal
/// or argument list, or an object literal inside an object literal.
pub(crate) struct NeedlessSpread(RuleInfo);

impl NeedlessSpread {
    pub(crate) fn new() -> Self {
        Self(info(
            "needless-spread",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an array or object literal is spread into another literal or a call, where its elements can be written directly",
        ))
    }
}

impl Default for NeedlessSpread {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NeedlessSpread {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("...") {
            return;
        }
        for spread in cx.nodes_of(SPREAD_ELEMENT) {
            let (Some(parent), Some(argument)) = (spread.parent(), spread.first_child().map(unparen)) else {
                continue;
            };
            let holes = argument.kind() == ARRAY_EXPR && !crate::syntax::holes(argument).is_empty();
            let needless = (argument.kind() == ARRAY_EXPR
                && !holes
                && (parent.kind() == ARRAY_EXPR || parent.kind() == ARG_LIST))
                || (argument.kind() == OBJECT_EXPR && parent.kind() == OBJECT_EXPR);
            if needless {
                cx.report(spread, "this literal is spread where its elements could be written directly")
                    .emit();
            }
        }
    }
}
