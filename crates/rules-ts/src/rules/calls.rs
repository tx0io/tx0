//! Calls of named functions, with their literal arguments and object options, as the
//! convention and security rules look for them.

use tx0_syntax::SyntaxNode;
use tx0_ts::kind::ARG_LIST;

/// The arguments of a call or `new` expression.
pub(super) fn args(call: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    call.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default()
}
