use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::syntax::*;

declare! {
    /// `mem::transmute::<&'a T, &'static T>(r)` turns a borrow into one that the compiler
    /// believes lives forever. Nothing keeps the value alive that long: once its owner drops
    /// it, the reference dangles, and reading through it is a use after free that no check
    /// catches. A self-referential type or a cache usually wants `Arc`, an index, or a crate
    /// built for self-references instead.
    ///
    /// Reported where `transmute` turns a reference, or a type with a lifetime argument, into
    /// one with `'static`, as the turbofish or the type of the `let` shows. Without a
    /// turbofish, the argument must be a borrow, as `&x` or `x.as_str()`. A statement with a
    /// `SAFETY` comment, which says why the value outlives the reference, is left out.
    TransmuteToStatic, "transmute-to-static-lifetime", Strict, Warning, ["bug", "unsafe"],
    "`transmute` extends a reference's lifetime to `'static`"
}

impl TransmuteToStatic {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("transmute") || !cx.text_has("'static") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            if !c.path_ends_with(&["transmute"]) {
                continue;
            }
            let turbofish: Vec<SyntaxNode<'_>> = c
                .callee
                .child(PATH)
                .and_then(|p| p.child(GENERIC_ARGS))
                .map(|g| g.children().filter(|a| a.kind() == TYPE_ARG).collect())
                .unwrap_or_default();
            let (source, target) = match turbofish.as_slice() {
                [source, target] => (Some(cx.text_of(*source)), Some(cx.text_of(*target))),
                _ => (None, let_type(cx, call)),
            };
            let Some(target) = target else { continue };
            if !target.contains("'static") || source.is_some_and(|s| s.contains("'static")) {
                continue;
            }
            if target.trim_start().starts_with("fn") || target.contains("fn(") || target.starts_with("extern")
            {
                continue;
            }
            // The source must be a borrow or carry a lifetime: as the turbofish names it, or,
            // without one, as the argument shows by borrowing.
            let borrowed = match source {
                Some(s) => s == "_" || s.contains('&') || s.contains('\''),
                None => c.arguments().next().is_some_and(borrows),
            };
            if !borrowed || explained(call) {
                continue;
            }
            cx.report(
                call,
                "`transmute` makes this reference `'static`, though nothing keeps its value alive that long",
            )
            .note("keep the owner alive with `Arc`, or store an index or an owned value instead")
            .emit();
        }
    }
}

/// The type of the `let` whose value is the call, below `unsafe` blocks and `?`.
fn let_type<'a>(cx: &Context<'a>, call: SyntaxNode<'a>) -> Option<&'a str> {
    let mut current = call;
    loop {
        let parent = current.parent()?;
        match parent.kind() {
            BLOCK if sole_expression(parent) == Some(current) => current = parent,
            BLOCK_EXPR | PAREN_EXPR => current = parent,
            LET_STMT => {
                let ty = parent.children().find(|c| is_type(c.kind()))?;
                return Some(cx.text_of(ty));
            }
            _ => return None,
        }
    }
}

/// Whether an argument visibly borrows: `&x`, or a method such as `as_str` or `as_ref`.
fn borrows(arg: SyntaxNode<'_>) -> bool {
    let arg = unparen(arg);
    arg.kind() == REF_EXPR
        || MethodCall::of(arg).is_some_and(|m| {
            let name = text(m.name);
            m.arg_count() == 0
                && (name.starts_with("as_") && !name.ends_with("ptr") || name == "borrow" || name == "deref")
        })
}

/// Whether a comment with `SAFETY` stands before the call within the statement of the
/// function body that holds it, as before the `unsafe` block around it.
fn explained(call: SyntaxNode<'_>) -> bool {
    let mut statement = call;
    for ancestor in call.ancestors() {
        if ancestor.kind() == FN {
            break;
        }
        if ancestor.parent().is_some_and(|p| p.kind() == BLOCK && p.parent().is_some_and(|f| f.kind() == FN))
        {
            statement = ancestor;
            break;
        }
        statement = ancestor;
    }
    let start = call.text_range().start;
    statement
        .tokens()
        .take_while(|t| t.text_range().start <= start)
        .any(|t| comments_before(t).to_ascii_lowercase().contains("safety"))
}
