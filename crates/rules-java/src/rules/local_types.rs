//! The types a file declares, found by their simple names, for the rules that ask about a
//! class used in the same file: whether it is a record, which methods it declares and
//! which supertypes it names. A name declared twice in the file, as by two nested classes,
//! is not looked up, since the file alone does not say which one is meant.

use tx0_java::kind::{ANNOTATION_TYPE_DECL, CLASS_DECL, ENUM_DECL, INTERFACE_DECL, NAME, RECORD_DECL};
use tx0_rule::Context;
use tx0_syntax::{SyntaxKind, SyntaxNode};

use crate::decl;

/// The kinds of type declarations.
pub(crate) const TYPE_DECLS: [SyntaxKind; 5] =
    [CLASS_DECL, INTERFACE_DECL, ENUM_DECL, RECORD_DECL, ANNOTATION_TYPE_DECL];

/// The one type declaration of the file with this simple name, if there is exactly one.
pub(crate) fn declared<'a>(cx: &Context<'a>, name: &[u8]) -> Option<SyntaxNode<'a>> {
    if !crate::scope::Scopes::of(cx).declares_type(name) {
        return None;
    }
    let mut found = None;
    for kind in TYPE_DECLS {
        for node in cx.nodes_of(kind) {
            if node.child(NAME).is_some_and(|n| n.text() == name) {
                if found.is_some() {
                    return None;
                }
                found = Some(node);
            }
        }
    }
    found
}

/// Whether a type declaration names no supertype, so that everything it has is declared in
/// it or comes from `Object`.
pub(crate) fn stands_alone(decl: SyntaxNode<'_>) -> bool {
    decl::supertypes(decl).next().is_none()
}
