//! Attributes, visibility, token trees and macro invocations.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::{Done, Marker, P, exprs, paths, patterns};
use crate::kind::*;

/// Outer attributes: `#[...]`.
pub(super) fn outer_attrs(p: &mut P<'_, '_>) -> bool {
    let mut any = false;
    while p.at(POUND) && p.nth_at(1, L_BRACK) {
        attr(p, ATTR);
        any = true;
    }
    any
}

/// Inner attributes: `#![...]`.
pub(super) fn inner_attrs(p: &mut P<'_, '_>) {
    while p.at(POUND) && p.nth_at(1, BANG) && p.nth_at(2, L_BRACK) {
        attr(p, INNER_ATTR);
    }
}

fn attr(p: &mut P<'_, '_>, kind: SyntaxKind) {
    let m = p.start();
    p.bump();
    p.eat(BANG);
    let open = p.pos();
    let closer = p.closer(open);
    p.bump();
    // `#[unsafe(no_mangle)]`
    let wrapped = p.at(UNSAFE_KW) && p.nth_at(1, L_PAREN);
    if wrapped {
        p.bump_n(2);
    }
    if paths::at_path_start(p) {
        paths::path(p, paths::Mode::Plain);
        match p.current() {
            L_PAREN | L_BRACK | L_BRACE => token_tree(p),
            EQ => {
                p.bump();
                exprs::expr(p);
            }
            _ => {}
        }
    } else {
        p.error("attribute name expected");
    }
    if wrapped {
        p.expect(R_PAREN);
    }
    if !p.at(R_BRACK)
        && let Some(closer) = closer
    {
        p.error("unexpected token in attribute");
        let e = p.start();
        while p.pos() < closer && !p.at_eof() {
            p.bump();
        }
        e.complete(p, SyntaxKind::ERROR);
    }
    p.expect(R_BRACK);
    m.complete(p, kind);
}

/// `pub`, `pub(crate)`, `pub(self)`, `pub(super)`, `pub(in path)`, or nothing.
pub(super) fn visibility(p: &mut P<'_, '_>) -> bool {
    if !p.at(PUB_KW) {
        return false;
    }
    let m = p.start();
    p.bump();
    if p.at(L_PAREN) {
        let restricted = matches!(p.nth(1), CRATE_KW | SELF_KW | SUPER_KW) && p.nth_at(2, R_PAREN);
        if restricted {
            p.bump_n(3);
        } else if p.nth_at(1, IN_KW) {
            p.bump_n(2);
            paths::path(p, paths::Mode::Plain);
            p.expect(R_PAREN);
        }
    }
    m.complete(p, VISIBILITY);
    true
}

/// A token tree: a bracket, everything up to its closer with nested brackets as nested
/// trees, and the closer.
pub(super) fn token_tree(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let closer = p.closer(p.pos());
    let m = p.start();
    p.bump();
    loop {
        if p.at_eof() {
            p.error("unclosed bracket");
            break;
        }
        if closer == Some(p.pos()) {
            p.bump();
            break;
        }
        match p.current() {
            L_PAREN | L_BRACK | L_BRACE => token_tree(p),
            R_PAREN | R_BRACK | R_BRACE if closer.is_none() => {
                p.error("unclosed bracket");
                break;
            }
            _ => p.bump(),
        }
    }
    m.complete(p, TOKEN_TREE);
    p.leave();
}

/// Macros of the standard library whose input is a list of expressions.
fn expression_macro(name: &[u8]) -> bool {
    matches!(
        name,
        b"vec"
            | b"format"
            | b"format_args"
            | b"print"
            | b"println"
            | b"eprint"
            | b"eprintln"
            | b"write"
            | b"writeln"
            | b"panic"
            | b"assert"
            | b"assert_eq"
            | b"assert_ne"
            | b"debug_assert"
            | b"debug_assert_eq"
            | b"debug_assert_ne"
            | b"dbg"
            | b"todo"
            | b"unimplemented"
            | b"unreachable"
    )
}

/// The rest of a macro invocation after its path: `!`, a name for `macro_rules!`-like
/// definitions, and the input. `m` is open before the path.
pub(super) fn macro_call_rest(p: &mut P<'_, '_>, m: Marker, name: Option<&[u8]>) -> Done {
    macro_call_with(p, m, name, false)
}

/// Like [`macro_call_rest`]; `item` also takes the `;` that ends an item invocation
/// written with parentheses or square brackets.
pub(super) fn macro_call_with(p: &mut P<'_, '_>, m: Marker, name: Option<&[u8]>, item: bool) -> Done {
    p.expect(BANG);
    if p.at(IDENT) && p.nth_at_set(1, TokenSet::new(&[L_PAREN, L_BRACK, L_BRACE])) {
        // `foo! name { ... }`, as some definition macros are written.
        let n = p.start();
        p.bump();
        n.complete(p, NAME);
    }
    if p.at_set(TokenSet::new(&[L_PAREN, L_BRACK, L_BRACE])) {
        match name {
            Some(b"matches") if parsable(p, false) && top_level_commas(p) == 1 => matches_args(p),
            Some(name) if expression_macro(name) && parsable(p, name == b"vec") => macro_args(p),
            _ => token_tree(p),
        }
        if item && p.prev_kind() != R_BRACE {
            p.expect(SEMICOLON);
        }
    } else {
        p.error("macro input expected");
    }
    m.complete(p, MACRO_CALL)
}

/// Whether the input of a macro at the current bracket can be read as expressions: its
/// top level holds no `;` (but one in `vec![x; n]`), `=>`, `$` or `#`, and it is closed.
fn parsable(p: &P<'_, '_>, repeat: bool) -> bool {
    let open = p.pos();
    let Some(closer) = p.closer(open) else { return false };
    let mut at = open + 1;
    let mut semicolons = 0;
    while at < closer {
        let kind = p.tokens.kinds[at];
        match kind {
            L_PAREN | L_BRACK | L_BRACE => match p.closer(at) {
                Some(close) => at = close,
                None => return false,
            },
            SEMICOLON => semicolons += 1,
            FAT_ARROW | DOLLAR | POUND => return false,
            _ => {}
        }
        at += 1;
    }
    semicolons == 0 || (repeat && semicolons == 1 && p.at(L_BRACK))
}

/// The number of commas at the top level of the bracket at the current token, not counting
/// a trailing one.
fn top_level_commas(p: &P<'_, '_>) -> usize {
    let open = p.pos();
    let Some(closer) = p.closer(open) else { return 0 };
    let mut at = open + 1;
    let mut commas = 0;
    while at < closer {
        match p.tokens.kinds[at] {
            L_PAREN | L_BRACK | L_BRACE => at = p.closer(at).unwrap_or(closer),
            COMMA if at + 1 != closer => commas += 1,
            _ => {}
        }
        at += 1;
    }
    commas
}

/// `(a, b, c)` or `[x; n]` in a macro invocation.
fn macro_args(p: &mut P<'_, '_>) {
    let m = p.start();
    let close = match p.current() {
        L_PAREN => R_PAREN,
        L_BRACK => R_BRACK,
        _ => R_BRACE,
    };
    let saved = p.no_struct;
    p.no_struct = false;
    p.bump();
    if !p.at(close) {
        exprs::expr(p);
        if p.eat(SEMICOLON) {
            exprs::expr(p);
        } else {
            while p.eat(COMMA) {
                if p.at(close) {
                    break;
                }
                exprs::expr(p);
            }
        }
    }
    if !p.at(close) && !p.at_eof() {
        p.error("unexpected token in macro input");
        let e = p.start();
        while !p.at(close) && !p.at_eof() {
            p.skip_balanced();
        }
        e.complete(p, SyntaxKind::ERROR);
    }
    p.expect(close);
    p.no_struct = saved;
    m.complete(p, MACRO_ARGS);
}

/// `(expr, pattern)` or `(expr, pattern if guard)` for `matches!`.
fn matches_args(p: &mut P<'_, '_>) {
    let m = p.start();
    let close = match p.current() {
        L_PAREN => R_PAREN,
        L_BRACK => R_BRACK,
        _ => R_BRACE,
    };
    let saved = p.no_struct;
    p.no_struct = false;
    p.bump();
    exprs::expr(p);
    if p.expect(COMMA) {
        patterns::pattern(p);
        if p.at(IF_KW) {
            let g = p.start();
            p.bump();
            exprs::expr(p);
            g.complete(p, MATCH_GUARD);
        }
        p.eat(COMMA);
    }
    if !p.at(close) && !p.at_eof() {
        p.error("unexpected token in macro input");
        let e = p.start();
        while !p.at(close) && !p.at_eof() {
            p.skip_balanced();
        }
        e.complete(p, SyntaxKind::ERROR);
    }
    p.expect(close);
    p.no_struct = saved;
    m.complete(p, MACRO_ARGS);
}
