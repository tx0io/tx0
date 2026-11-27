//! Questions about calls that the idiom rules ask: which builtin or method is called, and
//! with which arguments.

use tx0_python::kind::{
    ARG_LIST, ATTRIBUTE_EXPR, CALL_EXPR, DOUBLE_STARRED_EXPR, IDENT, KEYWORD_ARG, STARRED_EXPR,
};
use tx0_syntax::SyntaxNode;

use crate::scope::Scopes;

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

/// The receiver and the method name of a call such as `items.append(x)`.
pub(crate) fn method_call(call: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, &[u8])> {
    if call.kind() != CALL_EXPR || call.child(ARG_LIST).is_none() {
        return None;
    }
    let callee = call.first_child().filter(|c| c.kind() == ATTRIBUTE_EXPR)?;
    Some((callee.first_child()?, callee.child_token(IDENT)?.text()))
}

/// The value of the keyword argument `name` of a call.
pub(crate) fn keyword<'a>(call: SyntaxNode<'a>, name: &[u8]) -> Option<SyntaxNode<'a>> {
    arguments(call)
        .into_iter()
        .filter(|a| a.kind() == KEYWORD_ARG)
        .find(|a| a.child_token(IDENT).is_some_and(|t| t.text() == name))
        .and_then(|a| a.children().last())
}
