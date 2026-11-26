//! Types, signatures, parameter lists and type parameters.

use tx0_syntax::{CompletedMarker, Parser, SyntaxKind, TokenSet};

use super::exprs::{self, Restriction};
use super::{at_item_start, at_outdented_decl, comma_list, decls, enter, error_bump, separator};
use crate::kind::*;

pub(super) fn is_type_start(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        IDENT | STAR | L_BRACK | L_PAREN | FUNC_KW | MAP_KW | CHAN_KW | ARROW | STRUCT_KW | INTERFACE_KW
    )
}

pub(super) fn at_type_start(p: &Parser<'_>) -> bool {
    is_type_start(p.current())
}

pub(super) fn type_(p: &mut Parser<'_>) -> Option<CompletedMarker> {
    if !enter(p) {
        return None;
    }
    let parsed = match p.current() {
        _ if at_item_start(p) => {
            p.error("expected type");
            None
        }
        IDENT => Some(type_name(p)),
        L_BRACK => Some(array_or_slice(p)),
        STRUCT_KW => Some(struct_type(p)),
        INTERFACE_KW => Some(interface_type(p)),
        STAR => Some(wrap(p, POINTER_TYPE, element)),
        L_PAREN => Some(wrap(p, PAREN_TYPE, |p| {
            element(p);
            p.expect(R_PAREN);
        })),
        FUNC_KW => Some(wrap(p, FUNC_TYPE, signature)),
        MAP_KW => Some(wrap(p, MAP_TYPE, |p| {
            p.expect(L_BRACK);
            element(p);
            p.expect(R_BRACK);
            element(p);
        })),
        CHAN_KW => Some(wrap(p, CHAN_TYPE, |p| {
            p.eat(ARROW);
            element(p);
        })),
        ARROW => Some(wrap(p, CHAN_TYPE, |p| {
            p.expect(CHAN_KW);
            element(p);
        })),
        _ => {
            p.error("expected type");
            None
        }
    };
    p.leave();
    parsed
}

/// Consumes the current token and runs `rest` inside a node of the given kind.
fn wrap(p: &mut Parser<'_>, kind: SyntaxKind, rest: impl FnOnce(&mut Parser<'_>)) -> CompletedMarker {
    let m = p.start();
    p.bump();
    rest(p);
    m.complete(p, kind)
}

/// A type that is part of another one. It reports its own absence.
fn element(p: &mut Parser<'_>) {
    type_(p);
}

/// `IDENT ['.' IDENT] [TYPE_ARGS]`, at an identifier.
pub(super) fn type_name(p: &mut Parser<'_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    if p.eat(DOT) {
        p.expect(IDENT);
    }
    if p.at(L_BRACK) {
        let args = p.start();
        if p.nth_at(1, R_BRACK) {
            p.error("expected type argument list");
        }
        comma_list(p, L_BRACK, R_BRACK, element);
        args.complete(p, TYPE_ARGS);
    }
    m.complete(p, TYPE_NAME)
}

/// `[]T`, `[N]T` or `[...]T`, at `[`.
pub(super) fn array_or_slice(p: &mut Parser<'_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    if p.eat(R_BRACK) {
        type_(p);
        return m.complete(p, SLICE_TYPE);
    }
    if !p.eat(ELLIPSIS) {
        exprs::expr(p, Restriction::None);
    }
    p.expect(R_BRACK);
    type_(p);
    m.complete(p, ARRAY_TYPE)
}

/// Parameters and the optional result.
pub(super) fn signature(p: &mut Parser<'_>) {
    params(p, PARAM_LIST);
    if p.at(L_PAREN) {
        params(p, RESULT);
    } else if at_type_start(p) {
        let m = p.start();
        type_(p);
        m.complete(p, RESULT);
    }
}

/// A parenthesized list of parameter declarations, as a node of the given kind.
///
/// Whether `a, b` declares two names or two types depends on what comes later: in
/// `(a, b int)` they are names of type `int`, in `(a, b)` they are types. A lone
/// identifier is first parsed as a parameter whose type is that name; when a declaration
/// with a name and a type follows, the lone ones before it are rewritten into names of
/// that declaration. Each rewrite touches a constant number of events.
pub(super) fn params(p: &mut Parser<'_>, kind: SyntaxKind) {
    let list = p.start();
    let mut lone: Vec<(CompletedMarker, CompletedMarker)> = Vec::new();
    let mut named = false;
    comma_list(p, L_PAREN, R_PAREN, |p| match param(p) {
        Param::Lone(decl, name) => lone.push((decl, name)),
        Param::Named(decl) => {
            named = true;
            if let Some(&(first, _)) = lone.first() {
                for (i, &(decl, name)) in lone.iter().enumerate() {
                    name.dissolve(p);
                    if i > 0 {
                        decl.dissolve(p);
                    }
                }
                first.extend_to(p, decl);
            }
            lone.clear();
        }
        Param::Type => lone.clear(),
        Param::Missing => {}
    });
    if named && !lone.is_empty() {
        p.error("missing parameter type");
    }
    list.complete(p, kind);
}

enum Param {
    /// A single identifier, which may turn out to be a name: the declaration and its type.
    Lone(CompletedMarker, CompletedMarker),
    Named(CompletedMarker),
    Type,
    Missing,
}

fn param(p: &mut Parser<'_>) -> Param {
    let decl = p.start();
    let named = match p.current() {
        IDENT => match p.nth(1) {
            COMMA | R_PAREN => {
                let name = type_name(p);
                return Param::Lone(decl.complete(p, PARAM_DECL), name);
            }
            L_BRACK => name_and_bracket(p),
            DOT => {
                type_name(p);
                false
            }
            ELLIPSIS => {
                p.bump();
                p.bump();
                type_(p);
                true
            }
            next if is_type_start(next) => {
                p.bump();
                type_(p);
                true
            }
            _ => {
                type_name(p);
                false
            }
        },
        ELLIPSIS => {
            p.bump();
            type_(p);
            false
        }
        kind if is_type_start(kind) => {
            type_(p);
            false
        }
        _ => {
            p.error("expected parameter");
            decl.abandon(p);
            return Param::Missing;
        }
    };
    let decl = decl.complete(p, PARAM_DECL);
    if named { Param::Named(decl) } else { Param::Type }
}

/// At an identifier followed by `[`, in a parameter or field: either a name with an array
/// or slice type, `a [N]T` or `a []T`, or an instantiated type, `T[A, B]`. The brackets
/// are parsed first; an array is told apart by a type after `]`. Returns whether the
/// identifier is a name.
fn name_and_bracket(p: &mut Parser<'_>) -> bool {
    let ty = p.start();
    p.bump();
    let brackets = p.start();
    p.bump();
    let array = if p.eat(R_BRACK) {
        Some(SLICE_TYPE)
    } else if p.at(ELLIPSIS) && p.nth_at(1, R_BRACK) {
        p.bump();
        p.bump();
        Some(ARRAY_TYPE)
    } else {
        exprs::expr(p, Restriction::None);
        (p.at(R_BRACK) && is_type_start(p.nth(1))).then(|| {
            p.bump();
            ARRAY_TYPE
        })
    };
    if let Some(kind) = array {
        type_(p);
        brackets.complete(p, kind);
        ty.abandon(p);
        return true;
    }
    while p.eat(COMMA) && !p.at(R_BRACK) {
        exprs::expr(p, Restriction::None);
    }
    p.expect(R_BRACK);
    brackets.complete(p, TYPE_ARGS);
    ty.complete(p, TYPE_NAME);
    false
}

/// Whether the `[` after the name in a type declaration opens type parameters rather than
/// an array length. `[P any]`, `[P, Q any]` and `[P interface{...}]` are type parameters;
/// `[N]T` and `[N * M]T` are arrays. As in the Go toolchain, `[P *C]` and `[P (C)]` are
/// arrays unless a type that cannot be an expression follows the `*` or `(`, or a comma
/// follows the first element.
pub(super) fn at_type_params(p: &Parser<'_>) -> bool {
    if !p.nth_at(1, IDENT) {
        return false;
    }
    let type_literal = || matches!(p.nth(3), L_BRACK | STRUCT_KW | INTERFACE_KW | FUNC_KW | MAP_KW | CHAN_KW);
    match p.nth(2) {
        IDENT | COMMA | INTERFACE_KW | STRUCT_KW | FUNC_KW | MAP_KW | CHAN_KW | L_BRACK | TILDE | ARROW => {
            true
        }
        STAR => type_literal() || scan(p, 1) == Some(COMMA),
        // `P (T)` must be the whole element: in `[f(chan int)()]`, the call is a length.
        L_PAREN => match scan(p, 1) {
            Some(COMMA) => true,
            Some(_) => type_literal() && scan_end(p, 3).is_some_and(|end| p.nth_at(end + 1, R_BRACK)),
            None => false,
        },
        _ => false,
    }
}

/// The kind of the token that ends the element starting `from` tokens ahead: a comma or
/// a closing bracket outside any brackets the element opens.
fn scan(p: &Parser<'_>, from: usize) -> Option<SyntaxKind> {
    scan_end(p, from).map(|end| p.nth(end))
}

/// How many tokens ahead the element starting `from` tokens ahead ends. The scan is
/// bounded, so that it adds a constant to the cost of each declaration; an element longer
/// than that is taken to be an array length.
fn scan_end(p: &Parser<'_>, from: usize) -> Option<usize> {
    const LIMIT: usize = 256;
    let mut depth = 0u32;
    for n in from..from + LIMIT {
        match p.nth(n) {
            L_PAREN | L_BRACK | L_BRACE => depth += 1,
            R_PAREN | R_BRACK | R_BRACE | COMMA if depth == 0 => return Some(n),
            R_PAREN | R_BRACK | R_BRACE => depth -= 1,
            SyntaxKind::EOF => return None,
            _ => {}
        }
    }
    None
}

/// `'[' TYPE_PARAM {',' TYPE_PARAM} [','] ']'`, at `[`.
pub(super) fn type_params(p: &mut Parser<'_>) {
    let list = p.start();
    comma_list(p, L_BRACK, R_BRACK, |p| {
        if !p.at(IDENT) {
            p.error("expected type parameter");
            return;
        }
        let param = p.start();
        decls::names(p);
        if constraint(p).is_none() {
            p.error("expected type constraint");
        }
        param.complete(p, TYPE_PARAM);
    });
    list.complete(p, TYPE_PARAMS);
}

/// A constraint or interface element: terms joined by `|`, each a type or `~` and a type.
fn constraint(p: &mut Parser<'_>) -> Option<CompletedMarker> {
    let first = term(p)?;
    if !p.at(PIPE) {
        return Some(first);
    }
    let union = first.precede(p);
    while p.eat(PIPE) {
        term(p);
    }
    Some(union.complete(p, UNION_TYPE))
}

fn term(p: &mut Parser<'_>) -> Option<CompletedMarker> {
    if p.at(TILDE) {
        Some(wrap(p, TILDE_TYPE, element))
    } else if at_type_start(p) {
        type_(p)
    } else {
        None
    }
}

const BODY_RECOVERY: TokenSet = TokenSet::new(&[R_BRACE, SEMICOLON]);

/// Repeats `member` inside braces, one per line or semicolon.
fn body(p: &mut Parser<'_>, mut member: impl FnMut(&mut Parser<'_>)) {
    p.expect(L_BRACE);
    let mut indented = false;
    while !p.at(R_BRACE) && !p.at_eof() && !at_item_start(p) && !at_outdented_decl(p, &mut indented) {
        if !p.eat(SEMICOLON) {
            member(p);
            separator(p, TokenSet::new(&[R_BRACE]));
        }
    }
    p.expect(R_BRACE);
}

fn struct_type(p: &mut Parser<'_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    body(p, field);
    m.complete(p, STRUCT_TYPE)
}

fn field(p: &mut Parser<'_>) {
    let m = p.start();
    match p.current() {
        IDENT => match p.nth(1) {
            DOT | STRING | SEMICOLON | R_BRACE => {
                type_name(p);
            }
            L_BRACK => {
                name_and_bracket(p);
            }
            _ => {
                decls::names(p);
                type_(p);
            }
        },
        STAR => {
            let pointer = p.start();
            p.bump();
            if p.at(IDENT) {
                type_name(p);
            } else {
                p.error("expected embedded type name");
            }
            pointer.complete(p, POINTER_TYPE);
        }
        L_PAREN => {
            p.error("embedded types cannot be parenthesized");
            type_(p);
        }
        _ => {
            m.abandon(p);
            error_bump(p, "expected field name or embedded type", BODY_RECOVERY);
            return;
        }
    }
    p.eat(STRING);
    m.complete(p, FIELD_DECL);
}

fn interface_type(p: &mut Parser<'_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    body(p, |p| {
        if p.at(IDENT) && p.nth_at(1, L_PAREN) {
            let method = p.start();
            p.bump();
            signature(p);
            method.complete(p, METHOD_ELEM);
        } else if at_type_start(p) || p.at(TILDE) {
            let elem = p.start();
            constraint(p);
            elem.complete(p, TYPE_ELEM);
        } else {
            error_bump(p, "expected method or embedded type", BODY_RECOVERY);
        }
    });
    m.complete(p, INTERFACE_TYPE)
}
