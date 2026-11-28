//! Patterns, after `is`, `case` and in the arms of switch expressions.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::exprs::{self, BIT_OR, SHIFT};
use super::lookahead::{EXPR_START, Mode};
use super::{Done, P, types};
use crate::kind::contextual::{
    AND, ASCENDING, BY, DESCENDING, EQUALS, FROM, GROUP, INTO, JOIN, LET, NAMEOF, NOT, ON, OR, ORDERBY,
    SELECT, UNDERSCORE, VAR, WHEN, WHERE,
};
use crate::kind::*;

/// Tokens that end a pattern, beside the contextual keywords `and`, `or` and `when`.
const PATTERN_END: TokenSet = TokenSet::new(&[
    R_PAREN,
    R_BRACK,
    R_BRACE,
    COMMA,
    SEMICOLON,
    COLON,
    FAT_ARROW,
    AMP2,
    PIPE2,
    QUESTION,
    QUESTION2,
    EQ2,
    NEQ,
    AMP,
    PIPE,
    CARET,
    INTERP_CLOSE,
    SyntaxKind::EOF,
]);

/// A pattern: `or` over `and` over `not` over primary patterns.
pub(super) fn pattern(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let saved = std::mem::replace(&mut p.no_lambda, true);
    let done = or_pattern(p);
    p.no_lambda = saved;
    p.leave();
    done
}

fn or_pattern(p: &mut P<'_, '_>) -> Option<Done> {
    let mut lhs = and_pattern(p)?;
    while p.at_contextual(OR) && pattern_follows(p, 1) {
        let m = lhs.precede(p);
        p.bump();
        and_pattern(p);
        lhs = m.complete(p, BINARY_PATTERN);
    }
    Some(lhs)
}

fn and_pattern(p: &mut P<'_, '_>) -> Option<Done> {
    let mut lhs = not_pattern(p)?;
    while p.at_contextual(AND) && pattern_follows(p, 1) {
        let m = lhs.precede(p);
        p.bump();
        not_pattern(p);
        lhs = m.complete(p, BINARY_PATTERN);
    }
    Some(lhs)
}

fn not_pattern(p: &mut P<'_, '_>) -> Option<Done> {
    if p.at_contextual(NOT) && pattern_follows(p, 1) {
        if !p.enter() {
            return None;
        }
        let m = p.start();
        p.bump();
        not_pattern(p);
        p.leave();
        return Some(m.complete(p, NOT_PATTERN));
    }
    primary(p)
}

/// Whether the token `n` places ahead can start a pattern.
fn pattern_follows(p: &P<'_, '_>, n: usize) -> bool {
    let kind = p.nth(n);
    (EXPR_START.contains(kind) && kind != STATIC_KW) || matches!(kind, L_BRACE | LT | LT_EQ | GT)
}

/// Whether the identifier at `index` is a designation, the name a pattern declares, rather
/// than `and`, `or` or `when` before more of a pattern or a condition.
fn designation_at(p: &P<'_, '_>, index: usize) -> bool {
    p.kind_at(index) == IDENT
        && (!matches!(
            p.contextual_at(index),
            AND | OR
                | WHEN
                | SELECT
                | WHERE
                | ORDERBY
                | GROUP
                | JOIN
                | LET
                | FROM
                | INTO
                | ON
                | EQUALS
                | BY
                | ASCENDING
                | DESCENDING
        ) || {
            let next = p.kind_at(index + 1);
            !(EXPR_START.contains(next) || matches!(next, L_BRACE | LT | LT_EQ | GT))
        })
}

/// Whether a pattern ends at the token at `index`.
fn ends_at(p: &P<'_, '_>, index: usize) -> bool {
    PATTERN_END.contains(p.kind_at(index))
        || (p.kind_at(index) == IDENT && matches!(p.contextual_at(index), AND | OR | WHEN))
}

fn primary(p: &mut P<'_, '_>) -> Option<Done> {
    let done = match p.current() {
        L_PAREN if p.at_cast() || tuple_typed(p) => return typed(p),
        L_PAREN if parenthesized(p) => {
            let m = p.start();
            p.bump();
            pattern(p);
            p.expect(R_PAREN);
            m.complete(p, PAREN_PATTERN)
        }
        L_PAREN | L_BRACE => {
            let m = p.start();
            recursive_rest(p);
            m.complete(p, RECURSIVE_PATTERN)
        }
        L_BRACK => {
            let m = p.start();
            let saved = std::mem::replace(&mut p.no_lambda, false);
            p.comma_list(L_BRACK, R_BRACK, true, |p| {
                if p.at(DOT2) {
                    slice(p);
                    true
                } else {
                    pattern(p).is_some()
                }
            });
            p.no_lambda = saved;
            if designation_at(p, p.pos()) {
                p.bump_node(NAME);
            }
            m.complete(p, LIST_PATTERN)
        }
        DOT2 => slice(p),
        LT | LT_EQ | GT => {
            let m = p.start();
            let len = if p.at(GT) && p.nth_at(1, EQ) && p.joined(1) { 2 } else { 1 };
            p.bump_n(len);
            exprs::expr_bp(p, SHIFT);
            m.complete(p, RELATIONAL_PATTERN)
        }
        IDENT if p.at_contextual(VAR) && (p.nth_at(1, L_PAREN) || designation_at(p, p.pos() + 1)) => {
            let m = p.start();
            p.bump();
            exprs::designation(p);
            m.complete(p, VAR_PATTERN)
        }
        IDENT if p.at_contextual(UNDERSCORE) && ends_at(p, p.pos() + 1) => p.bump_node(DISCARD_PATTERN),
        _ => return typed(p),
    };
    Some(done)
}

/// Whether a tuple type with a designation starts at the current `(`, as in
/// `(int, string)[] pairs`.
fn tuple_typed(p: &P<'_, '_>) -> bool {
    p.scan_type(p.pos(), Mode::Pattern).is_some_and(|ty| designation_at(p, ty.end))
}

/// Whether the `(` at the current token encloses a single pattern rather than the
/// positional part of a recursive pattern.
fn parenthesized(p: &P<'_, '_>) -> bool {
    let open = p.pos();
    let Some(close) = p.closer(open) else { return false };
    if close == open + 1 {
        return false;
    }
    if p.kind_at(open + 1) == IDENT && p.kind_at(open + 2) == COLON {
        return false;
    }
    let mut i = open + 1;
    while i < close {
        match p.kind_at(i) {
            COMMA => return false,
            L_PAREN | L_BRACK | L_BRACE => i = p.closer(i).unwrap_or(close),
            _ => {}
        }
        i += 1;
    }
    !matches!(p.kind_at(close + 1), L_BRACE) && !designation_at(p, close + 1)
}

/// A pattern that starts with a type, or a constant.
fn typed(p: &mut P<'_, '_>) -> Option<Done> {
    let named_constant = p.at_contextual(NAMEOF) && p.nth_at(1, L_PAREN);
    if !named_constant && let Some(ty) = p.scan_type(p.pos(), Mode::Pattern) {
        let next = p.kind_at(ty.end);
        let kind = if next == IDENT && designation_at(p, ty.end) {
            Some(DECLARATION_PATTERN)
        } else if next == L_PAREN || next == L_BRACE {
            Some(RECURSIVE_PATTERN)
        } else if !ty.simple && ends_at(p, ty.end) {
            Some(TYPE_PATTERN)
        } else {
            None
        };
        if let Some(kind) = kind {
            let m = p.start();
            types::ty(p, Mode::Pattern);
            if kind == DECLARATION_PATTERN {
                exprs::designation(p);
            } else if kind == RECURSIVE_PATTERN {
                recursive_rest(p);
            }
            return Some(m.complete(p, kind));
        }
    }
    let m = p.start();
    if exprs::expr_bp(p, BIT_OR).is_none() {
        m.abandon(p);
        return None;
    }
    Some(m.complete(p, CONSTANT_PATTERN))
}

/// The positional and property parts of a recursive pattern and its designation.
fn recursive_rest(p: &mut P<'_, '_>) {
    let saved = std::mem::replace(&mut p.no_lambda, false);
    if p.at(L_PAREN) {
        let m = p.start();
        p.comma_list(L_PAREN, R_PAREN, false, subpattern);
        m.complete(p, POSITIONAL_CLAUSE);
    }
    if p.at(L_BRACE) {
        let m = p.start();
        p.comma_list(L_BRACE, R_BRACE, true, subpattern);
        m.complete(p, PROPERTY_CLAUSE);
    }
    p.no_lambda = saved;
    if designation_at(p, p.pos()) {
        p.bump_node(NAME);
    }
}

/// `((NAME_REF | MEMBER_ACCESS) ':')? Pattern`.
fn subpattern(p: &mut P<'_, '_>) -> bool {
    let before = p.pos();
    let m = p.start();
    if named_subpattern(p) {
        let mut name = exprs::name_ref(p);
        while p.at(DOT) {
            let access = name.precede(p);
            p.bump();
            p.expect(IDENT);
            name = access.complete(p, MEMBER_ACCESS);
        }
        p.expect(COLON);
    }
    pattern(p);
    if p.pos() == before {
        m.abandon(p);
        return false;
    }
    m.complete(p, SUBPATTERN);
    true
}

/// Whether the current tokens are `a:` or `a.b.c:` before a subpattern.
fn named_subpattern(p: &P<'_, '_>) -> bool {
    let mut i = p.pos();
    loop {
        if p.kind_at(i) != IDENT {
            return false;
        }
        match p.kind_at(i + 1) {
            COLON => return true,
            DOT => i += 2,
            _ => return false,
        }
    }
}

/// `'..' Pattern?`.
fn slice(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    if !ends_at(p, p.pos()) {
        pattern(p);
    }
    m.complete(p, SLICE_PATTERN)
}
