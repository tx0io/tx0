use tx0_cpp::kind::{ASSIGN_EXPR, EQ};

use crate::cxx::{NamedCall, std_name, text};
use crate::syntax::{operation, same_tokens, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `x = std::move(x);` move-assigns an object to itself. The standard library leaves such an
/// object in a valid but unspecified state, and many classes simply empty it.
pub(crate) struct SelfMove(RuleInfo);

impl SelfMove {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-move",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a variable is assigned `std::move` of itself, which may leave it empty",
        ))
    }
}

impl Default for SelfMove {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfMove {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("move") {
            return;
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign).filter(|o| o.op() == EQ) else { continue };
            let Some(call) = NamedCall::of(unparen(op.right)) else { continue };
            if std_name(cx, call.callee, &["move"]).is_none() {
                continue;
            }
            let Some(arguments) = call.arguments() else { continue };
            let [moved] = arguments.as_slice() else { continue };
            if !same_tokens(unparen(*moved), unparen(op.left)) {
                continue;
            }
            let target = text(cx, op.left);
            cx.report(assign, format!("`{target}` is moved into itself"))
                .note("a self-move may leave the object empty; remove the assignment")
                .emit();
        }
    }
}
