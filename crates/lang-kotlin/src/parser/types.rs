//! Types: named types with arguments, nullable, function, parenthesized and intersection
//! types, with annotations and `suspend` in front.

use super::{Done, P, decls};
use crate::kind::*;

/// A type, or an error if none starts here.
pub(super) fn type_ref(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let result = if p.at(AT) || p.at(SUSPEND_KW) || p.at(CONTEXT_KW) {
        let m = p.start();
        if decls::type_modifiers(p) {
            plain_type(p);
            Some(m.complete(p, ANNOTATED_TYPE))
        } else {
            m.abandon(p);
            plain_type(p)
        }
    } else {
        plain_type(p)
    };
    p.leave();
    result
}

/// A type without modifiers in front.
fn plain_type(p: &mut P<'_, '_>) -> Option<Done> {
    let mut lhs = atom(p)?;
    loop {
        if (p.at(DOT) || p.at(SAFE_DOT)) && p.nth_at(1, L_PAREN) && p.type_end != Some(p.pos()) {
            // A function type with a receiver: `T.(Int) -> Unit`.
            let receiver = lhs.precede(p).complete(p, RECEIVER_TYPE);
            let m = receiver.precede(p);
            p.bump();
            function_params(p);
            p.expect(ARROW);
            type_ref(p);
            lhs = m.complete(p, FUNCTION_TYPE);
        } else if p.at(QUESTION) && !p.newline_before(0) {
            let m = lhs.precede(p);
            p.bump();
            lhs = m.complete(p, NULLABLE_TYPE);
        } else if p.at(AMP) && !p.newline_before(0) {
            let m = lhs.precede(p);
            p.bump();
            atom(p);
            lhs = m.complete(p, INTERSECTION_TYPE);
        } else {
            return Some(lhs);
        }
    }
}

fn atom(p: &mut P<'_, '_>) -> Option<Done> {
    if p.at(L_PAREN) {
        let after = p.closer(p.pos()).map(|c| p.kind_at(c + 1));
        let m = p.start();
        if after == Some(ARROW) {
            function_params(p);
            p.bump();
            type_ref(p);
            return Some(m.complete(p, FUNCTION_TYPE));
        }
        p.bump();
        type_ref(p);
        p.expect(R_PAREN);
        return Some(m.complete(p, PAREN_TYPE));
    }
    if p.at_name() {
        return Some(user_type(p));
    }
    p.error("type expected");
    None
}

/// `a.b.C<T>.D`, ending at the receiver's `.` in a declaration with a receiver.
pub(super) fn user_type(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    loop {
        if p.at(LT) && !p.newline_before(0) {
            type_args(p);
        }
        if p.at(DOT) && p.nth_at_set(1, NAME_TOKENS) && p.type_end != Some(p.pos()) {
            p.bump_n(2);
        } else {
            break;
        }
    }
    m.complete(p, USER_TYPE)
}

/// `<A, out B, *>`.
pub(super) fn type_args(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(LT, GT, |p| {
        let projection = p.start();
        if p.at(STAR) {
            p.bump();
        } else {
            if (p.at(IN_KW) || p.at(OUT_KW)) && !p.nth_at_set(1, tx0_syntax::TokenSet::new(&[GT, COMMA])) {
                p.bump();
            }
            if type_ref(p).is_none() {
                projection.abandon(p);
                return false;
            }
        }
        projection.complete(p, TYPE_PROJECTION);
        true
    });
    m.complete(p, TYPE_ARGS);
}

/// The parameters of a function type: types, or names with types.
fn function_params(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(L_PAREN, R_PAREN, |p| {
        let param = p.start();
        if p.at_name() && p.nth_at(1, COLON) {
            p.bump_node(NAME);
            p.bump();
        }
        if type_ref(p).is_none() {
            param.abandon(p);
            return false;
        }
        param.complete(p, PARAM);
        true
    });
    m.complete(p, PARAM_LIST);
}
