use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::scope::Scopes;
use crate::syntax::*;

declare! {
    /// `read_line` and `read_until` append to the buffer they are given; they do not
    /// replace its contents. In a loop that reuses one buffer, the second line is read
    /// behind the first, and code that parses or compares the buffer sees all the lines so
    /// far, not the current one. Clearing the buffer at the top of the loop, or declaring
    /// it inside the loop, gives one line per pass.
    ///
    /// Reported when the buffer is declared outside the loop, the loop reads into it and
    /// looks at its contents, and nothing in the loop clears, truncates, takes or
    /// reassigns it. A loop that takes the buffer's length keeps track of where each line
    /// starts, and is left out.
    ReadLineNotCleared, "read-line-buffer-not-cleared", Recommended, Warning, ["bug"],
    "a loop reads lines into one buffer without clearing it, so each line is appended to the last"
}

impl ReadLineNotCleared {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("read_line") && !cx.text_has("read_until") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            let buffer_arg = match (text(c.name), c.arg_count()) {
                ("read_line", 1) => c.arguments().next(),
                ("read_until", 2) => c.arguments().nth(1),
                _ => continue,
            };
            let Some(arg) = buffer_arg.map(unparen).filter(|a| a.kind() == REF_EXPR) else { continue };
            if arg.child_token(MUT_KW).is_none() {
                continue;
            }
            let Some(buffer) = arg.first_child().filter(|b| b.kind() == PATH_EXPR) else { continue };
            let Some(binding) = scopes.binding_of(buffer) else { continue };
            let Some(the_loop) = enclosing_loop(call) else { continue };
            let decl = cx.tree().node(binding.decl);
            let loop_range = the_loop.text_range();
            if loop_range.start <= decl.text_range().start && decl.text_range().start < loop_range.end {
                continue;
            }
            let Some(index) = scopes.declared(decl) else { continue };
            let uses: Vec<SyntaxNode<'_>> = scopes
                .uses(index)
                .iter()
                .map(|&id| cx.tree().node(id))
                .filter(|u| {
                    let r = u.text_range();
                    loop_range.start <= r.start && r.end <= loop_range.end && *u != buffer
                })
                .collect();
            if uses.iter().any(|u| resets(*u) || measures(*u)) || !uses.iter().any(|u| reads_contents(*u)) {
                continue;
            }
            let name = text(buffer.first_token().expect("a path has a token")).to_string();
            cx.report(call, format!("`{}` appends to `{name}`, which the loop never clears", text(c.name)))
                .label(decl, "declared outside the loop")
                .note(format!("call `{name}.clear()` before reading, or declare the buffer inside the loop"))
                .emit();
        }
    }
}

/// Whether a use of the buffer empties or replaces it, or may: a method that removes text,
/// an assignment, or a mutable borrow handed elsewhere.
fn resets(buffer: SyntaxNode<'_>) -> bool {
    let Some(parent) = buffer.parent() else { return false };
    match parent.kind() {
        METHOD_CALL_EXPR => MethodCall::of(parent).is_some_and(|m| {
            m.receiver == buffer
                && matches!(
                    text(m.name),
                    "clear"
                        | "truncate"
                        | "drain"
                        | "split_off"
                        | "retain"
                        | "pop"
                        | "remove"
                        | "replace_range"
                )
        }),
        ASSIGN_EXPR => operation(parent).is_some_and(|o| o.left == buffer),
        REF_EXPR => parent.child_token(MUT_KW).is_some(),
        // Passed by value: the buffer is moved and must be assigned anew.
        ARG_LIST => true,
        _ => false,
    }
}

/// Whether a use of the buffer looks at its text, as opposed to its length or end, which
/// code that collects several lines on purpose checks.
fn reads_contents(buffer: SyntaxNode<'_>) -> bool {
    let Some(parent) = buffer.parent() else { return false };
    if parent.kind() == METHOD_CALL_EXPR {
        return MethodCall::of(parent).is_some_and(|m| {
            m.receiver == buffer
                && !matches!(
                    text(m.name),
                    "len"
                        | "is_empty"
                        | "ends_with"
                        | "capacity"
                        | "contains"
                        | "push"
                        | "push_str"
                        | "extend"
                )
        });
    }
    true
}

/// Whether a use of the buffer takes its length, as code that collects lines and slices
/// out the newest one does.
fn measures(buffer: SyntaxNode<'_>) -> bool {
    buffer.parent().and_then(MethodCall::of).is_some_and(|m| m.receiver == buffer && m.named("len"))
}
