use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `obtainStyledAttributes` hands out a `TypedArray` from a shared pool. It has to be given
/// back with `recycle()`, or with `use { }` on newer platforms; otherwise the pool keeps
/// allocating. Reported when the function that obtains it calls neither.
pub(crate) struct TypedArrayNotRecycled(RuleInfo);

impl TypedArrayNotRecycled {
    pub(crate) fn new() -> Self {
        Self(info(
            "typed-array-not-recycled",
            Tier::Recommended,
            Level::Warning,
            &["bug", "android", "resource"],
            "styled attributes are obtained and the `TypedArray` is never recycled",
        ))
    }
}

impl Default for TypedArrayNotRecycled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypedArrayNotRecycled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in
            cx.nodes_of(FUN_DECL).chain(cx.nodes_of(INIT_BLOCK)).chain(cx.nodes_of(SECONDARY_CONSTRUCTOR))
        {
            let body = if decl.kind() == INIT_BLOCK { decl.child(BLOCK) } else { function_body(decl) };
            let Some(body) = body else { continue };
            let obtained: Vec<_> = body
                .descendants()
                .filter_map(Call::of)
                .filter(|c| matches!(c.name(), Some("obtainStyledAttributes" | "obtainAttributes")))
                .collect();
            if obtained.is_empty() {
                continue;
            }
            let released = body
                .descendants()
                .filter_map(Call::of)
                .any(|c| matches!(c.name(), Some("recycle" | "use" | "close")))
                || is_returned(body, &obtained);
            if released {
                continue;
            }
            for call in obtained {
                cx.report(call.callee, "the `TypedArray` is never recycled")
                    .note("call `recycle()` when done, or read it in `use { }`")
                    .emit();
            }
        }
    }
}

/// Whether one of the calls is the value of the body or of a `return`, which hands the array
/// to the caller.
fn is_returned(body: tx0_syntax::SyntaxNode<'_>, calls: &[Call<'_>]) -> bool {
    calls.iter().any(|c| c.node.parent().is_some_and(|p| p.kind() == RETURN_EXPR) || c.node.id() == body.id())
}
