use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::scope::Scopes;
use crate::syntax::*;

declare! {
    /// `Vec::with_capacity(n)` reserves room for `n` elements but holds none: its length is
    /// zero, and `v[i] = x` panics for every `i`. The same holds for `Vec::new()` and
    /// `vec![]`. Elements are added with `push`, or the vector is created with its length,
    /// as `vec![0; n]`.
    ///
    /// Reported when the first use of a new, empty vector after its `let` indexes it with
    /// something other than a range, the use is not in a closure, which may run later, and
    /// no loop around the use touches the vector elsewhere, where an earlier pass may have
    /// added to it.
    IndexIntoEmptyVec, "index-into-empty-vec", Recommended, Warning, ["bug"],
    "a vector that was just created empty is indexed, which panics"
}

impl IndexIntoEmptyVec {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("Vec") && !cx.text_has("vec!") {
            return;
        }
        let scopes = Scopes::of(cx);
        for statement in cx.nodes_of(LET_STMT) {
            let Some(pattern) = statement.first_child().filter(|p| p.kind() == IDENT_PAT) else { continue };
            let Some(name) = pattern.child(NAME) else { continue };
            let Some(value) = statement.children().last() else { continue };
            let Some(how) = empty_vec(value) else { continue };
            let Some(index) = scopes.declared(name) else { continue };
            let Some(first) =
                scopes.uses(index).iter().map(|&id| cx.tree().node(id)).min_by_key(|u| u.text_range().start)
            else {
                continue;
            };
            let Some(indexing) =
                first.parent().filter(|p| p.kind() == INDEX_EXPR && p.first_child() == Some(first))
            else {
                continue;
            };
            // A range, as `v[..]`, is in bounds on an empty vector when it is empty itself.
            if indexing.children().nth(1).is_none_or(|at| unparen(at).kind() == RANGE_EXPR) {
                continue;
            }
            if !straight_after(cx, &scopes, index, statement, indexing, first) {
                continue;
            }
            let vector = item_name(pattern).unwrap_or("").to_string();
            cx.report(indexing, format!("`{vector}` is empty here, so indexing it panics"))
                .label(value, format!("created empty by `{how}`"))
                .note("add elements with `push`, or create the vector with its length, as `vec![value; n]`")
                .emit();
        }
    }
}

/// How an expression creates an empty vector, if it does.
fn empty_vec(value: SyntaxNode<'_>) -> Option<&'static str> {
    let value = unparen(value);
    if let Some(call) = Call::of(value) {
        if call.path_ends_with(&["Vec", "with_capacity"]) {
            return Some("Vec::with_capacity");
        }
        if call.path_ends_with(&["Vec", "new"]) && call.arguments().next().is_none() {
            return Some("Vec::new");
        }
        return None;
    }
    if value.kind() == MACRO_CALL
        && macro_name(value) == Some("vec")
        && macro_args(value).is_some_and(|a| a.is_empty())
    {
        return Some("vec![]");
    }
    None
}

/// Whether the indexing runs after the `let` with nothing in between that may have added
/// to the vector: it is not in a closure or nested item, and every loop around it within
/// the block of the `let` uses the vector only there.
fn straight_after(
    cx: &Context<'_>,
    scopes: &Scopes,
    binding: usize,
    statement: SyntaxNode<'_>,
    indexing: SyntaxNode<'_>,
    first: SyntaxNode<'_>,
) -> bool {
    let Some(block) = statement.parent() else { return false };
    for ancestor in indexing.ancestors().take_while(|a| *a != block) {
        if matches!(ancestor.kind(), CLOSURE_EXPR | FN) || is_async_block(ancestor) {
            return false;
        }
        if LOOPS.contains(&ancestor.kind()) {
            let range = ancestor.text_range();
            let touched = scopes.uses(binding).iter().map(|&id| cx.tree().node(id)).any(|u| {
                u != first && range.start <= u.text_range().start && u.text_range().end <= range.end
            });
            if touched {
                return false;
            }
        }
    }
    true
}
