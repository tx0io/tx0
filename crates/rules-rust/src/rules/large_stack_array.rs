use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// The main thread usually has 8 MiB of stack and spawned threads 2 MiB. A local
    /// `[0u8; 4 * 1024 * 1024]` uses a large part of that in one frame, and overflows it in a
    /// thread or in a recursion. `vec![0u8; n]` puts the buffer on the heap.
    LargeStackArray, "large-array-on-stack", Recommended, Warning, ["bug", "performance"],
    "a local array of more than 512 KiB is created on the stack, which can overflow it"
}

impl LargeStackArray {
    fn run(cx: &mut Context<'_>) {
        for array in cx.nodes_of(ARRAY_EXPR) {
            if array.child_token(SEMICOLON).is_none() {
                continue;
            }
            let (Some(element), Some(count)) = (array.first_child(), array.children().nth(1)) else {
                continue;
            };
            let Some(length) = const_value(count) else { continue };
            let size = match element.first_token().map(|t| text(t)) {
                Some(t) if t.ends_with("u64") || t.ends_with("i64") || t.ends_with("f64") => 8,
                Some(t) if t.ends_with("u32") || t.ends_with("i32") || t.ends_with("f32") => 4,
                Some(t) if t.ends_with("u16") || t.ends_with("i16") => 2,
                _ => 1,
            };
            let bytes = length.saturating_mul(size);
            if bytes <= 512 * 1024 || array.ancestors().any(|a| matches!(a.kind(), STATIC | CONST)) {
                continue;
            }
            cx.report(array, format!("this array takes {} KiB of stack", bytes / 1024))
                .note("allocate it on the heap with `vec!` or `Box`")
                .emit();
        }
    }
}

/// The value of an integer literal or a product of literals, as `4 * 1024 * 1024`.
fn const_value(expr: tx0_syntax::SyntaxNode<'_>) -> Option<u128> {
    if let Some(value) = int_value(expr) {
        return Some(value);
    }
    let op = operation(unparen(expr))?;
    if op.operator != "*" {
        return None;
    }
    const_value(op.left)?.checked_mul(const_value(op.right)?)
}
