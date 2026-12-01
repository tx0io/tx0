//! Calls of named functions, with their literal arguments and object options, as the
//! convention and security rules look for them.

use tx0_rule::{Context, NameIndex};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARG_LIST, CALL_EXPR, INDEX_EXPR, MEMBER_EXPR, NAME_REF, NEW_EXPR, OBJECT_EXPR, PROPERTY,
    SHORTHAND_PROPERTY, STRING, THIS_EXPR,
};

use crate::syntax::{Constant, constant, member_name_token, unparen};

/// The calls and `new` expressions of a file by the last name of their callee, so that a
/// rule looking for `createHash` pays only for the calls of that name.
pub(super) struct CallIndex(NameIndex);

impl CallIndex {
    fn new(cx: &Context<'_>) -> Self {
        let calls = cx.nodes_of(CALL_EXPR).chain(cx.nodes_of(NEW_EXPR));
        Self(NameIndex::new(calls.filter_map(|call| Some((name(call)?, call.id())))))
    }
}

/// The calls and `new` expressions of the file whose callee ends with one of the names, in
/// text order.
pub(super) fn named<'a>(cx: &Context<'a>, names: &[&str]) -> Vec<SyntaxNode<'a>> {
    let index = cx.shared(|_| CallIndex::new(cx));
    let names: Vec<&[u8]> = names.iter().map(|n| n.as_bytes()).collect();
    let tree = cx.tree();
    index.0.named(&names).into_iter().map(|id| tree.node(id)).collect()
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

/// What an expression names through the imports of the file: `jsonwebtoken.decode` for
/// `jwt.decode` after `import jwt from "jsonwebtoken"`, or for `decode` after
/// `const { decode } = require("jsonwebtoken")`. `None` for names declared otherwise.
pub(super) fn qualified(scopes: &crate::scope::Scopes<'_>, expr: SyntaxNode<'_>) -> Option<String> {
    let expr = unparen(expr);
    if expr.kind() == NAME_REF {
        let crate::scope::Target::Variable(var) = scopes.resolve(expr) else { return None };
        let mut bindings = scopes.bindings(var);
        let (Some(binding), None) = (bindings.next(), bindings.next()) else { return None };
        return crate::lower::import_qual(binding.kind, binding.node, binding.name);
    }
    if expr.kind() == MEMBER_EXPR {
        let mut out = qualified(scopes, expr.first_child()?)?;
        out.push('.');
        out.push_str(std::str::from_utf8(expr.last_token()?.text()).ok()?);
        return Some(out);
    }
    None
}

/// The initializer of the variable a name refers to, when it is declared once as a plain
/// name with an initializer and never assigned again: a `const`, or a `let` or `var`
/// without other writes.
pub(super) fn single_value<'a>(
    scopes: &crate::scope::Scopes<'a>,
    name: SyntaxNode<'_>,
) -> Option<SyntaxNode<'a>> {
    use crate::scope::{BindingKind, Target};
    let Target::Variable(var) = scopes.resolve(unparen(name)) else { return None };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return None };
    match binding.kind {
        BindingKind::Const => {}
        BindingKind::Let | BindingKind::Var => {
            if scopes.references(var).any(|r| r.access.writes() && r.token != binding.name) {
                return None;
            }
        }
        _ => return None,
    }
    if binding.node.kind() != tx0_ts::kind::DECLARATOR {
        return None;
    }
    let mut parts = binding.node.children();
    parts.next().filter(|n| n.kind() == tx0_ts::kind::NAME)?;
    parts.last().filter(|n| n.kind() != tx0_ts::kind::TYPE_ANNOTATION && n.kind() != tx0_ts::kind::NAME)
}

/// The part of an HTTP request an expression reads as it is, such as `body` for
/// `req.body.role` or `query` for `request.query`: a member path from `req` or `request`
/// (or `ctx.request`) through `body`, `query`, `params`, `headers` or `cookies`, directly
/// or through a `const` that holds one, including a field destructured from it as in
/// `const { q } = req.query`. `members` is the least number of names after the part.
pub(super) fn request_part(
    scopes: &crate::scope::Scopes<'_>,
    expr: SyntaxNode<'_>,
    members: usize,
) -> Option<&'static str> {
    use crate::scope::{BindingKind, Target};
    let expr = unparen(expr);
    let names = path(expr)?;
    let rest: Vec<&[u8]> = match names.as_slice() {
        [b"ctx", b"request", rest @ ..] | [b"req" | b"request", rest @ ..] => rest.to_vec(),
        [_] if expr.kind() == NAME_REF => {
            let Target::Variable(var) = scopes.resolve(expr) else { return None };
            let mut bindings = scopes.bindings(var);
            let (Some(binding), None) = (bindings.next(), bindings.next()) else { return None };
            if binding.kind != BindingKind::Const || binding.node.kind() != tx0_ts::kind::DECLARATOR {
                return None;
            }
            let pattern = binding.node.first_child()?;
            let init = binding.node.children().last().map(unparen)?;
            if pattern.kind() == tx0_ts::kind::NAME {
                return request_part(scopes, init, members);
            }
            let element =
                binding.name.parent().ancestors().find(|a| a.kind() == tx0_ts::kind::BINDING_ELEMENT)?;
            if pattern.kind() != tx0_ts::kind::OBJECT_PATTERN
                || element.parent() != Some(pattern)
                || element.text().starts_with(b"...")
            {
                return None;
            }
            return request_part(scopes, init, members.saturating_sub(1));
        }
        _ => return None,
    };
    let (part, after) = rest.split_first()?;
    if after.len() < members {
        return None;
    }
    match *part {
        b"body" => Some("body"),
        b"query" => Some("query"),
        b"params" => Some("params"),
        b"headers" => Some("headers"),
        b"cookies" => Some("cookies"),
        _ => None,
    }
}
