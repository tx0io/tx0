//! Questions about calls that the idiom rules ask: which builtin or method is called, and
//! with which arguments.

use tx0_python::kind::{
    ARG_LIST, AS_KW, ATTRIBUTE_EXPR, CALL_EXPR, DOT, DOTTED_NAME, DOUBLE_STARRED_EXPR, ELLIPSIS, IDENT,
    IMPORT_FROM_STMT, IMPORT_STMT, KEYWORD_ARG, STARRED_EXPR,
};
use tx0_syntax::SyntaxNode;

use crate::scope::{BindingKind, Scopes, Target};

/// The builtin a call calls, such as `list` in `list(x)`, if its callee is a name that
/// refers to the builtin.
pub(crate) fn builtin_callee(scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> Option<&'static str> {
    if call.kind() != CALL_EXPR || call.child(ARG_LIST).is_none() {
        return None;
    }
    scopes.builtin(call.first_child()?)
}

/// The arguments of a call, in order.
pub(crate) fn arguments(call: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    call.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default()
}

/// The only argument of a call that has exactly one, given by position and not unpacked.
pub(crate) fn only_argument(call: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let args = arguments(call);
    match args.as_slice() {
        [arg] if ![KEYWORD_ARG, STARRED_EXPR, DOUBLE_STARRED_EXPR].contains(&arg.kind()) => Some(*arg),
        _ => None,
    }
}

/// The full dotted name an expression refers to through the imports of the file:
/// `dt.datetime.now` is `datetime.datetime.now` after `import datetime as dt`, and `datetime`
/// after `from datetime import datetime` is `datetime.datetime`. A builtin is its own name.
/// Names bound in other ways than by imports, and relative imports, give `None`.
pub(crate) fn dotted(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<String> {
    let expr = crate::syntax::unparen(expr);
    if expr.kind() == ATTRIBUTE_EXPR {
        let mut base = dotted(scopes, expr.first_child()?)?;
        base.push('.');
        base.push_str(&String::from_utf8_lossy(expr.child_token(IDENT)?.text()));
        return Some(base);
    }
    match scopes.resolve(expr) {
        Target::Builtin(name) => Some(name.to_owned()),
        Target::Variable(var) => {
            let mut bindings = scopes.bindings(var);
            let first = bindings.next()?;
            if first.kind != BindingKind::Import || bindings.any(|b| b.kind != BindingKind::Import) {
                return None;
            }
            import_path(first.node)
        }
        Target::Unknown => None,
    }
}

/// The dotted path that an imported name stands for.
fn import_path(alias: SyntaxNode<'_>) -> Option<String> {
    let stmt = alias.parent()?;
    let words = |node: SyntaxNode<'_>| -> Vec<String> {
        node.child_tokens()
            .filter(|t| t.kind() == IDENT)
            .map(|t| String::from_utf8_lossy(t.text()).into_owned())
            .collect()
    };
    let renamed = alias.child_token(AS_KW).is_some();
    if stmt.kind() == IMPORT_STMT {
        let path = words(alias.child(DOTTED_NAME)?);
        // `import a.b` binds `a`; `import a.b as c` binds the whole path.
        return if renamed { Some(path.join(".")) } else { path.into_iter().next() };
    }
    if stmt.kind() != IMPORT_FROM_STMT || stmt.child_tokens().any(|t| t.kind() == DOT || t.kind() == ELLIPSIS)
    {
        return None;
    }
    let mut path = words(stmt.child(DOTTED_NAME)?);
    path.push(String::from_utf8_lossy(alias.child_token(IDENT)?.text()).into_owned());
    Some(path.join("."))
}

/// The dotted name of the function a call calls, as [`dotted`] gives it.
pub(crate) fn callee_path(scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> Option<String> {
    if call.kind() != CALL_EXPR || call.child(ARG_LIST).is_none() {
        return None;
    }
    dotted(scopes, call.first_child()?)
}

/// The value of the keyword argument `name` of a call.
pub(crate) fn keyword<'a>(call: SyntaxNode<'a>, name: &[u8]) -> Option<SyntaxNode<'a>> {
    arguments(call)
        .into_iter()
        .filter(|a| a.kind() == KEYWORD_ARG)
        .find(|a| a.child_token(IDENT).is_some_and(|t| t.text() == name))
        .and_then(|a| a.children().last())
}

/// Whether a call passes `**kwargs`, which may hold any keyword.
pub(crate) fn has_unpacked_keywords(call: SyntaxNode<'_>) -> bool {
    arguments(call).iter().any(|a| a.kind() == DOUBLE_STARRED_EXPR)
}

/// The receiver and the method name of a call such as `items.append(x)`.
pub(crate) fn method_call(call: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, &[u8])> {
    if call.kind() != CALL_EXPR || call.child(ARG_LIST).is_none() {
        return None;
    }
    let callee = call.first_child().filter(|c| c.kind() == ATTRIBUTE_EXPR)?;
    Some((callee.first_child()?, callee.child_token(IDENT)?.text()))
}
