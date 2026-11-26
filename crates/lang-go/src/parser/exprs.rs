//! Expressions.

use tx0_syntax::{CompletedMarker, Parser, SyntaxKind};

use super::{at_item_start, comma_list, enter, stmts, types};
use crate::kind::*;

/// Where an expression appears.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Restriction {
    None,
    /// In the header of `if`, `for` or `switch`, where `{` after a type name opens the
    /// block rather than a composite literal. Inside brackets the restriction is lifted.
    Header,
}

pub(super) fn expr_list(p: &mut Parser<'_>, r: Restriction) -> CompletedMarker {
    let m = p.start();
    expr(p, r);
    while p.eat(COMMA) {
        expr(p, r);
    }
    m.complete(p, EXPR_LIST)
}

pub(super) fn expr(p: &mut Parser<'_>, r: Restriction) -> Option<CompletedMarker> {
    binary(p, r, 1)
}

pub(super) fn at_expr_start(p: &Parser<'_>) -> bool {
    matches!(
        p.current(),
        IDENT
            | INT
            | FLOAT
            | IMAG
            | RUNE
            | STRING
            | L_PAREN
            | L_BRACK
            | FUNC_KW
            | MAP_KW
            | CHAN_KW
            | STRUCT_KW
            | INTERFACE_KW
            | PLUS
            | MINUS
            | BANG
            | CARET
            | STAR
            | AMP
            | ARROW
            | TILDE
    )
}

fn precedence(kind: SyntaxKind) -> u8 {
    match kind {
        PIPE_PIPE => 1,
        AMP_AMP => 2,
        EQ_EQ | BANG_EQ | LT | LT_EQ | GT | GT_EQ => 3,
        PLUS | MINUS | PIPE | CARET => 4,
        STAR | SLASH | PERCENT | SHL | SHR | AMP | AMP_CARET => 5,
        _ => 0,
    }
}

/// Binary operators of at least `min` precedence, all left-associative.
fn binary(p: &mut Parser<'_>, r: Restriction, min: u8) -> Option<CompletedMarker> {
    if !enter(p) {
        return None;
    }
    let mut lhs = unary(p, r);
    if let Some(mut done) = lhs {
        loop {
            let prec = precedence(p.current());
            if prec < min || prec == 0 {
                break;
            }
            let m = done.precede(p);
            p.bump();
            binary(p, r, prec + 1);
            done = m.complete(p, BINARY_EXPR);
        }
        lhs = Some(done);
    }
    p.leave();
    lhs
}

fn unary(p: &mut Parser<'_>, r: Restriction) -> Option<CompletedMarker> {
    if !matches!(p.current(), PLUS | MINUS | BANG | CARET | STAR | AMP | ARROW | TILDE) {
        return primary(p, r);
    }
    if !enter(p) {
        return None;
    }
    let m = p.start();
    let receive = p.at(ARROW);
    p.bump();
    let operand = unary(p, r);
    p.leave();
    // `<-chan T` is a receive-only channel type, not a receive from `chan T`.
    if receive && let Some(chan) = operand.filter(|operand| operand.kind() == CHAN_TYPE) {
        chan.dissolve(p);
        return Some(m.complete(p, CHAN_TYPE));
    }
    Some(m.complete(p, UNARY_EXPR))
}

fn primary(p: &mut Parser<'_>, r: Restriction) -> Option<CompletedMarker> {
    let mut done = operand(p)?;
    loop {
        done = match p.current() {
            DOT => {
                let m = done.precede(p);
                p.bump();
                if p.eat(L_PAREN) {
                    if !p.eat(TYPE_KW) {
                        types::type_(p);
                    }
                    p.expect(R_PAREN);
                    m.complete(p, TYPE_ASSERT_EXPR)
                } else {
                    p.expect(IDENT);
                    m.complete(p, SELECTOR_EXPR)
                }
            }
            L_BRACK => index(p, done),
            L_PAREN => {
                let m = done.precede(p);
                arguments(p);
                m.complete(p, CALL_EXPR)
            }
            L_BRACE if literal_type(done.kind(), r) => {
                let m = done.precede(p);
                literal_value(p);
                m.complete(p, COMPOSITE_LIT)
            }
            _ => return Some(done),
        };
    }
}

/// Whether an operand of this kind followed by `{` starts a composite literal.
fn literal_type(kind: SyntaxKind, r: Restriction) -> bool {
    match kind {
        ARRAY_TYPE | SLICE_TYPE | MAP_TYPE | STRUCT_TYPE => true,
        NAME | SELECTOR_EXPR | INDEX_EXPR => r == Restriction::None,
        _ => false,
    }
}

fn operand(p: &mut Parser<'_>) -> Option<CompletedMarker> {
    // The lexer has reported invalid characters already; skip them quietly.
    while p.at(SyntaxKind::UNKNOWN) {
        let error = p.start();
        p.bump();
        error.complete(p, SyntaxKind::ERROR);
    }
    let kind = match p.current() {
        _ if at_item_start(p) => {
            p.error("expected expression");
            return None;
        }
        INT | FLOAT | IMAG | RUNE | STRING => LITERAL,
        IDENT => NAME,
        L_PAREN => {
            let m = p.start();
            p.bump();
            expr(p, Restriction::None);
            p.expect(R_PAREN);
            return Some(m.complete(p, PAREN_EXPR));
        }
        FUNC_KW => {
            let m = p.start();
            p.bump();
            types::signature(p);
            if p.at(L_BRACE) {
                stmts::block(p);
                return Some(m.complete(p, FUNC_LIT));
            }
            return Some(m.complete(p, FUNC_TYPE));
        }
        L_BRACK | MAP_KW | CHAN_KW | STRUCT_KW | INTERFACE_KW => return types::type_(p),
        _ => {
            p.error("expected expression");
            return None;
        }
    };
    let m = p.start();
    p.bump();
    Some(m.complete(p, kind))
}

/// `a[i]`, `a[i:j]`, `a[i:j:k]` or `f[T1, T2]`, after `a`.
fn index(p: &mut Parser<'_>, operand: CompletedMarker) -> CompletedMarker {
    let m = operand.precede(p);
    p.bump();
    if !p.at(COLON) {
        expr(p, Restriction::None);
    }
    let kind = if p.at(COLON) {
        // In a[i:j:k], the indices after the first colon are required.
        let mut missing = false;
        for colon in 0..2 {
            if !p.eat(COLON) {
                break;
            }
            if p.at(COLON) || p.at(R_BRACK) {
                missing |= colon == 1 || p.at(COLON);
            } else {
                expr(p, Restriction::None);
            }
        }
        if missing {
            p.error("a slice with three indices needs the second and third");
        }
        SLICE_EXPR
    } else {
        while p.eat(COMMA) && !p.at(R_BRACK) {
            expr(p, Restriction::None);
        }
        INDEX_EXPR
    };
    p.expect(R_BRACK);
    m.complete(p, kind)
}

fn arguments(p: &mut Parser<'_>) {
    let m = p.start();
    comma_list(p, L_PAREN, R_PAREN, |p| {
        expr(p, Restriction::None);
        p.eat(ELLIPSIS);
    });
    m.complete(p, ARG_LIST);
}

/// `'{' [Element {',' Element} [',']] '}'`, where an element is a value or `key: value`
/// and a value may itself be a literal value with its type left out.
fn literal_value(p: &mut Parser<'_>) -> Option<CompletedMarker> {
    if !enter(p) {
        return None;
    }
    let m = p.start();
    comma_list(p, L_BRACE, R_BRACE, |p| {
        if let Some(key) = element(p)
            && p.at(COLON)
        {
            let keyed = key.precede(p);
            p.bump();
            element(p);
            keyed.complete(p, KEYED_ELEMENT);
        }
    });
    p.leave();
    Some(m.complete(p, LITERAL_VALUE))
}

fn element(p: &mut Parser<'_>) -> Option<CompletedMarker> {
    if p.at(L_BRACE) { literal_value(p) } else { expr(p, Restriction::None) }
}
