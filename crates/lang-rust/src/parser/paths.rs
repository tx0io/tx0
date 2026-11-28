//! Paths and generic arguments.

use tx0_syntax::TokenSet;

use super::{Done, P, exprs, types};
use crate::kind::*;

/// Where a path is written, which decides how generic arguments are introduced.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    /// In a type: `Vec<T>`, `Fn(A) -> B`.
    Type,
    /// In an expression or pattern: `Vec::<T>::new`.
    Expr,
    /// In `use`, attributes and visibility: no generic arguments.
    Plain,
}

/// Tokens that can be a segment of a path.
pub(super) const SEGMENT: TokenSet = TokenSet::new(&[IDENT, SELF_KW, SUPER_KW, CRATE_KW, SELF_TYPE_KW]);

pub(super) fn at_path_start(p: &P<'_, '_>) -> bool {
    p.at_set(SEGMENT) || (p.at(COLON2) && p.nth_at_set(1, SEGMENT)) || p.at(LT) || p.at(SHL)
}

/// A path. A qualified path starts with `<Type as Trait>`.
pub(super) fn path(p: &mut P<'_, '_>, mode: Mode) -> Done {
    let m = p.start();
    if p.at(LT) || p.at(SHL) {
        qualifier(p);
        p.expect(COLON2);
    } else {
        p.eat(COLON2);
    }
    loop {
        if p.at_set(SEGMENT) {
            p.bump();
        } else {
            p.error("path segment expected");
            break;
        }
        match mode {
            Mode::Type => {
                if p.at(LT) || p.at(SHL) {
                    generic_args(p);
                } else if p.at(COLON2) && (p.nth_at(1, LT) || p.nth_at(1, SHL)) {
                    p.bump();
                    generic_args(p);
                } else if p.at(L_PAREN) {
                    paren_args(p);
                }
            }
            Mode::Expr => {
                if p.at(COLON2) && (p.nth_at(1, LT) || p.nth_at(1, SHL)) {
                    p.bump();
                    generic_args(p);
                }
            }
            Mode::Plain => {}
        }
        if p.at(COLON2) && p.nth_at_set(1, SEGMENT) {
            p.bump();
        } else {
            break;
        }
    }
    m.complete(p, PATH)
}

/// `<Type>` or `<Type as Trait>` before the first `::` of a path. A `<<` opens this and the
/// generic arguments around it; then this has no `<` of its own.
fn qualifier(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.eat(LT) {
        types::type_(p);
    } else {
        // `<<T as A>::B as C>::D`: the first `<` opens the outer qualifier.
        p.bump();
        let inner = p.start();
        types::type_(p);
        if p.eat(AS_KW) {
            path(p, Mode::Type);
        }
        p.expect(GT);
        inner.complete(p, QUALIFIER);
        p.expect(COLON2);
        path_rest(p);
    }
    if p.eat(AS_KW) {
        path(p, Mode::Type);
    }
    p.expect(GT);
    m.complete(p, QUALIFIER);
}

/// The segments after a qualifier inside another qualifier.
fn path_rest(p: &mut P<'_, '_>) {
    loop {
        if !p.eat_any(SEGMENT) {
            p.error("path segment expected");
            return;
        }
        if p.at(LT) {
            generic_args(p);
        }
        if p.at(COLON2) && p.nth_at_set(1, SEGMENT) {
            p.bump();
        } else {
            return;
        }
    }
}

/// `<T, 'a, N, Item = U, Item: Bound>`. A `<<` opens these and a qualified path in the
/// first argument.
pub(super) fn generic_args(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    if p.at(SHL) {
        p.bump();
        let arg = p.start();
        let ty = p.start();
        let path_m = p.start();
        // The qualifier's `<` is the second half of `<<`.
        let qualifier = p.start();
        types::type_(p);
        if p.eat(AS_KW) {
            path(p, Mode::Type);
        }
        p.expect(GT);
        qualifier.complete(p, QUALIFIER);
        p.expect(COLON2);
        path_rest(p);
        path_m.complete(p, PATH);
        ty.complete(p, PATH_TYPE);
        arg.complete(p, TYPE_ARG);
        if !p.at(GT) {
            p.expect(COMMA);
        }
    } else {
        p.bump();
    }
    loop {
        if p.at(GT) || p.at_eof() || p.at_list_stop() {
            break;
        }
        let before = p.pos();
        generic_arg(p);
        if p.pos() == before {
            p.error_and_skip("generic argument expected", TokenSet::new(&[GT]));
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    p.expect(GT);
    m.complete(p, GENERIC_ARGS);
    p.leave();
}

fn generic_arg(p: &mut P<'_, '_>) {
    match p.current() {
        LIFETIME => {
            p.bump_node(LIFETIME_ARG);
        }
        IDENT if (p.nth_at(1, EQ) && !p.nth_at(2, EQ)) || (p.nth_at(1, COLON) && !p.nth_at(2, COLON)) => {
            assoc_arg(p);
        }
        IDENT if p.nth_at(1, LT) && assoc_after_args(p) => assoc_arg(p),
        L_BRACE => {
            let m = p.start();
            exprs::block(p);
            m.complete(p, CONST_ARG);
        }
        MINUS | INT | FLOAT | CHAR | BYTE | STRING | RAW_STRING | BYTE_STRING | TRUE_KW | FALSE_KW => {
            let m = p.start();
            exprs::literal_or_negated(p);
            m.complete(p, CONST_ARG);
        }
        _ => {
            let m = p.start();
            types::type_(p);
            m.complete(p, TYPE_ARG);
        }
    }
}

/// Whether `Name<...>` at the current token is followed by `=` or `:`, as in
/// `Item<'a> = &'a T`. Looks only at the next few tokens.
fn assoc_after_args(p: &P<'_, '_>) -> bool {
    let mut depth = 0usize;
    for n in 1..16 {
        match p.nth(n) {
            LT => depth += 1,
            GT => {
                depth -= 1;
                if depth == 0 {
                    return matches!(p.nth(n + 1), EQ | COLON);
                }
            }
            IDENT | LIFETIME | COMMA | COLON2 | AMP => {}
            _ => return false,
        }
    }
    false
}

/// `Item = Type` or `Item: Bounds`, with generic arguments after the name.
fn assoc_arg(p: &mut P<'_, '_>) {
    let m = p.start();
    let n = p.start();
    p.bump();
    n.complete(p, NAME);
    if p.at(LT) {
        generic_args(p);
    }
    if p.eat(EQ) {
        if p.at(L_BRACE) || p.at_set(LITERALS) || p.at(MINUS) {
            let c = p.start();
            if p.at(L_BRACE) {
                exprs::block(p);
            } else {
                exprs::literal_or_negated(p);
            }
            c.complete(p, CONST_ARG);
        } else {
            types::type_(p);
        }
    } else {
        p.bump();
        types::bounds(p);
    }
    m.complete(p, ASSOC_TYPE_ARG);
}

/// `(A, B) -> C` after `Fn`, `FnMut` and `FnOnce`.
fn paren_args(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(L_PAREN, R_PAREN, |p| {
        types::type_(p);
        true
    });
    m.complete(p, PAREN_ARGS);
    if p.at(THIN_ARROW) {
        types::ret_type(p);
    }
}

impl P<'_, '_> {
    /// Consumes the current token if it is in `set`.
    pub(super) fn eat_any(&mut self, set: TokenSet) -> bool {
        let found = self.at_set(set);
        if found {
            self.bump();
        }
        found
    }
}
