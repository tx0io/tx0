use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `Vec::with_capacity(n)` reserves memory but leaves it uninitialized. `set_len(n)` right
    /// after makes the vector claim `n` elements that hold garbage, and reading or dropping
    /// them is undefined behaviour. Writing through `as_mut_ptr` or `spare_capacity_mut` first
    /// is the safe order. Reported when nothing between the two calls touches the buffer.
    UninitVec, "set-len-on-uninitialized", Recommended, Warning, ["bug", "unsafe"],
    "a vector made with `with_capacity` gets its length set with `set_len` before its elements are written"
}

impl UninitVec {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("set_len") {
                continue;
            }
            let Some(name) = simple_name(c.receiver) else { continue };
            let Some(body) = enclosing_body(call) else { continue };
            let start = call.text_range().start;
            let mut created = false;
            let mut touched = false;
            for node in body.descendants() {
                if node.text_range().start >= start {
                    break;
                }
                if node.kind() == LET_STMT
                    && node.child(IDENT_PAT).is_some_and(|p| {
                        p.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token).map(text) == Some(name)
                    })
                {
                    created = node
                        .descendants()
                        .filter_map(Call::of)
                        .any(|c| c.path_ends_with(&["Vec", "with_capacity"]));
                    touched = false;
                }
                if let Some(m) = MethodCall::of(node)
                    && simple_name(m.receiver) == Some(name)
                    && !m.named("capacity")
                    && !m.named("len")
                {
                    touched = true;
                }
                if (node.kind() == CALL_EXPR || node.kind() == MACRO_CALL) && cx.text_of(node).contains(name)
                {
                    touched = true;
                }
            }
            if created && !touched {
                cx.report(call, format!("`{name}` is given a length before any element is written"))
                    .note("write the elements first, through `as_mut_ptr` or `spare_capacity_mut`")
                    .emit();
            }
        }
    }
}
