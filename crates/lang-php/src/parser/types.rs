//! Types of parameters, properties, constants and returns.

use tx0_syntax::TokenSet;

use super::{Done, P};
use crate::kind::*;

/// Tokens that can name a type.
const TYPE_NAME: TokenSet =
    TokenSet::new(&[IDENT, QUALIFIED_NAME, ARRAY_KW, CALLABLE_KW, STATIC_KW, NULL_KW, FALSE_KW, TRUE_KW]);

pub(super) fn at_type_start(p: &P<'_, '_>) -> bool {
    p.at_set(TYPE_NAME) || p.at(QUESTION) || p.at(L_PAREN)
}

/// A type: nullable, a union or intersection, or a single one.
pub(super) fn type_(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    if p.at(QUESTION) {
        let m = p.start();
        p.bump();
        single(p);
        m.complete(p, NULLABLE_TYPE);
    } else if let Some(first) = single(p) {
        if p.at(PIPE) {
            let m = first.precede(p);
            while p.eat(PIPE) {
                single(p);
            }
            m.complete(p, UNION_TYPE);
        } else if at_intersection(p) {
            let m = first.precede(p);
            while at_intersection(p) {
                p.bump();
                single(p);
            }
            m.complete(p, INTERSECTION_TYPE);
        }
    }
    p.leave();
}

/// `&` between types, rather than before a parameter passed by reference.
fn at_intersection(p: &P<'_, '_>) -> bool {
    p.at(AMP) && !matches!(p.nth(1), VAR_NAME | DOT3 | AMP)
}

fn single(p: &mut P<'_, '_>) -> Option<Done> {
    if p.at(L_PAREN) {
        let m = p.start();
        p.bump();
        type_(p);
        p.expect(R_PAREN);
        return Some(m.complete(p, PAREN_TYPE));
    }
    if p.at_set(TYPE_NAME) {
        return Some(p.bump_node(NAMED_TYPE));
    }
    p.error("expected a type");
    None
}

/// A class name, as after `extends` and in `catch`.
pub(super) fn named_type(p: &mut P<'_, '_>) {
    if p.at(QUALIFIED_NAME) || p.at_set(NAME_LIKE) {
        p.bump_node(NAMED_TYPE);
    } else {
        p.error("expected a class name");
    }
}
