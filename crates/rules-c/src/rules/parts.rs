//! Statements and expressions taken apart, for the rules of this module's siblings.

use tx0_c::kind::{
    ARG_LIST, ASSIGN_EXPR, CALL_EXPR, DECLARATION, EQ, GT, GT_EQ, HEADER_NAME, INCLUDE_DIRECTIVE,
    INIT_DECLARATOR, L_PAREN, LT, LT_EQ, MACRO_ARG, MACRO_STMT, MINUS_EQ, MINUS2, PAREN_EXPR, PLUS_EQ, PLUS2,
    POSTFIX_EXPR, PREFIX_EXPR, R_PAREN, SEMICOLON, SPECIFIERS, TOKEN_TREE,
};
use tx0_rule::Context;
use tx0_syntax::{Element, SyntaxKind, SyntaxNode, SyntaxToken};

use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{Call, declarator_name, is_directive, unparen};
use crate::types::{Derived, IntWidth, derivations, int_width, specifiers_width};

/// The parts of a `for` statement, each absent where the head leaves it out.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ForParts<'a> {
    pub(crate) init: Option<SyntaxNode<'a>>,
    pub(crate) condition: Option<SyntaxNode<'a>>,
    pub(crate) step: Option<SyntaxNode<'a>>,
    pub(crate) body: Option<SyntaxNode<'a>>,
}

/// The parts of a `FOR_STMT`, or `None` if a directive stands in its head.
pub(crate) fn for_parts(stmt: SyntaxNode<'_>) -> Option<ForParts<'_>> {
    let mut parts = ForParts::default();
    let (mut open, mut semicolons, mut closed) = (false, 0, false);
    for element in stmt.elements() {
        match element {
            Element::Token(t) if t.kind() == L_PAREN && !open => open = true,
            Element::Token(t) if t.kind() == SEMICOLON && open && !closed => semicolons += 1,
            Element::Token(t) if t.kind() == R_PAREN && open && !closed => closed = true,
            Element::Token(_) => {}
            Element::Node(n) if is_directive(n.kind()) => return None,
            Element::Node(n) if closed => parts.body = Some(n),
            Element::Node(n) if n.kind() == DECLARATION && semicolons == 0 => {
                parts.init = Some(n);
                semicolons = 1;
            }
            Element::Node(n) => match semicolons {
                0 => parts.init = Some(n),
                1 => parts.condition = Some(n),
                2 => parts.step = Some(n),
                _ => return None,
            },
        }
    }
    closed.then_some(parts)
}

/// How a `for` step moves a variable: up with `i++`, `++i` and `i += c`, down with `i--`,
/// `--i` and `i -= c`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direction {
    Up,
    Down,
}

/// The local variable or parameter a step increments or decrements, and the direction. A
/// compound assignment counts only with a positive literal.
pub(crate) fn stepped<'a>(scopes: &Scopes<'a>, step: SyntaxNode<'_>) -> Option<(Decl<'a>, Direction)> {
    let step = unparen(step);
    let kind = step.kind();
    let (target, direction) = if kind == POSTFIX_EXPR || kind == PREFIX_EXPR {
        let direction = if step.child_token(PLUS2).is_some() {
            Direction::Up
        } else if step.child_token(MINUS2).is_some() {
            Direction::Down
        } else {
            return None;
        };
        (step.first_child()?, direction)
    } else if kind == ASSIGN_EXPR {
        let op = crate::syntax::operation(step)?;
        let direction = match op.op() {
            k if k == PLUS_EQ => Direction::Up,
            k if k == MINUS_EQ => Direction::Down,
            _ => return None,
        };
        if crate::facts::constant(op.right).is_none_or(|v| v <= 0) || op.right.kind() != tx0_c::kind::LITERAL
        {
            return None;
        }
        (op.left, direction)
    } else {
        return None;
    };
    let decl = scopes.decl_of(target)?;
    (matches!(decl.kind, DeclKind::Local | DeclKind::Parameter) && decl.certain())
        .then_some((decl, direction))
}

/// A relational operator taken apart: `<`, `<=`, `>` or `>=`.
pub(crate) fn relational(kind: SyntaxKind) -> bool {
    [LT, LT_EQ, GT, GT_EQ].contains(&kind)
}

/// The operator with its operands swapped: `<` for `>`.
pub(crate) fn mirrored(kind: SyntaxKind) -> SyntaxKind {
    match kind {
        k if k == LT => GT,
        k if k == GT => LT,
        k if k == LT_EQ => GT_EQ,
        k if k == GT_EQ => LT_EQ,
        k => k,
    }
}

/// Whether a macro use in a node may change a variable: a statement or argument the parser
/// read as a macro use spells its name, or a call of something that may be a macro is given
/// it.
pub(crate) fn macro_may_change(scopes: &Scopes<'_>, node: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    let name = decl.name.text();
    node.descendants().any(|n| {
        let kind = n.kind();
        if [MACRO_STMT, MACRO_ARG, TOKEN_TREE].contains(&kind) {
            return n.tokens().any(|t| t.text() == name);
        }
        if kind == CALL_EXPR {
            let known = Call::of(n).is_some_and(|c| super::known_function(scopes, c.name()));
            return !known && n.child(ARG_LIST).is_some_and(|a| a.tokens().any(|t| t.text() == name));
        }
        false
    })
}

/// The variable a value is stored in, by an initializer or a plain assignment, with the
/// integer width its declaration shows and its name: `int t = v;`, `t = v;`. The value may
/// be in parentheses, but not cast.
pub(crate) fn stored_width(scopes: &Scopes<'_>, value: SyntaxNode<'_>) -> Option<(IntWidth, String)> {
    let mut node = value;
    while let Some(parent) = node.parent().filter(|p| p.kind() == PAREN_EXPR) {
        node = parent;
    }
    let parent = node.parent()?;
    if parent.kind() == INIT_DECLARATOR {
        let declarator = parent.first_child()?;
        if declarator == node || !derivations(declarator)?.is_empty() {
            return None;
        }
        let declaration = parent.parent().filter(|d| d.kind() == DECLARATION)?;
        let width = specifiers_width(declaration.child(SPECIFIERS)?)?;
        let name = declarator_name(declarator)?;
        return Some((width, text(name)));
    }
    if parent.kind() == ASSIGN_EXPR && parent.child_token(EQ).is_some() && parent.first_child() != Some(node)
    {
        let decl = scopes.decl_of(parent.first_child()?)?;
        return Some((int_width(&decl)?, text(decl.name)));
    }
    None
}

/// Whether the file includes a header of the system by this name, as `#include <stdlib.h>`.
pub(crate) fn includes(cx: &Context<'_>, header: &[u8]) -> bool {
    cx.nodes_of(INCLUDE_DIRECTIVE).any(|d| {
        d.child_tokens().any(|t| {
            t.kind() == HEADER_NAME
                && t.text().strip_prefix(b"<").and_then(|r| r.strip_suffix(b">")) == Some(header)
        })
    })
}

/// Whether a declaration stands in a block of a function or in the head of a `for`.
pub(crate) fn in_block(declaration: SyntaxNode<'_>) -> bool {
    declaration
        .parent()
        .is_some_and(|p| p.kind() == tx0_c::kind::COMPOUND_STMT || p.kind() == tx0_c::kind::FOR_STMT)
        && declaration.ancestors().any(|a| a.kind() == tx0_c::kind::FUNCTION_DEF)
}

/// The text of a token, as a string for messages.
pub(crate) fn text(token: SyntaxToken<'_>) -> String {
    String::from_utf8_lossy(token.text()).into_owned()
}

/// Whether a variable is an array, or with `pointers` also a pointer, whose elements are
/// certainly wider than a byte by its declaration: integers of a known width above eight
/// bits, floating values, structs, unions, pointers or arrays.
pub(crate) fn wide_elements(decl: &Decl<'_>, pointers: bool) -> bool {
    if !decl.certain() {
        return false;
    }
    let Some(derived) = decl.declarator.and_then(derivations) else { return false };
    let outer = match derived.first() {
        Some(Derived::Array) => true,
        Some(Derived::Pointer { .. }) => pointers,
        _ => false,
    };
    if !outer {
        return false;
    }
    match derived.get(1) {
        None => {}
        Some(Derived::Pointer { .. } | Derived::Array) => return true,
        Some(Derived::Function) => return false,
    }
    let Some(specifiers) = decl.specifiers else { return false };
    if let Some(width) = specifiers_width(specifiers) {
        return width.bits > 8;
    }
    let floating = specifiers
        .child_tokens()
        .any(|t| t.kind() == tx0_c::kind::FLOAT_KW || t.kind() == tx0_c::kind::DOUBLE_KW)
        && !specifiers.child_tokens().any(|t| t.kind() == tx0_c::kind::CHAR_KW);
    floating
        || specifiers
            .children()
            .any(|c| c.kind() == tx0_c::kind::STRUCT_SPEC || c.kind() == tx0_c::kind::UNION_SPEC)
}
