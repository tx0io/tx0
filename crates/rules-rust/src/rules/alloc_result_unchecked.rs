use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::scope::Scopes;
use crate::syntax::*;

declare! {
    /// `std::alloc::alloc`, `alloc_zeroed` and `realloc` return a null pointer when the
    /// allocation fails; they do not panic. Writing through the pointer without a check is
    /// undefined behavior exactly when memory runs out. The result should be checked with
    /// `is_null` or `NonNull::new`, and a failure passed to `handle_alloc_error`.
    ///
    /// Reported for a pointer bound with `let` from one of these calls when the function
    /// neither checks it for null nor returns it, and does not call `handle_alloc_error`.
    AllocResultUnchecked, "alloc-result-unchecked", Recommended, Warning, ["bug", "unsafe"],
    "the pointer returned by a raw allocation is used without checking it for null"
}

impl AllocResultUnchecked {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("alloc") {
            return;
        }
        let imported = cx.text_has("std::alloc") || cx.text_has("alloc::alloc") || cx.text_has("core::alloc");
        let scopes = Scopes::of(cx);
        for statement in cx.nodes_of(LET_STMT) {
            let Some(pattern) = statement.first_child().filter(|p| p.kind() == IDENT_PAT) else { continue };
            let Some(name) = pattern.child(NAME) else { continue };
            let Some(value) = statement.children().last() else { continue };
            let Some(call) = raw_allocation(value, imported) else { continue };
            let Some(function) = statement.ancestors().find(|a| a.kind() == FN) else { continue };
            if function
                .descendants()
                .any(|d| Call::of(d).is_some_and(|c| c.path_ends_with(&["handle_alloc_error"])))
            {
                continue;
            }
            let Some(index) = scopes.declared(name) else { continue };
            let checked = scopes.uses(index).iter().any(|&id| checks_or_returns(cx.tree().node(id)));
            if checked {
                continue;
            }
            let pointer = item_name(pattern).unwrap_or("").to_string();
            cx.report(call, format!("`{pointer}` may be null, and nothing checks it"))
                .note("check the pointer with `is_null` or `NonNull::new`, and call `handle_alloc_error` on failure")
                .emit();
        }
    }
}

/// The call of `alloc`, `alloc_zeroed` or `realloc` an initializer consists of, below casts.
fn raw_allocation(value: SyntaxNode<'_>, imported: bool) -> Option<SyntaxNode<'_>> {
    let mut expr = unparen(value);
    loop {
        if expr.kind() == CAST_EXPR {
            expr = unparen(expr.first_child()?);
        } else if expr.kind() == BLOCK_EXPR && expr.child_token(UNSAFE_KW).is_some() {
            expr = unparen(sole_expression(expr.child(BLOCK)?)?);
        } else {
            break;
        }
    }
    if let Some(m) = MethodCall::of(expr)
        && m.named("cast")
    {
        expr = unparen(m.receiver);
    }
    let call = Call::of(expr)?;
    let path = call.path()?;
    let last = path.rsplit("::").next()?;
    if !matches!(last, "alloc" | "alloc_zeroed" | "realloc") {
        return None;
    }
    let qualified = ends_with(&path, &["alloc", last]) && path != last;
    (qualified || (imported && path == last)).then_some(expr)
}

/// Whether a use of the pointer checks it for null or hands it on unchecked to a caller,
/// who then owns the check.
fn checks_or_returns(used: SyntaxNode<'_>) -> bool {
    for ancestor in used.ancestors() {
        match ancestor.kind() {
            METHOD_CALL_EXPR => {
                if MethodCall::of(ancestor).is_some_and(|m| m.named("is_null")) {
                    return true;
                }
            }
            CALL_EXPR => {
                if Call::of(ancestor).is_some_and(|c| c.path_ends_with(&["NonNull", "new"])) {
                    return true;
                }
            }
            BIN_EXPR => {
                if operation(ancestor).is_some_and(|o| o.operator == "==" || o.operator == "!=") {
                    return true;
                }
            }
            RETURN_EXPR => return true,
            LET_STMT | EXPR_STMT | FN | CLOSURE_EXPR => return false,
            BLOCK if ancestor.parent().is_some_and(|p| p.kind() == FN) => return true,
            _ => {}
        }
    }
    false
}
