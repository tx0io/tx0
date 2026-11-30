use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::scope::Scopes;
use crate::syntax::*;

declare! {
    /// `Vec::remove(0)` and `Vec::insert(0, x)` move every other element by one place, so a
    /// loop that takes from or adds to the front of a vector does work that grows with the
    /// square of its length. `VecDeque` adds and removes at both ends in constant time;
    /// reversing the vector once and popping from the back also works.
    ///
    /// Reported for a receiver declared as a `Vec` or `String` in the same file and outside
    /// the loop: removing in a `while` loop whose condition looks at the vector, inserting
    /// in any loop. A result treated as an `Option`, as `VecDeque::remove` returns one, is
    /// left out.
    RemoveFrontInLoop, "remove-front-in-loop", Strict, Warning, ["performance"],
    "a loop removes or inserts at the front of a vector, which shifts all its elements each time"
}

impl RemoveFrontInLoop {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("(0") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            let what = match (text(c.name), c.arg_count()) {
                ("remove", 1) => "removing",
                ("insert", 2) => "inserting",
                _ => continue,
            };
            if c.arguments().next().and_then(int_value) != Some(0) {
                continue;
            }
            let Some(the_loop) = enclosing_loop(call) else { continue };
            if !repeats_on_same_vector(cx, &scopes, the_loop, c.receiver, what == "removing") {
                continue;
            }
            if option_result(call) || !known_vector(cx, &scopes, c.receiver) {
                continue;
            }
            let receiver = one_line_cut(cx, c.receiver);
            cx.report(
                call,
                format!("{what} at the front of `{receiver}` in a loop shifts every element each time"),
            )
            .note("use a `VecDeque`, or work from the back of the vector")
            .emit();
        }
    }
}

/// Whether the call's result is unwrapped or matched as an `Option`, as that of
/// `VecDeque::remove` is.
fn option_result(call: SyntaxNode<'_>) -> bool {
    let Some(parent) = call.parent() else { return false };
    match parent.kind() {
        TRY_EXPR | LET_EXPR | MATCH_EXPR => true,
        METHOD_CALL_EXPR => MethodCall::of(parent).is_some_and(|m| {
            matches!(
                text(m.name),
                "unwrap"
                    | "expect"
                    | "is_some"
                    | "is_none"
                    | "unwrap_or"
                    | "unwrap_or_default"
                    | "map"
                    | "ok_or"
            )
        }),
        _ => false,
    }
}

/// Whether the receiver is known to be a vector or a string: a local whose `let` or
/// parameter names `Vec`, `vec!` or `String` but not `VecDeque`, or a field declared in the
/// file with one of these types. Maps and deques have methods of the same names.
fn known_vector(cx: &Context<'_>, scopes: &Scopes, receiver: SyntaxNode<'_>) -> bool {
    let receiver = unparen(receiver);
    if receiver.kind() == FIELD_EXPR {
        let Some(field) = receiver.child_token(IDENT) else { return false };
        let field = text(field);
        return cx.text_has(&format!("{field}: Vec<")) || cx.text_has(&format!("{field}: String,"));
    }
    let Some(binding) = scopes.binding_of(receiver) else { return false };
    let decl = cx.tree().node(binding.decl);
    let Some(declaration) = decl.ancestors().find(|a| matches!(a.kind(), LET_STMT | PARAM)) else {
        return false;
    };
    let text = cx.text_of(declaration);
    !text.contains("VecDeque") && (text.contains("Vec") || text.contains("vec!") || text.contains("String"))
}

/// Whether each pass of the loop works on the same vector: the vector is declared outside
/// the loop, and for removals the loop is a `while` whose condition looks at it.
fn repeats_on_same_vector(
    cx: &Context<'_>,
    scopes: &Scopes,
    the_loop: SyntaxNode<'_>,
    receiver: SyntaxNode<'_>,
    removing: bool,
) -> bool {
    let mut base = unparen(receiver);
    while base.kind() == FIELD_EXPR {
        let Some(inner) = base.first_child() else { return false };
        base = unparen(inner);
    }
    if let Some(binding) = scopes.binding_of(base) {
        let declared = cx.tree().node(binding.decl).text_range().start;
        let range = the_loop.text_range();
        if range.start <= declared && declared < range.end {
            return false;
        }
    }
    if !removing {
        return true;
    }
    if the_loop.kind() != WHILE_EXPR {
        return false;
    }
    let Some(condition) = the_loop.children().find(|c| c.kind() != BLOCK && c.kind() != ATTR) else {
        return false;
    };
    let receiver_text = one_line_cut(cx, receiver);
    one_line_cut(cx, condition).contains(receiver_text.as_str())
}
