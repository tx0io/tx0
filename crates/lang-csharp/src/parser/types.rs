//! Types.

use super::lookahead::Mode;
use super::{Done, P};
use crate::kind::contextual::{MANAGED, UNMANAGED};
use crate::kind::*;

/// A type, read as `mode` says.
pub(super) fn ty(p: &mut P<'_, '_>, mode: Mode) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let done = ty_inner(p, mode);
    p.leave();
    done
}

fn ty_inner(p: &mut P<'_, '_>, mode: Mode) -> Option<Done> {
    let mut done = match p.current() {
        REF_KW => {
            let m = p.start();
            p.bump();
            p.eat(READONLY_KW);
            ty(p, mode);
            return Some(m.complete(p, REF_TYPE));
        }
        kind if PREDEFINED_TYPES.contains(kind) => p.bump_node(PREDEFINED_TYPE),
        IDENT => named_type(p, mode),
        L_PAREN => tuple_type(p),
        DELEGATE_KW if p.nth_at(1, STAR) => function_pointer(p),
        _ => {
            p.error("type expected");
            return None;
        }
    };
    loop {
        let at = p.pos();
        let kind = match p.current() {
            QUESTION if p.nullable_at(at, mode) => {
                let m = done.precede(p);
                p.bump();
                m.complete(p, NULLABLE_TYPE)
            }
            L_BRACK if matches!(p.nth(1), COMMA | R_BRACK) => {
                let m = done.precede(p);
                while p.at(L_BRACK) && matches!(p.nth(1), COMMA | R_BRACK) {
                    rank_spec(p);
                }
                m.complete(p, ARRAY_TYPE)
            }
            STAR if p.pointer_at(at, mode) => {
                let m = done.precede(p);
                p.bump();
                m.complete(p, POINTER_TYPE)
            }
            _ => break,
        };
        done = kind;
    }
    Some(done)
}

/// The type of an object or array creation: like a type in a declaration, but `?` only
/// before `[`, `(` or `{`, `*` only before `[` or `*`, and array ranks only without sizes.
pub(super) fn creation_type(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let mut done = match p.current() {
        kind if PREDEFINED_TYPES.contains(kind) => Some(p.bump_node(PREDEFINED_TYPE)),
        IDENT => Some(named_type(p, Mode::Decl)),
        L_PAREN => Some(tuple_type(p)),
        _ => {
            p.error("type expected");
            None
        }
    };
    if let Some(mut inner) = done {
        loop {
            if p.at(STAR) && matches!(p.nth(1), L_BRACK | STAR) {
                let m = inner.precede(p);
                p.bump();
                inner = m.complete(p, POINTER_TYPE);
            } else if p.at(QUESTION) && matches!(p.nth(1), L_BRACK | L_PAREN | L_BRACE) {
                let m = inner.precede(p);
                p.bump();
                inner = m.complete(p, NULLABLE_TYPE);
            } else if p.at(L_BRACK) && matches!(p.nth(1), COMMA | R_BRACK) {
                let m = inner.precede(p);
                while p.at(L_BRACK) && matches!(p.nth(1), COMMA | R_BRACK) {
                    rank_spec(p);
                }
                inner = m.complete(p, ARRAY_TYPE);
            } else {
                break;
            }
        }
        done = Some(inner);
    }
    p.leave();
    done
}

/// `'[' ','* ']'`.
pub(super) fn rank_spec(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    while p.eat(COMMA) {}
    p.expect(R_BRACK);
    m.complete(p, RANK_SPEC);
}

/// `(IDENT '::')? IDENT TYPE_ARGS? ('.' IDENT TYPE_ARGS?)*`. In expressions, `<` starts type
/// arguments only where the lexer found its `>`.
pub(super) fn named_type(p: &mut P<'_, '_>, mode: Mode) -> Done {
    let m = p.start();
    if p.nth_at(1, COLON2) && p.nth_at(2, IDENT) {
        p.bump_n(2);
    }
    loop {
        p.expect(IDENT);
        if p.at(LT) && (mode != Mode::Expr || p.closer(p.pos()).is_some()) {
            type_args(p);
        }
        if p.at(DOT) && p.nth_at(1, IDENT) {
            p.bump();
        } else {
            break;
        }
    }
    m.complete(p, NAMED_TYPE)
}

/// `'<' (Type? (',' Type?)*) '>'`, where types can be left out, as in `typeof(Func<,>)`.
pub(super) fn type_args(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    loop {
        if p.at(GT) {
            break;
        }
        if !p.at(COMMA) && ty(p, Mode::Decl).is_none() {
            break;
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    p.expect(GT);
    m.complete(p, TYPE_ARGS)
}

/// `'(' TUPLE_ELEMENT (',' TUPLE_ELEMENT)+ ')'`.
fn tuple_type(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    loop {
        let element = p.start();
        if ty(p, Mode::Decl).is_none() {
            element.abandon(p);
            break;
        }
        if p.at(IDENT) {
            p.bump();
        }
        element.complete(p, TUPLE_ELEMENT);
        if !p.eat(COMMA) {
            break;
        }
    }
    p.expect(R_PAREN);
    m.complete(p, TUPLE_TYPE)
}

/// `delegate* unmanaged[Cdecl]<int, void>`.
fn function_pointer(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump_n(2);
    if p.at(IDENT) && matches!(p.nth_contextual(0), MANAGED | UNMANAGED) {
        p.bump();
        if p.at(L_BRACK) {
            p.comma_list(L_BRACK, R_BRACK, false, |p| p.eat(IDENT));
        }
    }
    if p.expect(LT) {
        loop {
            if matches!(p.current(), REF_KW | IN_KW | OUT_KW) {
                p.bump();
                p.eat(READONLY_KW);
            }
            if ty(p, Mode::Decl).is_none() || !p.eat(COMMA) {
                break;
            }
        }
        p.expect(GT);
    }
    m.complete(p, FUNCTION_POINTER_TYPE)
}
