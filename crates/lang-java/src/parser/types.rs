//! Types, type arguments, type parameters and dimensions.

use tx0_syntax::TokenSet;

use super::{Done, P, decls, lookahead};
use crate::kind::*;

/// Names that cannot name a type: `var`, `yield` and `record`.
const RESTRICTED: TokenSet = TokenSet::new(&[VAR_KW, YIELD_KW, RECORD_KW]);

/// What was parsed as a type.
#[derive(Clone, Copy)]
pub(super) struct Parsed {
    pub(super) done: Done,
    /// The type is `var`, possibly with dimensions.
    pub(super) var: bool,
}

/// Whether the current token can start a type.
pub(super) fn at_type_start(p: &P<'_, '_>) -> bool {
    p.at_set(PRIMITIVE_TYPES.union(NAME_TOKENS)) || p.at(AT) && !p.nth_at(1, INTERFACE_KW)
}

/// A type, where `var` is not allowed.
pub(super) fn ty(p: &mut P<'_, '_>) -> Option<Done> {
    type_with(p, false).map(|parsed| parsed.done)
}

/// A type. With `allow_var`, as for local variables, a lone `var` is a `VAR_TYPE`;
/// otherwise it is an error, as are `yield` and `record` as names of types.
pub(super) fn type_with(p: &mut P<'_, '_>, allow_var: bool) -> Option<Parsed> {
    if !at_type_start(p) {
        p.error("type expected");
        return None;
    }
    if !p.enter() {
        return None;
    }
    let m = p.start();
    decls::annotations(p);
    let mut var = false;
    let base = if p.at_set(PRIMITIVE_TYPES) {
        p.bump();
        m.complete(p, PRIMITIVE_TYPE)
    } else if p.at_set(NAME_TOKENS) {
        let simple = !matches!(p.nth(1), DOT | LT);
        if simple && p.at_set(RESTRICTED) {
            if allow_var && p.at(VAR_KW) {
                var = true;
                p.bump();
                let done = m.complete(p, VAR_TYPE);
                if at_dims(p) {
                    p.error("`var` is not allowed as the element type of an array");
                }
                let result = dims_opt(p, done);
                p.leave();
                return Some(Parsed { done: result, var });
            }
            p.error("this name is restricted and cannot name a type here");
        }
        class_type_rest(p, m, false)
    } else {
        p.error("type expected");
        m.complete(p, CLASS_TYPE)
    };
    let result = dims_opt(p, base);
    p.leave();
    Some(Parsed { done: result, var })
}

/// A class type from its first name, with the marker opened before its annotations.
/// With `diamond`, as after `new`, the type arguments may be `<>`.
pub(super) fn class_type_rest(p: &mut P<'_, '_>, m: super::Marker, diamond: bool) -> Done {
    loop {
        if p.at_set(NAME_TOKENS) {
            p.bump();
        } else {
            p.error("identifier expected");
            break;
        }
        if p.at(LT) {
            type_args_with(p, diamond);
        }
        if p.at(DOT) && NAME_TOKENS.contains(p.kind_at(lookahead::skip_annotations(p, p.pos() + 1))) {
            p.bump();
            decls::annotations(p);
            continue;
        }
        break;
    }
    m.complete(p, CLASS_TYPE)
}

/// Wraps `base` in an `ARRAY_TYPE` if dimensions follow.
pub(super) fn dims_opt(p: &mut P<'_, '_>, base: Done) -> Done {
    if !at_dims(p) {
        return base;
    }
    let m = base.precede(p);
    dims(p);
    m.complete(p, ARRAY_TYPE)
}

/// Whether `[]`, possibly after annotations, follows.
pub(super) fn at_dims(p: &P<'_, '_>) -> bool {
    let at = lookahead::skip_annotations(p, p.pos());
    p.kind_at(at) == L_BRACK && p.kind_at(at + 1) == R_BRACK
}

/// Dimensions: `[]` pairs, each after optional annotations.
pub(super) fn dims(p: &mut P<'_, '_>) {
    let m = p.start();
    while at_dims(p) {
        decls::annotations(p);
        p.bump();
        p.bump();
    }
    m.complete(p, DIMS);
}

/// Type arguments, `<` to `>`. With `diamond`, they may be empty.
pub(super) fn type_args(p: &mut P<'_, '_>) -> Done {
    type_args_with(p, false)
}

pub(super) fn type_args_with(p: &mut P<'_, '_>, diamond: bool) -> Done {
    let m = p.start();
    p.bump();
    if p.at(GT) {
        if !diamond {
            p.error("type arguments expected");
        }
        p.bump();
        return m.complete(p, TYPE_ARGS);
    }
    loop {
        if p.at(QUESTION) || p.at(AT) && wildcard_after_annotations(p) {
            wildcard(p);
        } else if ty(p).is_none() {
            break;
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    p.expect(GT);
    m.complete(p, TYPE_ARGS)
}

fn wildcard_after_annotations(p: &P<'_, '_>) -> bool {
    p.kind_at(lookahead::skip_annotations(p, p.pos())) == QUESTION
}

fn wildcard(p: &mut P<'_, '_>) {
    let m = p.start();
    decls::annotations(p);
    p.expect(QUESTION);
    if p.at(EXTENDS_KW) || p.at(SUPER_KW) {
        p.bump();
        ty(p);
    }
    m.complete(p, WILDCARD);
}

/// Type parameters, `<` to `>`.
pub(super) fn type_params(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(LT, GT, |p| {
        let m = p.start();
        decls::modifiers(p, decls::Place::Annotations);
        decls::type_name(p);
        if p.eat(EXTENDS_KW) {
            ty(p);
            while p.eat(AMP) {
                ty(p);
            }
        }
        m.complete(p, TYPE_PARAM);
        true
    });
    m.complete(p, TYPE_PARAMS);
}
