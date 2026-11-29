use tx0_rule::Context;
use tx0_rust::kind::{CAST_EXPR, CONST_KW, MUT_KW, PTR_TYPE, REF_EXPR};
use tx0_syntax::SyntaxNode;

use crate::syntax::one_line_cut;
use crate::syntax::{is_type, unparen};

declare! {
    /// `&x as *const T as *mut T` makes a mutable pointer out of a shared reference. Writing
    /// through it is undefined behaviour unless the data sits in an `UnsafeCell`: the
    /// compiler assumes that what a shared reference points to does not change.
    ConstToMutCast, "const-to-mut-cast", Recommended, Warning, ["bug", "security"],
    "a shared reference or `*const` pointer is cast to `*mut`"
}

fn cast_target(cast: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    cast.children().find(|c| is_type(c.kind()))
}

fn pointer(ty: SyntaxNode<'_>, keyword: tx0_syntax::SyntaxKind) -> bool {
    ty.kind() == PTR_TYPE && ty.child_token(keyword).is_some()
}

impl ConstToMutCast {
    fn run(cx: &mut Context<'_>) {
        for cast in cx.nodes_of(CAST_EXPR) {
            if !cast_target(cast).is_some_and(|t| pointer(t, MUT_KW)) {
                continue;
            }
            let Some(inner) = cast.first_child().map(unparen) else { continue };
            let from_const = inner.kind() == CAST_EXPR
                && cast_target(inner).is_some_and(|t| pointer(t, CONST_KW))
                && inner
                    .first_child()
                    .map(unparen)
                    .is_some_and(|r| r.kind() == REF_EXPR && r.child_token(MUT_KW).is_none());
            if from_const {
                let text = one_line_cut(cx, inner);
                cx.report(
                    cast,
                    format!("`{text}` points to shared data, which must not be written through `*mut`"),
                )
                .emit();
            }
        }
    }
}
