//! Questions about declarations that several rules ask: their names, modifiers,
//! annotations, parameters and the classes they belong to.

use tx0_java::kind::{
    ANNOTATION, BLOCK, CLASS_BODY, CLASS_DECL, CLASS_TYPE, ENUM_BODY, ENUM_DECL, EXTENDS_CLAUSE,
    IMPLEMENTS_CLAUSE, INTERFACE_DECL, MODIFIERS, NAME, NAME_TOKENS, PARAM, PARAM_LIST, PRIMITIVE_TYPE,
    QUALIFIED_NAME, RECORD_DECL, UNION_TYPE, VOID_KW,
};
use tx0_syntax::{SyntaxKind, SyntaxNode};

use crate::scope::{Scopes, type_child};

/// The declared name of a declaration with a `NAME` child.
pub(crate) fn name(decl: SyntaxNode<'_>) -> Option<&[u8]> {
    decl.child(NAME).map(SyntaxNode::text)
}

/// The declared name as a string, for messages.
pub(crate) fn name_text(decl: SyntaxNode<'_>) -> String {
    name(decl).map_or(String::new(), |n| String::from_utf8_lossy(n).into_owned())
}

/// Whether the declaration has the given modifier keyword, such as `STATIC_KW`.
pub(crate) fn has_modifier(decl: SyntaxNode<'_>, keyword: SyntaxKind) -> bool {
    decl.child(MODIFIERS).is_some_and(|m| m.child_tokens().any(|t| t.kind() == keyword))
}

/// The simple names of the annotations of a declaration, as `Override` for
/// `@java.lang.Override`.
pub(crate) fn annotations(decl: SyntaxNode<'_>) -> impl Iterator<Item = &[u8]> {
    decl.child(MODIFIERS)
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|a| a.kind() == ANNOTATION)
        .filter_map(|a| a.child(QUALIFIED_NAME))
        .filter_map(|q| q.tokens().filter(|t| NAME_TOKENS.contains(t.kind())).last())
        .map(tx0_syntax::SyntaxToken::text)
}

/// Whether the declaration has an annotation of this simple name.
pub(crate) fn annotated(decl: SyntaxNode<'_>, simple: &str) -> bool {
    annotations(decl).any(|a| a == simple.as_bytes())
}

/// The parameters of a method or constructor.
pub(crate) fn parameters(method: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    method.child(PARAM_LIST).map(|l| l.children().filter(|p| p.kind() == PARAM).collect()).unwrap_or_default()
}

/// The body of a method, constructor or initializer.
pub(crate) fn body(decl: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    decl.child(BLOCK)
}

/// The last name of a class type, as `Map` for `java.util.Map<K, V>` and `Entry` for
/// `Map.Entry`.
pub(crate) fn simple_name(ty: SyntaxNode<'_>) -> Option<&[u8]> {
    if ty.kind() != CLASS_TYPE {
        return None;
    }
    ty.child_tokens().filter(|t| NAME_TOKENS.contains(t.kind())).last().map(tx0_syntax::SyntaxToken::text)
}

/// Whether a class type names the class `qualified`, by its simple name as the file
/// imports it or by its qualified name.
pub(crate) fn names_type(scopes: &Scopes<'_>, ty: SyntaxNode<'_>, qualified: &str) -> bool {
    if ty.kind() != CLASS_TYPE {
        return false;
    }
    let names: Vec<&[u8]> = ty
        .child_tokens()
        .filter(|t| NAME_TOKENS.contains(t.kind()))
        .map(tx0_syntax::SyntaxToken::text)
        .collect();
    match names.as_slice() {
        [simple] => scopes.type_is(simple, qualified),
        _ => names.join(&b'.') == qualified.as_bytes(),
    }
}

/// The class types of the parameter of a `catch` clause: one, or several for `A | B`.
pub(crate) fn caught_types(clause: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let Some(ty) = clause.child(PARAM).and_then(type_child) else { return Vec::new() };
    if ty.kind() == UNION_TYPE {
        ty.children().filter(|c| c.kind() == CLASS_TYPE).collect()
    } else {
        vec![ty]
    }
}

/// The type declaration whose body directly contains a member: a class, interface, enum or
/// record declaration, or `None` for an anonymous class or an enum constant's body.
pub(crate) fn owner_type(member: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let body = member.parent().filter(|b| b.kind() == CLASS_BODY || b.kind() == ENUM_BODY)?;
    body.parent().filter(|d| [CLASS_DECL, INTERFACE_DECL, ENUM_DECL, RECORD_DECL].contains(&d.kind()))
}

/// The members of a type declaration's body.
pub(crate) fn members(decl: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> {
    decl.children().filter(|b| b.kind() == CLASS_BODY || b.kind() == ENUM_BODY).flat_map(SyntaxNode::children)
}

/// The class types a declaration names in its `extends` and `implements` clauses.
pub(crate) fn supertypes(decl: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxNode<'_>> {
    decl.children()
        .filter(|c| c.kind() == EXTENDS_CLAUSE || c.kind() == IMPLEMENTS_CLAUSE)
        .flat_map(SyntaxNode::children)
        .filter(|t| t.kind() == CLASS_TYPE)
}

/// Whether a type declaration names a supertype of this simple name.
pub(crate) fn has_supertype(decl: SyntaxNode<'_>, simple: &str) -> bool {
    supertypes(decl).any(|t| simple_name(t) == Some(simple.as_bytes()))
}

/// Whether a method returns `void`.
pub(crate) fn returns_void(method: SyntaxNode<'_>) -> bool {
    method.child(PRIMITIVE_TYPE).is_some_and(|t| t.child_token(VOID_KW).is_some())
}

/// The declared return type of a method.
pub(crate) fn return_type(method: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    type_child(method)
}

/// Whether a method has this name and number of parameters.
pub(crate) fn is_method(method: SyntaxNode<'_>, method_name: &str, params: usize) -> bool {
    name(method) == Some(method_name.as_bytes()) && parameters(method).len() == params
}

/// Whether a comment on a line of its own lies within a node, between its first and last
/// token. A comment at the end of a line of code, after its first token, does not count.
pub(crate) fn has_own_line_comment(node: SyntaxNode<'_>) -> bool {
    node.tokens().skip(1).any(|t| own_line_comment(t))
}

/// Whether a token is preceded by a comment that starts a line.
pub(crate) fn own_line_comment(token: tx0_syntax::SyntaxToken<'_>) -> bool {
    let mut new_line = false;
    for piece in token.leading_trivia() {
        if piece.class() == tx0_syntax::TriviaClass::Comment && new_line {
            return true;
        }
        new_line |= piece.text().contains(&b'\n');
    }
    false
}

/// Whether any comment lies within a node, between its first and last token.
pub(crate) fn has_comment(node: SyntaxNode<'_>) -> bool {
    node.tokens().skip(1).any(|t| t.leading_trivia().any(|p| p.class() == tx0_syntax::TriviaClass::Comment))
}
