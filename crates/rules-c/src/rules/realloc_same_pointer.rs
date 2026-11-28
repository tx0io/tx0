use tx0_c::kind::{ASSIGN_EXPR, EQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::{may_vary, same_tokens};

/// `p = realloc(p, n)`: when `realloc` fails it returns NULL and leaves the old block
/// alone, but the assignment has already overwritten the only pointer to it, so the block
/// leaks and the data in it is lost. Assigning to a second variable first keeps it.
///
/// The target and the first argument must be the same tokens without calls or side
/// effects, and the function the C library's `realloc`.
pub(crate) struct ReallocSamePointer(RuleInfo);

impl ReallocSamePointer {
    pub(crate) fn new() -> Self {
        Self(info(
            "realloc-same-pointer",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-401"],
            "the result of `realloc` is assigned to the pointer it was given, which is lost if it fails",
        ))
    }
}

impl Default for ReallocSamePointer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReallocSamePointer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["realloc"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"realloc") {
            return;
        }
        for call in Calls::named(cx, &[b"realloc"]) {
            let Some(assign) =
                call.node.parent().filter(|p| p.kind() == ASSIGN_EXPR && p.child_token(EQ).is_some())
            else {
                continue;
            };
            let Some(target) = assign.first_child() else { continue };
            let Some(args) = call.arguments() else { continue };
            let Some(first) = args.first() else { continue };
            if target == call.node
                || !same_tokens(target, *first)
                || may_vary(target)
                || !as_written(&scopes, assign)
            {
                continue;
            }
            let name = crate::syntax::one_line(cx, target);
            cx.report(assign, format!("if `realloc` fails, `{name}` becomes NULL and the old block leaks"))
                .note("assign the result to another variable and check it before replacing the pointer")
                .emit();
        }
    }
}
