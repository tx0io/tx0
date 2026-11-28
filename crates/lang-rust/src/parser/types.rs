//! Types, bounds, generic parameters and where clauses.

use tx0_syntax::TokenSet;

use super::paths::{self, Mode};
use super::{P, attrs, exprs, items};
use crate::kind::*;

/// Tokens that can start a type.
pub(super) const TYPE_START: TokenSet = paths::SEGMENT.union(TokenSet::new(&[
    COLON2, LT, SHL, L_PAREN, BANG, UNDERSCORE, AMP, AMP2, STAR, L_BRACK, FN_KW, UNSAFE_KW, EXTERN_KW,
    FOR_KW, IMPL_KW, DYN_KW, QUESTION,
]));

/// A type. Trait objects and `impl Trait` take `+` bounds.
pub(super) fn type_(p: &mut P<'_, '_>) {
    type_with(p, true);
}

/// A type in which `+` does not continue the type, as after `&` or `as`.
pub(super) fn type_no_bounds(p: &mut P<'_, '_>) {
    type_with(p, false);
}

fn type_with(p: &mut P<'_, '_>, allow_bounds: bool) {
    if !p.enter() {
        return;
    }
    match p.current() {
        L_PAREN => paren_or_tuple(p),
        BANG => {
            p.bump_node(NEVER_TYPE);
        }
        UNDERSCORE => {
            p.bump_node(INFER_TYPE);
        }
        AMP | AMP2 => {
            let m = p.start();
            p.bump();
            p.eat(LIFETIME);
            p.eat(MUT_KW);
            type_no_bounds(p);
            m.complete(p, REF_TYPE);
        }
        STAR => {
            let m = p.start();
            p.bump();
            if !p.eat(CONST_KW) && !p.eat(MUT_KW) {
                p.error("`const` or `mut` expected");
            }
            type_no_bounds(p);
            m.complete(p, PTR_TYPE);
        }
        L_BRACK => {
            let m = p.start();
            p.bump();
            type_(p);
            let kind = if p.eat(SEMICOLON) {
                exprs::expr(p);
                ARRAY_TYPE
            } else {
                SLICE_TYPE
            };
            p.expect(R_BRACK);
            m.complete(p, kind);
        }
        FN_KW | UNSAFE_KW | EXTERN_KW => fn_ptr(p),
        FOR_KW => {
            let m = p.start();
            for_binder(p);
            type_no_bounds(p);
            m.complete(p, FOR_TYPE);
        }
        IMPL_KW => {
            let m = p.start();
            p.bump();
            bounds_with(p, allow_bounds);
            m.complete(p, IMPL_TRAIT_TYPE);
        }
        DYN_KW => {
            let m = p.start();
            p.bump();
            bounds_with(p, allow_bounds);
            m.complete(p, DYN_TRAIT_TYPE);
        }
        QUESTION => {
            // `?Sized` where a bound is expected; parsed as a trait object for recovery.
            let m = p.start();
            bounds_with(p, allow_bounds);
            m.complete(p, DYN_TRAIT_TYPE);
        }
        _ if paths::at_path_start(p) => path_type(p, allow_bounds),
        _ => p.error("type expected"),
    }
    p.leave();
}

fn path_type(p: &mut P<'_, '_>, allow_bounds: bool) {
    let single = p.at(IDENT) && p.nth_at(1, BANG);
    let name = if single { Some(p.current_text()) } else { None };
    let path = paths::path(p, Mode::Type);
    if p.at(BANG) {
        let call = path.precede(p);
        attrs::macro_call_rest(p, call, name).precede(p).complete(p, MACRO_TYPE);
        return;
    }
    let path = path.precede(p).complete(p, PATH_TYPE);
    // `Trait + Send` without `dyn`, as edition 2015 wrote trait objects.
    if allow_bounds && p.at(PLUS) {
        let obj = path.precede(p);
        while p.eat(PLUS) {
            bound(p);
        }
        obj.complete(p, DYN_TRAIT_TYPE);
    }
}

fn paren_or_tuple(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    let mut count = 0;
    let mut trailing = false;
    while !p.at(R_PAREN) && !p.at_list_stop() {
        type_(p);
        count += 1;
        trailing = p.eat(COMMA);
        if !trailing {
            break;
        }
    }
    p.expect(R_PAREN);
    m.complete(p, if count == 1 && !trailing { PAREN_TYPE } else { TUPLE_TYPE });
}

/// `unsafe extern "C" fn(A, B) -> C`.
fn fn_ptr(p: &mut P<'_, '_>) {
    let m = p.start();
    p.eat(UNSAFE_KW);
    if p.at(EXTERN_KW) {
        items::abi(p);
    }
    p.expect(FN_KW);
    if p.at(L_PAREN) {
        items::param_list(p, items::Params::FnPtr);
    } else {
        p.error("parameters expected");
    }
    if p.at(THIN_ARROW) {
        ret_type_no_bounds(p);
    }
    m.complete(p, FN_PTR_TYPE);
}

/// `-> Type`.
pub(super) fn ret_type(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    type_(p);
    m.complete(p, RET_TYPE);
}

fn ret_type_no_bounds(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    type_no_bounds(p);
    m.complete(p, RET_TYPE);
}

/// `for<'a, 'b>`.
pub(super) fn for_binder(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.at(LT) {
        generic_params(p);
    } else {
        p.error("`<` expected");
    }
    m.complete(p, FOR_BINDER);
}

/// Bounds separated by `+`: `Clone + Send + 'a`.
pub(super) fn bounds(p: &mut P<'_, '_>) {
    bounds_with(p, true);
}

fn bounds_with(p: &mut P<'_, '_>, allow_plus: bool) {
    let m = p.start();
    loop {
        if !at_bound_start(p) {
            break;
        }
        bound(p);
        if !allow_plus || !p.eat(PLUS) {
            break;
        }
    }
    m.complete(p, TYPE_BOUND_LIST);
}

fn at_bound_start(p: &P<'_, '_>) -> bool {
    p.at(LIFETIME)
        || p.at(QUESTION)
        || p.at(TILDE)
        || p.at(L_PAREN)
        || p.at(FOR_KW)
        || p.at(CONST_KW)
        || p.at(ASYNC_KW)
        || p.at(BANG)
        || p.at(USE_KW)
        || paths::at_path_start(p)
}

fn bound(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    match p.current() {
        LIFETIME => p.bump(),
        L_PAREN => {
            p.bump();
            bound(p);
            p.expect(R_PAREN);
        }
        USE_KW => {
            // `use<'a, T>`: what an `impl Trait` captures.
            p.bump();
            if p.at(LT) {
                paths::generic_args(p);
            }
        }
        _ => {
            if p.at(TILDE) && p.nth_at(1, CONST_KW) {
                p.bump_n(2);
            }
            p.eat(CONST_KW);
            p.eat(ASYNC_KW);
            p.eat(QUESTION);
            p.eat(BANG);
            if p.at(FOR_KW) {
                for_binder(p);
            }
            if paths::at_path_start(p) {
                let t = p.start();
                paths::path(p, Mode::Type);
                t.complete(p, PATH_TYPE);
            } else {
                p.error("bound expected");
            }
        }
    }
    m.complete(p, TYPE_BOUND);
    p.leave();
}

/// `<'a, T: Bound = Default, const N: usize>`.
pub(super) fn generic_params(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    loop {
        if p.at(GT) || p.at_list_stop() {
            break;
        }
        let before = p.pos();
        generic_param(p);
        if p.pos() == before {
            p.error_and_skip("generic parameter expected", TokenSet::new(&[GT, COMMA]));
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    p.expect(GT);
    m.complete(p, GENERIC_PARAMS);
}

fn generic_param(p: &mut P<'_, '_>) {
    let m = p.start();
    attrs::outer_attrs(p);
    let kind = match p.current() {
        LIFETIME => {
            p.bump();
            if p.eat(COLON) {
                bounds(p);
            }
            LIFETIME_PARAM
        }
        CONST_KW => {
            p.bump();
            items::name(p);
            p.expect(COLON);
            type_(p);
            if p.eat(EQ) {
                if p.at(L_BRACE) {
                    exprs::block(p);
                } else if paths::at_path_start(p) {
                    type_(p);
                } else {
                    exprs::literal_or_negated(p);
                }
            }
            CONST_PARAM
        }
        IDENT => {
            items::name(p);
            if p.eat(COLON) {
                bounds(p);
            }
            if p.eat(EQ) {
                type_(p);
            }
            TYPE_PARAM
        }
        _ => {
            m.abandon(p);
            return;
        }
    };
    m.complete(p, kind);
}

/// `where T: Clone, 'a: 'b, for<'x> F: Fn(&'x u8)`.
pub(super) fn where_clause(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    loop {
        if !(p.at(LIFETIME) || p.at(FOR_KW) || p.at_set(TYPE_START)) || p.at_list_stop() {
            break;
        }
        let pred = p.start();
        if p.at(FOR_KW) {
            for_binder(p);
        }
        if p.at(LIFETIME) {
            p.bump();
        } else {
            type_no_bounds(p);
        }
        if p.expect(COLON) {
            bounds(p);
        }
        pred.complete(p, WHERE_PRED);
        if !p.eat(COMMA) {
            break;
        }
    }
    m.complete(p, WHERE_CLAUSE);
}
