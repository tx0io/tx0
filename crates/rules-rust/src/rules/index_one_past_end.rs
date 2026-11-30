use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::syntax::*;

declare! {
    /// The last element of a slice is at `len() - 1`. `v[v.len()]` always panics, and a loop
    /// over `0..=v.len()` that indexes `v` with the counter panics in its last pass. With
    /// `get_unchecked`, the same index reads past the end of the buffer, which is undefined
    /// behavior. The exclusive range `0..v.len()`, or iterating the slice, stays
    /// in bounds.
    IndexOnePastEnd, "index-one-past-end", Recommended, Warning, ["bug"],
    "a slice is indexed at its length, one past its last element"
}

impl IndexOnePastEnd {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("len()") {
            return;
        }
        for index in cx.nodes_of(INDEX_EXPR) {
            let (Some(base), Some(at)) = (index.first_child(), index.children().nth(1)) else { continue };
            if is_len_of(at, base) {
                let text = one_line_cut(cx, base);
                cx.report(index, format!("`{text}` is indexed at its length, which is always out of bounds"))
                    .emit();
            }
        }
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(m) = MethodCall::of(call) else { continue };
            let name = text(m.name);
            let unchecked = matches!(name, "get_unchecked" | "get_unchecked_mut")
                && m.arguments().next().is_some_and(|a| is_len_of(a, m.receiver));
            if unchecked {
                let text = one_line_cut(cx, m.receiver);
                cx.report(call, format!("`{name}` accesses `{text}` at its length, past its last element"))
                    .note("the last element is at `len() - 1`; accessing past it is undefined behavior")
                    .emit();
            }
        }
        for for_expr in cx.nodes_of(FOR_EXPR) {
            check_loop(cx, for_expr);
        }
    }
}

/// Whether `expr` is `base.len()`.
fn is_len_of(expr: SyntaxNode<'_>, base: SyntaxNode<'_>) -> bool {
    MethodCall::of(unparen(expr)).is_some_and(|m| {
        m.named("len") && m.arg_count() == 0 && same_tokens(m.receiver, base) && !may_vary(base)
    })
}

/// `for i in a..=v.len() { .. v[i] .. }`.
fn check_loop(cx: &mut Context<'_>, for_expr: SyntaxNode<'_>) {
    let Some(pattern) = for_expr.first_child().filter(|p| p.kind() == IDENT_PAT) else { return };
    let Some(counter) = item_name(pattern) else { return };
    let Some(range) = for_expr.children().find(|c| c.kind() == RANGE_EXPR) else { return };
    if range.child_token(DOT2_EQ).is_none() {
        return;
    }
    let Some(end) = range.children().last() else { return };
    let Some(len_call) = MethodCall::of(unparen(end)).filter(|m| m.named("len") && m.arg_count() == 0) else {
        return;
    };
    let sliced = len_call.receiver;
    if may_vary(sliced) {
        return;
    }
    let Some(body) = for_expr.child(BLOCK) else { return };
    // A loop that grows the slice may index the new elements.
    let grows = body.descendants().any(|d| {
        MethodCall::of(d).is_some_and(|m| {
            same_tokens(m.receiver, sliced)
                && matches!(
                    text(m.name),
                    "push" | "insert" | "extend" | "resize" | "append" | "extend_from_slice"
                )
        })
    });
    // A loop that compares or rebinds the counter, also within a sum, may guard the last pass.
    let mentions = |n: SyntaxNode<'_>| {
        std::iter::once(n).chain(n.descendants()).any(|e| simple_name(e) == Some(counter))
    };
    let guarded = body.descendants().any(|d| {
        operation(d).is_some_and(|o| {
            matches!(o.operator, "<" | "<=" | ">" | ">=" | "==" | "!=")
                && (mentions(o.left) || mentions(o.right))
        }) || (d.kind() == IDENT_PAT && item_name(d) == Some(counter))
    });
    if grows || guarded {
        return;
    }
    let indexed = body.descendants().find(|d| {
        if d.kind() == INDEX_EXPR {
            let (Some(base), Some(at)) = (d.first_child(), d.children().nth(1)) else { return false };
            return same_tokens(base, sliced) && simple_name(at) == Some(counter);
        }
        MethodCall::of(*d).is_some_and(|m| {
            matches!(text(m.name), "get_unchecked" | "get_unchecked_mut")
                && same_tokens(m.receiver, sliced)
                && m.arguments().next().and_then(simple_name) == Some(counter)
        })
    });
    let Some(indexed) = indexed else { return };
    let text = one_line_cut(cx, sliced);
    cx.report(indexed, format!("`{counter}` reaches `{text}.len()`, one past the last element"))
        .label(range, "the range includes the length")
        .note("use the exclusive range `..`")
        .emit();
}
