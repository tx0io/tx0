//! Calls of named functions, with their literal arguments and object options, as the
//! convention and security rules look for them.

use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode};
use tx0_ts::kind::{
    ARG_LIST, CALL_EXPR, INDEX_EXPR, MEMBER_EXPR, NAME_REF, NEW_EXPR, OBJECT_EXPR, PROPERTY,
    SHORTHAND_PROPERTY, STRING, THIS_EXPR,
};

use crate::syntax::{Constant, constant, member_name_token, unparen};

/// The calls and `new` expressions of a file by the last name of their callee, so that a
/// rule looking for `createHash` pays only for the calls of that name.
pub(super) struct CallIndex {
    /// Sorted by name.
    calls: Vec<(Box<[u8]>, NodeId)>,
}

impl CallIndex {
    fn new(cx: &Context<'_>) -> Self {
        let mut calls: Vec<(Box<[u8]>, NodeId)> = cx
            .nodes_of(CALL_EXPR)
            .chain(cx.nodes_of(NEW_EXPR))
            .filter_map(|call| Some((name(call)?.into(), call.id())))
            .collect();
        calls.sort();
        Self { calls }
    }
}

/// The calls and `new` expressions of the file whose callee ends with one of the names, in
/// text order.
pub(super) fn named<'a>(cx: &Context<'a>, names: &[&str]) -> Vec<SyntaxNode<'a>> {
    let index = cx.shared(|_| CallIndex::new(cx));
    let tree = cx.tree();
    let mut out = Vec::new();
    for name in names {
        let start = index.calls.partition_point(|(n, _)| &**n < name.as_bytes());
        out.extend(
            index.calls[start..]
                .iter()
                .take_while(|(n, _)| &**n == name.as_bytes())
                .map(|(_, id)| tree.node(*id)),
        );
    }
    out.sort_by_key(|n| n.id().0);
    out
}

/// The last name of the callee of a call or `new` expression, as `createHash` in
/// `crypto.createHash(...)` and `eval` in `eval(...)`.
pub(super) fn name(call: SyntaxNode<'_>) -> Option<&[u8]> {
    let callee = unparen(callee(call)?);
    let kind = callee.kind();
    if kind == NAME_REF || kind == MEMBER_EXPR {
        return Some(callee.last_token()?.text());
    }
    None
}

/// The names of an expression as written, outermost first: `["crypto", "createHash"]` for
/// `crypto.createHash` and `["eval"]` for `eval`. `this` counts as the name `this`, and a
/// string index as `a["b"]` as the name `b`; any other expression, such as a call result
/// or a computed member, gives `None`.
pub(super) fn path(expr: SyntaxNode<'_>) -> Option<Vec<&[u8]>> {
    let expr = unparen(expr);
    let kind = expr.kind();
    if kind == NAME_REF {
        return Some(vec![expr.first_token()?.text()]);
    }
    if kind == THIS_EXPR {
        return Some(vec![b"this"]);
    }
    if kind == MEMBER_EXPR {
        let mut out = path(expr.first_child()?)?;
        out.push(expr.last_token()?.text());
        return Some(out);
    }
    if kind == INDEX_EXPR {
        let mut out = path(expr.first_child()?)?;
        let key = expr.children().nth(1)?;
        if !matches!(constant(key), Some(Constant::String(_))) {
            return None;
        }
        let text = key.first_token()?.text();
        out.push(text.get(1..text.len().checked_sub(1)?)?);
        return Some(out);
    }
    None
}

/// The callee of a call or `new` expression.
pub(super) fn callee(call: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if call.kind() != CALL_EXPR && call.kind() != NEW_EXPR {
        return None;
    }
    call.children().find(|c| c.kind() != ARG_LIST)
}

/// The object a method is called on: `crypto` in `crypto.createHash(...)`.
pub(super) fn receiver(call: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let callee = unparen(callee(call)?);
    (callee.kind() == MEMBER_EXPR).then(|| callee.first_child()).flatten()
}

/// The arguments of a call or `new` expression.
pub(super) fn args(call: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    call.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default()
}

/// The value of a string literal or of a template without substitutions.
pub(super) fn string(expr: SyntaxNode<'_>) -> Option<String> {
    match constant(expr) {
        Some(Constant::String(s)) => Some(s),
        _ => None,
    }
}

/// The value of the property `name` of an object literal, the last one if it is given
/// twice. A shorthand property `{ name }` gives the property itself.
pub(super) fn property<'a>(object: SyntaxNode<'a>, name: &str) -> Option<SyntaxNode<'a>> {
    let object = unparen(object);
    if object.kind() != OBJECT_EXPR {
        return None;
    }
    let mut found = None;
    for member in object.children() {
        if member.kind() == PROPERTY {
            if property_name(member).as_deref() == Some(name.as_bytes()) {
                found = member.children().last();
            }
        } else if member.kind() == SHORTHAND_PROPERTY && member.text() == name.as_bytes() {
            found = Some(member);
        }
    }
    found
}

/// The name of an object literal property as written, without the quotes of a string.
pub(super) fn property_name(member: SyntaxNode<'_>) -> Option<Vec<u8>> {
    let token = member_name_token(member)?;
    let text = token.text();
    if token.kind() == STRING {
        return text.get(1..text.len().checked_sub(1)?).map(<[u8]>::to_vec);
    }
    Some(text.to_vec())
}

/// Whether a callee path ends with the given names.
pub(super) fn ends_with(path: &[&[u8]], names: &[&str]) -> bool {
    path.len() >= names.len()
        && path[path.len() - names.len()..].iter().zip(names).all(|(a, b)| *a == b.as_bytes())
}
