//! Parameter lists of functions and lambdas, and type parameter lists.

use tx0_syntax::{Parser, TokenSet};

use super::exprs::{self, expression};
use super::{LINE_END, error_bump};
use crate::kind::*;

/// `'(' parameters ')'` of a function definition.
pub(super) fn parameters(p: &mut Parser<'_>) {
    let m = p.start();
    p.bump();
    parameter_list(p, R_PAREN);
    p.expect(R_PAREN);
    m.complete(p, PARAMETERS);
}

/// The parameters of a lambda, up to the `:`. They have no annotations.
pub(super) fn lambda_parameters(p: &mut Parser<'_>) {
    let m = p.start();
    parameter_list(p, COLON);
    m.complete(p, PARAMETERS);
}

/// Where the parameters are in a list: `CPython` checks their order while parsing. Each
/// flag is one fact the checks need.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)]
struct Order {
    /// Some parameter came before, so a `/` may follow.
    any: bool,
    slash: bool,
    /// A `*` or `*args` came; parameters after it are keyword-only.
    star: bool,
    /// A bare `*` that still needs a keyword-only parameter after it.
    bare_star: bool,
    double_star: bool,
    /// A positional parameter with a default came, so all later ones need one.
    default: bool,
}

/// Parameters separated by commas, up to `end`. Annotations are allowed unless `end`
/// is the colon of a lambda.
fn parameter_list(p: &mut Parser<'_>, end: tx0_syntax::SyntaxKind) {
    let stop = TokenSet::new(&[COMMA, end]).union(LINE_END);
    let annotated = end == R_PAREN;
    let mut order = Order::default();
    while !p.at(end) && !p.at_set(LINE_END) {
        if order.double_star {
            p.error("arguments cannot follow var-keyword argument");
        }
        let before = p.position();
        match p.current() {
            SLASH => {
                if order.slash {
                    p.error("/ may appear only once");
                } else if order.star {
                    p.error("/ must be ahead of *");
                } else if !order.any {
                    p.error("at least one argument must precede /");
                }
                order.slash = true;
                p.bump();
            }
            STAR => {
                if order.star {
                    p.error("* argument may appear only once");
                }
                order.star = true;
                if p.nth_at(1, IDENT) {
                    let param = p.start();
                    p.bump();
                    p.bump();
                    if annotated && p.eat(COLON) {
                        exprs::star_expression(p);
                    }
                    param.complete(p, STAR_PARAM);
                } else {
                    p.bump();
                    order.bare_star = true;
                }
                if p.at(EQ) {
                    p.error("var-positional argument cannot have default value");
                    p.bump();
                    expression(p);
                }
            }
            STAR_STAR => {
                if order.bare_star {
                    p.error("named arguments must follow bare *");
                    order.bare_star = false;
                }
                order.double_star = true;
                let param = p.start();
                p.bump();
                p.expect(IDENT);
                if annotated && p.eat(COLON) {
                    expression(p);
                }
                param.complete(p, DOUBLE_STAR_PARAM);
                if p.at(EQ) {
                    p.error("var-keyword argument cannot have default value");
                    p.bump();
                    expression(p);
                }
            }
            IDENT => {
                order.bare_star = false;
                let param = p.start();
                p.bump();
                if annotated && p.eat(COLON) {
                    expression(p);
                }
                if p.eat(EQ) {
                    expression(p);
                    order.default |= !order.star;
                } else if order.default && !order.star {
                    p.error("parameter without a default follows parameter with a default");
                }
                param.complete(p, PARAM);
            }
            _ => {}
        }
        order.any = true;
        if p.position() == before {
            error_bump(p, "expected parameter", stop);
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    if order.bare_star {
        p.error("named arguments must follow bare *");
    }
}

/// `'[' TYPE_PARAM {',' TYPE_PARAM} [','] ']'`
pub(super) fn type_params(p: &mut Parser<'_>) {
    const STOP: TokenSet = TokenSet::new(&[COMMA, R_BRACK]).union(LINE_END);
    let m = p.start();
    p.bump();
    if p.at(R_BRACK) {
        p.error("type parameter list cannot be empty");
    }
    while !p.at(R_BRACK) && !p.at_set(LINE_END) {
        let param = p.start();
        let variadic = if p.at(STAR) || p.at(STAR_STAR) {
            let kind = if p.at(STAR) { "TypeVarTuple" } else { "ParamSpec" };
            p.bump();
            Some(kind)
        } else {
            None
        };
        if p.at(IDENT) {
            p.bump();
            if p.eat(COLON) {
                if let Some(kind) = variadic {
                    p.error(format!("cannot use bound with {kind}"));
                }
                expression(p);
            }
            if p.eat(EQ) {
                // Only the default of a type variable tuple may be unpacked.
                if variadic == Some("TypeVarTuple") {
                    exprs::star_expression(p);
                } else {
                    expression(p);
                }
            }
            param.complete(p, TYPE_PARAM);
        } else {
            param.abandon(p);
            error_bump(p, "expected type parameter", STOP);
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    p.expect(R_BRACK);
    m.complete(p, TYPE_PARAMS);
}
