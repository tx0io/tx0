//! Patterns of `case` clauses.

use tx0_syntax::{CompletedMarker, Parser, SyntaxKind, TokenSet};

use super::exprs::strings;
use super::{LINE_END, at_word, enter, error_bump};
use crate::kind::*;

const STOP: TokenSet = TokenSet::new(&[COMMA, R_PAREN, R_BRACK, R_BRACE, COLON]).union(LINE_END);

/// The patterns after `case`: one pattern, or several separated by commas, which form a
/// sequence pattern without brackets.
pub(super) fn patterns(p: &mut Parser<'_>) {
    let Some(first) = maybe_star(p) else { return };
    if p.at(COMMA) {
        let m = first.precede(p);
        while p.eat(COMMA) && !p.at(COLON) && !p.at(IF_KW) && !p.at_set(LINE_END) {
            maybe_star(p);
        }
        m.complete(p, SEQUENCE_PATTERN);
    } else if first.kind() == STAR_PATTERN {
        p.error("a star pattern needs a sequence around it");
    }
}

/// A pattern, or a star pattern where a sequence allows one.
fn maybe_star(p: &mut Parser<'_>) -> Option<CompletedMarker> {
    if !p.at(STAR) {
        return pattern(p);
    }
    let m = p.start();
    p.bump();
    p.expect(IDENT);
    Some(m.complete(p, STAR_PATTERN))
}

/// `or_pattern ['as' IDENT]`
fn pattern(p: &mut Parser<'_>) -> Option<CompletedMarker> {
    if !enter(p) {
        return None;
    }
    let mut done = or_pattern(p);
    if let Some(alternatives) = done
        && p.at(AS_KW)
    {
        let m = alternatives.precede(p);
        p.bump();
        capture_target(p);
        done = Some(m.complete(p, AS_PATTERN));
    }
    p.leave();
    done
}

/// The name a pattern binds after `as` or `**`. It cannot be `_` or an attribute.
fn capture_target(p: &mut Parser<'_>) {
    if at_word(p, b"_") {
        p.error("cannot use '_' as a target");
    }
    if p.expect(IDENT) && p.at(DOT) {
        p.error("cannot use attribute as pattern target");
    }
}

fn or_pattern(p: &mut Parser<'_>) -> Option<CompletedMarker> {
    let first = closed_pattern(p)?;
    if !p.at(PIPE) {
        return Some(first);
    }
    let m = first.precede(p);
    while p.eat(PIPE) {
        closed_pattern(p);
    }
    Some(m.complete(p, OR_PATTERN))
}

fn closed_pattern(p: &mut Parser<'_>) -> Option<CompletedMarker> {
    match p.current() {
        MINUS | INT | FLOAT | IMAG => Some(number(p)),
        STRING | FSTRING_START | TSTRING_START => {
            let m = p.start();
            strings(p);
            Some(m.complete(p, LITERAL_PATTERN))
        }
        NONE_KW | TRUE_KW | FALSE_KW => {
            let m = p.start();
            p.bump();
            Some(m.complete(p, LITERAL_PATTERN))
        }
        IDENT => Some(name_pattern(p)),
        L_PAREN => Some(group_or_sequence(p)),
        L_BRACK => {
            let m = p.start();
            p.bump();
            elements(p, R_BRACK);
            p.expect(R_BRACK);
            Some(m.complete(p, SEQUENCE_PATTERN))
        }
        L_BRACE => Some(mapping(p)),
        _ => {
            error_bump(p, "expected pattern", STOP);
            None
        }
    }
}

/// `['-'] NUMBER [('+' | '-') NUMBER]`, where a second number makes a complex literal:
/// a real part, then an imaginary one.
fn number(p: &mut Parser<'_>) -> CompletedMarker {
    let m = p.start();
    p.eat(MINUS);
    let real = p.at(INT) || p.at(FLOAT);
    if !(real || p.eat(IMAG)) {
        p.error("expected number");
    } else if real {
        p.bump();
    }
    if p.at(PLUS) || p.at(MINUS) {
        p.bump();
        if !real {
            p.error("real number required in complex literal");
        }
        if p.at(IMAG) {
            p.bump();
        } else {
            p.error("imaginary number required in complex literal");
            if p.at(INT) || p.at(FLOAT) {
                p.bump();
            }
        }
    }
    m.complete(p, LITERAL_PATTERN)
}

/// A capture, the wildcard `_`, a value such as `Color.RED`, or a class pattern.
fn name_pattern(p: &mut Parser<'_>) -> CompletedMarker {
    let m = p.start();
    if !p.nth_at(1, DOT) && !p.nth_at(1, L_PAREN) {
        let kind = if at_word(p, b"_") { WILDCARD_PATTERN } else { CAPTURE_PATTERN };
        p.bump();
        return m.complete(p, kind);
    }
    if at_word(p, b"_") {
        p.error("the wildcard `_` cannot be used as a name");
    }
    let name = p.start();
    p.bump();
    while p.at(DOT) {
        p.bump();
        p.expect(IDENT);
    }
    if !p.at(L_PAREN) {
        name.abandon(p);
        return m.complete(p, VALUE_PATTERN);
    }
    name.complete(p, DOTTED_NAME);
    class_arguments(p);
    m.complete(p, CLASS_PATTERN)
}

/// `'(' {Pattern ','} {KEYWORD_PATTERN ','} ')'`
fn class_arguments(p: &mut Parser<'_>) {
    p.bump();
    let mut keyword = false;
    while !p.at(R_PAREN) && !p.at_set(LINE_END) {
        let before = p.position();
        if p.at(IDENT) && p.nth_at(1, EQ) {
            keyword = true;
            let m = p.start();
            p.bump();
            p.bump();
            pattern(p);
            m.complete(p, KEYWORD_PATTERN);
        } else {
            if keyword {
                p.error("positional patterns follow keyword patterns");
            }
            pattern(p);
        }
        if p.position() == before {
            error_bump(p, "expected pattern", STOP);
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    p.expect(R_PAREN);
}

/// `'(' ')'`, `'(' Pattern ')'`, or a sequence `'(' Pattern ',' ... ')'`.
fn group_or_sequence(p: &mut Parser<'_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    if p.eat(R_PAREN) {
        return m.complete(p, SEQUENCE_PATTERN);
    }
    let first = maybe_star(p);
    let kind = if p.at(COMMA) {
        p.bump();
        elements(p, R_PAREN);
        SEQUENCE_PATTERN
    } else {
        if first.is_some_and(|first| first.kind() == STAR_PATTERN) {
            p.error("a star pattern needs a sequence around it");
        }
        GROUP_PATTERN
    };
    p.expect(R_PAREN);
    m.complete(p, kind)
}

/// Patterns and star patterns separated by commas, up to `end`.
fn elements(p: &mut Parser<'_>, end: SyntaxKind) {
    while !p.at(end) && !p.at_set(LINE_END) {
        let before = p.position();
        maybe_star(p);
        if p.position() == before {
            error_bump(p, "expected pattern", STOP);
        }
        if !p.eat(COMMA) {
            break;
        }
    }
}

/// `'{' {MAPPING_ITEM ','} [DOUBLE_STAR_PATTERN [',']] '}'`. Keys are literals or values.
fn mapping(p: &mut Parser<'_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    let mut rest = false;
    while !p.at(R_BRACE) && !p.at_set(LINE_END) {
        let before = p.position();
        if rest {
            p.error("the double star pattern must come last");
        }
        if p.at(STAR_STAR) {
            rest = true;
            let item = p.start();
            p.bump();
            capture_target(p);
            item.complete(p, DOUBLE_STAR_PATTERN);
        } else if let Some(key) = closed_pattern(p) {
            if !matches!(key.kind(), LITERAL_PATTERN | VALUE_PATTERN) {
                p.error("mapping pattern keys must be literals or attribute lookups");
            }
            let item = key.precede(p);
            if p.expect(COLON) {
                pattern(p);
            }
            item.complete(p, MAPPING_ITEM);
        }
        if p.position() == before {
            error_bump(p, "expected mapping item", STOP);
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    p.expect(R_BRACE);
    m.complete(p, MAPPING_PATTERN)
}
