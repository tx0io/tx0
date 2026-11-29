//! The CSS grammar: the consumption algorithms of CSS Syntax Level 3, with the nesting of
//! CSS Nesting, SCSS and Less.
//!
//! An item in a stylesheet or block is a rule, an at-rule or a declaration. Which one is
//! decided by looking ahead to the first `{`, `;` or `}` outside brackets: a `{` starts the
//! block of a rule, unless it follows the colon of a property directly, as in SCSS nested
//! properties; otherwise the item is a declaration if it has a colon, and in SCSS and Less
//! a mixin call if it has none. The look ahead stops where the item ends, so every token is
//! looked at a bounded number of times.
//!
//! Recovery: an item the grammar cannot place goes into an ERROR node up to the next `;`
//! or the end of the block, a stray `}` at the top level is an ERROR node of its own, and
//! nesting deeper than [`MAX_DEPTH`] becomes one ERROR node over balanced brackets.

use tx0_syntax::{Parser, SyntaxKind, TokenSet};

use crate::Dialect;
use crate::kind::*;

/// Nesting limit for blocks, brackets and functions.
const MAX_DEPTH: u32 = 1024;

pub(crate) fn stylesheet(p: &mut Parser<'_>, dialect: Dialect) {
    while !p.at_eof() {
        if p.at(R_BRACE) {
            p.error("unexpected `}`");
            let error = p.start();
            p.bump();
            error.complete(p, SyntaxKind::ERROR);
            continue;
        }
        if p.at(CDO) || p.at(CDC) {
            p.bump();
            continue;
        }
        item(p, dialect, true);
    }
}

/// What an item turns out to be, from looking ahead.
enum Shape {
    Rule,
    Declaration,
    /// No colon before the end: a mixin call in SCSS and Less, an error in CSS.
    Bare,
}

/// Looks ahead to the end of the item that starts at the current token.
fn shape(p: &Parser<'_>) -> Shape {
    let mut depth = 0u32;
    let mut colon: Option<usize> = None;
    let mut i = 0;
    loop {
        // Input such as `a ) a ) ...` makes each item end early and the next look ahead
        // to the same far end again; the look-ahead counts against the budget of work of
        // the file, which skips it rather than take the square of its length.
        tx0_budget::check();
        match p.nth(i) {
            SyntaxKind::EOF => break,
            L_BRACE if depth == 0 => {
                // `font: {` is a property with nested declarations in SCSS; a custom
                // property may hold a block too.
                return if colon.is_some_and(|c| c + 1 == i) { Shape::Declaration } else { Shape::Rule };
            }
            L_PAREN | L_BRACK | L_BRACE | INTERP_START => depth += 1,
            R_PAREN | R_BRACK => depth = depth.saturating_sub(1),
            R_BRACE | SEMICOLON if depth == 0 => break,
            R_BRACE => depth -= 1,
            COLON if depth == 0 && colon.is_none() => colon = Some(i),
            _ => {}
        }
        i += 1;
    }
    if colon.is_some() { Shape::Declaration } else { Shape::Bare }
}

/// One item of a stylesheet or block.
fn item(p: &mut Parser<'_>, dialect: Dialect, top: bool) {
    let before = p.position();
    match p.current() {
        SEMICOLON => p.bump(),
        AT_KEYWORD if dialect == Dialect::LESS && p.nth_at(1, COLON) => declaration(p, dialect),
        AT_KEYWORD => at_rule(p, dialect),
        _ => match shape(p) {
            Shape::Rule => rule(p, dialect),
            Shape::Declaration => {
                if top && dialect == Dialect::CSS {
                    p.error("a declaration outside of a block");
                }
                declaration(p, dialect);
            }
            Shape::Bare if dialect != Dialect::CSS => {
                let call = p.start();
                values(p, dialect, END_OF_ITEM);
                call.complete(p, MIXIN_CALL);
            }
            Shape::Bare => {
                p.error("expected a declaration or a rule");
                let error = p.start();
                values(p, dialect, END_OF_ITEM);
                error.complete(p, SyntaxKind::ERROR);
            }
        },
    }
    if p.position() == before && !p.at_eof() && !p.at(R_BRACE) {
        p.error("unexpected token");
        let error = p.start();
        p.bump();
        error.complete(p, SyntaxKind::ERROR);
    }
}

/// Tokens that end an item.
const END_OF_ITEM: TokenSet = TokenSet::new(&[SEMICOLON, R_BRACE]);

fn rule(p: &mut Parser<'_>, dialect: Dialect) {
    let rule = p.start();
    selector_list(p, dialect, R_PAREN);
    if p.at(L_BRACE) {
        block(p, dialect);
    } else {
        p.error("expected `{`");
    }
    rule.complete(p, RULE);
}

/// Selectors separated by commas, up to a `{`, or up to `close` inside a pseudo-class.
fn selector_list(p: &mut Parser<'_>, dialect: Dialect, close: SyntaxKind) {
    let list = p.start();
    loop {
        let selector = p.start();
        let before = p.position();
        while !p.at_eof() && !p.at_set(TokenSet::new(&[COMMA, L_BRACE, SEMICOLON, R_BRACE])) && !p.at(close) {
            selector_part(p, dialect);
        }
        if p.position() == before {
            selector.abandon(p);
        } else {
            selector.complete(p, SELECTOR);
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    list.complete(p, SELECTOR_LIST);
}

/// Pseudo-classes and pseudo-elements whose arguments are selectors.
const SELECTOR_ARGUMENTS: &[&[u8]] = &[
    b"not",
    b"is",
    b"where",
    b"has",
    b"matches",
    b"any",
    b"-webkit-any",
    b"-moz-any",
    b"host",
    b"host-context",
    b"slotted",
    b"global",
    b"local",
    b"deep",
    b"current",
    b"past",
    b"future",
];

fn selector_part(p: &mut Parser<'_>, dialect: Dialect) {
    match p.current() {
        L_BRACK => {
            let attribute = p.start();
            balanced(p, dialect);
            attribute.complete(p, ATTRIBUTE_SELECTOR);
        }
        COLON => {
            let pseudo = p.start();
            p.bump();
            p.eat(COLON);
            let name = if p.at(IDENT) { p.current_text().to_ascii_lowercase() } else { Vec::new() };
            if p.at(INTERP_START) {
                interpolation(p, dialect);
            } else {
                p.eat(IDENT);
            }
            if p.at(L_PAREN) {
                let args = p.start();
                if enter(p) {
                    p.bump();
                    if SELECTOR_ARGUMENTS.contains(&name.as_slice()) {
                        selector_list(p, dialect, R_PAREN);
                    } else {
                        values(p, dialect, TokenSet::new(&[R_PAREN, R_BRACE, SEMICOLON]));
                    }
                    p.expect(R_PAREN);
                    p.leave();
                }
                args.complete(p, PSEUDO_ARGS);
            }
            pseudo.complete(p, PSEUDO);
        }
        INTERP_START => interpolation(p, dialect),
        L_PAREN => {
            let parens = p.start();
            arguments(p, dialect);
            parens.complete(p, PARENS);
        }
        _ => p.bump(),
    }
}

fn block(p: &mut Parser<'_>, dialect: Dialect) {
    let block = p.start();
    if !enter(p) {
        block.complete(p, BLOCK);
        return;
    }
    p.bump();
    while !p.at_eof() && !p.at(R_BRACE) {
        item(p, dialect, false);
    }
    p.expect(R_BRACE);
    p.leave();
    block.complete(p, BLOCK);
}

fn declaration(p: &mut Parser<'_>, dialect: Dialect) {
    let declaration = p.start();
    let property = p.start();
    while !p.at_eof() && !p.at(COLON) && !p.at_set(END_OF_ITEM) {
        if p.at(INTERP_START) {
            interpolation(p, dialect);
        } else {
            p.bump();
        }
    }
    property.complete(p, PROPERTY);
    p.expect(COLON);
    let value = p.start();
    values(p, dialect, END_OF_ITEM);
    if p.at(L_BRACE) {
        block(p, dialect);
    }
    value.complete(p, VALUE);
    declaration.complete(p, DECLARATION);
}

fn at_rule(p: &mut Parser<'_>, dialect: Dialect) {
    let rule = p.start();
    p.bump();
    if !p.at_set(TokenSet::new(&[L_BRACE, SEMICOLON, R_BRACE])) && !p.at_eof() {
        let prelude = p.start();
        values(p, dialect, TokenSet::new(&[L_BRACE, SEMICOLON, R_BRACE]));
        prelude.complete(p, PRELUDE);
    }
    if p.at(L_BRACE) {
        block(p, dialect);
    }
    rule.complete(p, AT_RULE);
}

/// Component values up to a token in `stop` outside brackets, or a `{` that starts a
/// block.
fn values(p: &mut Parser<'_>, dialect: Dialect, stop: TokenSet) {
    while !p.at_eof() && !p.at_set(stop) && !p.at(L_BRACE) {
        value(p, dialect);
    }
}

fn value(p: &mut Parser<'_>, dialect: Dialect) {
    match p.current() {
        IDENT if p.nth_at(1, L_PAREN) && glued(p, 1) => {
            let function = p.start();
            p.bump();
            arguments(p, dialect);
            function.complete(p, FUNCTION);
        }
        L_PAREN => {
            let parens = p.start();
            arguments(p, dialect);
            parens.complete(p, PARENS);
        }
        L_BRACK => {
            let brackets = p.start();
            balanced(p, dialect);
            brackets.complete(p, BRACKETS);
        }
        INTERP_START => interpolation(p, dialect),
        BANG if p.nth_at(1, IDENT) => {
            let important = p.nth_text(1).eq_ignore_ascii_case(b"important");
            let flag = p.start();
            p.bump();
            p.bump();
            flag.complete(p, if important { IMPORTANT } else { FLAG });
        }
        R_PAREN | R_BRACK => {
            p.error("unexpected closing bracket");
            let error = p.start();
            p.bump();
            error.complete(p, SyntaxKind::ERROR);
        }
        _ => p.bump(),
    }
}

/// Whether the token `n` ahead follows the one before it without trivia.
fn glued(p: &Parser<'_>, n: usize) -> bool {
    p.nth_text(n).as_ptr() == p.nth_text(n - 1).as_ptr().wrapping_add(p.nth_text(n - 1).len())
}

/// `(` values `)`, where values may also be separated by `;` and hold blocks.
fn arguments(p: &mut Parser<'_>, dialect: Dialect) {
    if !enter(p) {
        return;
    }
    p.bump();
    while !p.at_eof() && !p.at(R_PAREN) && !p.at(R_BRACE) {
        if p.at(L_BRACE) {
            block(p, dialect);
        } else if p.at(SEMICOLON) {
            p.bump();
        } else {
            value(p, dialect);
        }
    }
    p.expect(R_PAREN);
    p.leave();
}

/// A bracketed group `[ ... ]` of values.
fn balanced(p: &mut Parser<'_>, dialect: Dialect) {
    if !enter(p) {
        return;
    }
    p.bump();
    let close = R_BRACK;
    while !p.at_eof() && !p.at(close) && !p.at(R_BRACE) && !p.at(SEMICOLON) && !p.at(L_BRACE) {
        value(p, dialect);
    }
    p.expect(close);
    p.leave();
}

fn interpolation(p: &mut Parser<'_>, dialect: Dialect) {
    let interpolation = p.start();
    if enter(p) {
        p.bump();
        while !p.at_eof() && !p.at(R_BRACE) && !p.at(SEMICOLON) {
            value(p, dialect);
        }
        p.expect(R_BRACE);
        p.leave();
    }
    interpolation.complete(p, INTERPOLATION);
}

/// Enters one level of nesting, or wraps the current bracketed group in an ERROR node
/// without descending into it and returns false.
fn enter(p: &mut Parser<'_>) -> bool {
    if p.enter(MAX_DEPTH) {
        return true;
    }
    p.error("nesting is too deep");
    let error = p.start();
    let mut depth = 0u32;
    loop {
        match p.current() {
            SyntaxKind::EOF => break,
            L_PAREN | L_BRACK | L_BRACE | INTERP_START => depth += 1,
            R_PAREN | R_BRACK | R_BRACE => depth = depth.saturating_sub(1),
            _ => {}
        }
        p.bump();
        if depth == 0 {
            break;
        }
    }
    error.complete(p, SyntaxKind::ERROR);
    false
}
