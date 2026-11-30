use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::syntax::*;

declare! {
    /// `unsafe impl<T> Send for Wrapper<T> {}` makes the wrapper sendable for every `T`, also
    /// for `Rc<u8>` or a `RefCell`, which must stay on one thread. Safe code can then move or
    /// share such a value across threads through the wrapper, which is a data race. A wrapper
    /// that holds or hands out a `T` needs `T: Send` (or `T: Sync` for shared access) on
    /// its implementation, as the standard containers have.
    ///
    /// Reported for an `unsafe impl` of `Send` or `Sync` for a public struct declared in the
    /// same file, whose type parameter has neither bound, in the parameter list or a `where`
    /// clause. A parameter that the struct uses only inside `PhantomData`, or that is bounded
    /// by a trait that may require `Send` itself, is left out, and so are private helper
    /// types, which only their own module can fill with a value.
    SendSyncWithoutBound, "send-sync-impl-without-bound", Strict, Warning, ["bug", "unsafe", "concurrency"],
    "`Send` or `Sync` is implemented for a generic type without requiring it of the type parameter"
}

/// Bounds that are known not to require `Send` or `Sync`.
const NEUTRAL_BOUNDS: [&str; 24] = [
    "Sized",
    "Clone",
    "Copy",
    "Debug",
    "Display",
    "Default",
    "PartialEq",
    "Eq",
    "PartialOrd",
    "Ord",
    "Hash",
    "AsRef",
    "AsMut",
    "Borrow",
    "Into",
    "From",
    "Iterator",
    "IntoIterator",
    "Fn",
    "FnMut",
    "FnOnce",
    "Future",
    "Unpin",
    "Deref",
];

impl SendSyncWithoutBound {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("unsafe impl") {
            return;
        }
        for item in cx.nodes_of(IMPL) {
            if item.child_token(UNSAFE_KW).is_none() || item.child_token(FOR_KW).is_none() {
                continue;
            }
            let mut types = item.children().filter(|c| is_type(c.kind()));
            let (Some(trait_type), Some(self_type)) = (types.next(), types.next()) else { continue };
            let trait_path = path_text(trait_type);
            let marker = match trait_path.rsplit("::").next() {
                Some(m @ ("Send" | "Sync")) if trait_path == m || ends_with(&trait_path, &["marker", m]) => m,
                _ => continue,
            };
            let Some(params) = item.child(GENERIC_PARAMS) else { continue };
            for param in params.children().filter(|p| p.kind() == TYPE_PARAM) {
                let Some(name) = item_name(param) else { continue };
                let Some(declaration) = public_struct(cx, self_type) else { continue };
                if !mentions(self_type, name) || bounded(item, param, name) || phantom_only(declaration, name)
                {
                    continue;
                }
                let self_text = one_line_cut(cx, self_type);
                report_at(cx, item.child_token(UNSAFE_KW).expect("checked above"), format!(
                    "`{marker}` is implemented for `{self_text}` without requiring `{name}: Send` or `{name}: Sync`"
                ))
                .label(param, format!("`{name}` may be a type that must stay on one thread"))
                .note(format!("add the bound `{name}: {marker}`, or the one the type's use of `{name}` needs"))
                .emit();
            }
        }
    }
}

/// Whether a type mentions the parameter as a path segment.
fn mentions(ty: SyntaxNode<'_>, name: &str) -> bool {
    ty.descendants()
        .filter(|d| d.kind() == PATH)
        .any(|p| p.child_tokens().any(|t| t.kind() == IDENT && text(t) == name))
}

/// Whether the parameter has a bound that requires, or may require, `Send` or `Sync`: in
/// its own bound list or in a `where` predicate on it.
fn bounded(item: SyntaxNode<'_>, param: SyntaxNode<'_>, name: &str) -> bool {
    let mut lists: Vec<SyntaxNode<'_>> = param.children().filter(|c| c.kind() == TYPE_BOUND_LIST).collect();
    if let Some(clause) = item.child(WHERE_CLAUSE) {
        for predicate in clause.children().filter(|c| c.kind() == WHERE_PRED) {
            let bounded_type = predicate.children().find(|c| is_type(c.kind()));
            if bounded_type
                .is_some_and(|t| path_text(t) == name && t.descendants().all(|d| d.kind() != GENERIC_ARGS))
            {
                lists.extend(predicate.children().filter(|c| c.kind() == TYPE_BOUND_LIST));
            }
        }
    }
    lists.iter().flat_map(|l| l.children()).filter(|b| b.kind() == TYPE_BOUND).any(|bound| {
        let path = bound.descendants().find(|d| d.kind() == PATH).map(path_text).unwrap_or_default();
        let Some(last) = path.rsplit("::").next().filter(|l| !l.is_empty()) else { return false };
        // A lifetime or `?Sized` has no path, and leaves nothing to check.
        !NEUTRAL_BOUNDS.contains(&last)
    })
}

/// The declaration of the implementing type, when it is a struct of this file declared
/// `pub` without restriction.
fn public_struct<'a>(cx: &Context<'a>, self_type: SyntaxNode<'_>) -> Option<SyntaxNode<'a>> {
    let type_path = path_text(self_type);
    let type_name = type_path.rsplit("::").next()?;
    let declaration = cx.nodes_of(STRUCT).find(|s| item_name(*s) == Some(type_name))?;
    let visibility = declaration.child(VISIBILITY)?;
    (cx.text_of(visibility) == "pub").then_some(declaration)
}

/// Whether the struct uses the parameter only inside `PhantomData`, so that no value of it
/// is held.
fn phantom_only(declaration: SyntaxNode<'_>, name: &str) -> bool {
    let Some(fields) =
        declaration.children().find(|c| matches!(c.kind(), RECORD_FIELD_LIST | TUPLE_FIELD_LIST))
    else {
        return false;
    };
    let uses: Vec<SyntaxNode<'_>> = fields
        .descendants()
        .filter(|d| d.kind() == PATH && d.child_tokens().any(|t| t.kind() == IDENT && text(t) == name))
        .collect();
    !uses.is_empty()
        && uses.iter().all(|u| {
            u.ancestors()
                .take_while(|a| *a != fields)
                .any(|a| a.kind() == PATH && a.child_tokens().any(|t| text(t) == "PhantomData"))
        })
}
