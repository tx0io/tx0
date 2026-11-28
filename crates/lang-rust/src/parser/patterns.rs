//! Patterns.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::paths::{self, Mode};
use super::{Done, P, attrs, exprs, items};
use crate::kind::*;

/// Tokens that can start a pattern.
pub(super) const PATTERN_START: TokenSet = paths::SEGMENT.union(LITERALS).union(TokenSet::new(&[
    UNDERSCORE, DOT2, DOT2_EQ, AMP, AMP2, L_PAREN, L_BRACK, MINUS, REF_KW, MUT_KW, COLON2, LT, CONST_KW, PIPE,
]));

/// A pattern, with alternatives: `A | B`, and a leading `|`.
pub(super) fn pattern(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    let leading = p.eat(PIPE);
    single(p);
    let mut alternatives = leading;
    while p.at(PIPE) {
        p.bump();
        single(p);
        alternatives = true;
    }
    if alternatives {
        m.complete(p, OR_PAT);
    } else {
        m.abandon(p);
    }
    p.leave();
}

/// A pattern without alternatives at the top, as for closure parameters.
pub(super) fn pattern_single(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    single(p);
    p.leave();
}

fn single(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let start = p.pos();
    let done = atom(p);
    // Range patterns: `1..=9`, `'a'..='z'`, `0..`, `A::MIN..0`.
    if let Some(done) = done
        && p.at_set(TokenSet::new(&[DOT2, DOT2_EQ, DOT3]))
        && matches!(done.kind(), LITERAL_PAT | PATH_PAT | IDENT_PAT)
        && p.pos() > start
    {
        let m = done.precede(p);
        p.bump();
        if at_range_end(p) {
            range_end(p);
        }
        m.complete(p, RANGE_PAT);
    }
    p.leave();
}

fn at_range_end(p: &P<'_, '_>) -> bool {
    p.at_set(LITERALS) || p.at(MINUS) || (paths::at_path_start(p) && !p.at(LT))
}

fn range_end(p: &mut P<'_, '_>) {
    if p.at_set(LITERALS) || p.at(MINUS) {
        let m = p.start();
        exprs::literal_or_negated(p);
        m.complete(p, LITERAL_PAT);
    } else {
        let m = p.start();
        paths::path(p, Mode::Expr);
        m.complete(p, PATH_PAT);
    }
}

fn atom(p: &mut P<'_, '_>) -> Option<Done> {
    let m = p.start();
    let kind = match p.current() {
        UNDERSCORE => {
            p.bump();
            WILDCARD_PAT
        }
        DOT2 => {
            p.bump();
            if at_range_end(p) {
                range_end(p);
                RANGE_PAT
            } else {
                REST_PAT
            }
        }
        DOT2_EQ | DOT3 => {
            p.bump();
            range_end(p);
            RANGE_PAT
        }
        AMP | AMP2 => {
            p.bump();
            p.eat(MUT_KW);
            pattern_single(p);
            REF_PAT
        }
        L_PAREN => paren_or_tuple(p),
        L_BRACK => {
            p.comma_list(L_BRACK, R_BRACK, |p| {
                pattern(p);
                true
            });
            SLICE_PAT
        }
        MINUS | INT | FLOAT | CHAR | BYTE | STRING | RAW_STRING | BYTE_STRING | RAW_BYTE_STRING
        | C_STRING | RAW_C_STRING | TRUE_KW | FALSE_KW => {
            exprs::literal_or_negated(p);
            LITERAL_PAT
        }
        REF_KW | MUT_KW => {
            p.eat(REF_KW);
            p.eat(MUT_KW);
            items::name(p);
            if p.eat(AT) {
                pattern_single(p);
            }
            IDENT_PAT
        }
        CONST_KW if p.nth_at(1, L_BRACE) => {
            p.bump();
            exprs::block(p);
            CONST_BLOCK_PAT
        }
        IDENT if p.at_word(b"box") && p.nth_at_set(1, PATTERN_START) && !p.nth_at(1, PIPE) => {
            p.bump();
            pattern_single(p);
            BOX_PAT
        }
        IDENT | SELF_KW if !matches!(p.nth(1), COLON2 | L_PAREN | L_BRACE | BANG) => {
            items::name(p);
            if p.eat(AT) {
                pattern_single(p);
            }
            IDENT_PAT
        }
        _ if paths::at_path_start(p) => path_pattern(p),
        _ => {
            m.abandon(p);
            p.error("pattern expected");
            return None;
        }
    };
    Some(m.complete(p, kind))
}

fn paren_or_tuple(p: &mut P<'_, '_>) -> SyntaxKind {
    p.bump();
    let mut count = 0;
    let mut trailing = false;
    let mut rest = false;
    while !p.at(R_PAREN) && !p.at_list_stop() {
        rest |= p.at(DOT2);
        pattern(p);
        count += 1;
        trailing = p.eat(COMMA);
        if !trailing {
            break;
        }
    }
    p.expect(R_PAREN);
    if count == 1 && !trailing && !rest { PAREN_PAT } else { TUPLE_PAT }
}

/// A pattern that starts with a path: a constant, a tuple struct, a record or a macro.
fn path_pattern(p: &mut P<'_, '_>) -> SyntaxKind {
    let single = p.at(IDENT) && p.nth_at(1, BANG);
    let name = if single { Some(p.current_text()) } else { None };
    let path = paths::path(p, Mode::Expr);
    match p.current() {
        L_PAREN => {
            p.comma_list(L_PAREN, R_PAREN, |p| {
                pattern(p);
                true
            });
            TUPLE_STRUCT_PAT
        }
        L_BRACE => {
            record_fields(p);
            RECORD_PAT
        }
        BANG => {
            let call = path.precede(p);
            attrs::macro_call_rest(p, call, name);
            MACRO_PAT
        }
        _ => PATH_PAT,
    }
}

/// `{ a, b: B, ref c, .. }`.
fn record_fields(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(L_BRACE, R_BRACE, |p| {
        let f = p.start();
        attrs::outer_attrs(p);
        if p.at(DOT2) {
            p.bump_node(REST_PAT);
        } else if (p.at(IDENT) || p.at(INT)) && p.nth_at(1, COLON) {
            let n = p.start();
            p.bump();
            n.complete(p, NAME);
            p.bump();
            pattern(p);
        } else {
            // Shorthand: `a`, `ref mut a`, `box a`.
            let b = p.start();
            if p.at_word(b"box") && p.nth_at_set(1, TokenSet::new(&[IDENT, REF_KW, MUT_KW])) {
                p.bump();
            }
            p.eat(REF_KW);
            p.eat(MUT_KW);
            items::name(p);
            b.complete(p, IDENT_PAT);
        }
        f.complete(p, RECORD_PAT_FIELD);
        true
    });
    m.complete(p, RECORD_PAT_FIELD_LIST);
}
