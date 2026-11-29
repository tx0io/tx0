//! The Go grammar: recursive descent over significant tokens, with precedence climbing for
//! binary expressions.
//!
//! Every function consumes what it can and reports what is missing, so it always returns
//! with a well-formed piece of tree. Unexpected tokens go into ERROR nodes together with
//! any brackets they open, so a stray `(` cannot swallow the closing brace of a block.
//!
//! Recovery relies on three things. Lists stop at the closer of their bracket and at the
//! tokens that start the enclosing construct. A `func` or `import` at the start of a line
//! with no indentation closes every open block, and so does a `type`, `var` or `const`
//! there if the lines of the block were indented, so a missing `}` damages one
//! declaration and not the rest of the file. And nesting deeper than [`MAX_DEPTH`] becomes
//! one ERROR node, so deep input cannot exhaust the stack.

mod decls;
mod exprs;
mod stmts;
mod types;

use tx0_syntax::{Parser, SyntaxKind, TokenSet};

use crate::kind::*;

pub(crate) use decls::source_file;

/// Nesting limit for blocks, statements, expressions, types and literal values.
const MAX_DEPTH: u32 = 1024;

/// Tokens that start a declaration at the top level.
const DECL_START: TokenSet = TokenSet::new(&[FUNC_KW, TYPE_KW, VAR_KW, CONST_KW, IMPORT_KW]);

/// Whether the current token starts a top-level declaration on a line of its own: an
/// unindented `import`, or an unindented `func` that is not a function literal.
fn at_item_start(p: &Parser<'_>) -> bool {
    // The kinds first: they are in the token array, while the line start needs the text.
    (p.at(IMPORT_KW) || p.at(FUNC_KW) && !(p.nth_at(1, L_PAREN) && p.nth_at(2, R_PAREN))) && p.at_line_start()
}

/// For the members of a brace-delimited list, such as statements or fields: whether the
/// current token is an unindented `type`, `var` or `const` after indented members. Such
/// declarations are valid members of a block, so they close it only then, when they are
/// far more likely the next top-level declaration after a missing `}`. `indented`
/// remembers whether an earlier member of the list was indented.
fn at_outdented_decl(p: &Parser<'_>, indented: &mut bool) -> bool {
    const DECLS: TokenSet = TokenSet::new(&[TYPE_KW, VAR_KW, CONST_KW]);
    if p.at_line_start() {
        return *indented && p.at_set(DECLS);
    }
    *indented |= p.at_first_on_line();
    false
}

/// Reports an error and, unless the current token is in `recovery`, wraps it in an ERROR
/// node, together with everything up to its matching closer if it opens a bracket. An
/// invalid character has been reported by the lexer already.
fn error_bump(p: &mut Parser<'_>, message: &str, recovery: TokenSet) {
    if !p.at(SyntaxKind::UNKNOWN) {
        p.error(message);
    }
    if !p.at_set(recovery) {
        skip_into_error(p);
    }
}

/// Wraps the current token in an ERROR node as [`skip_balanced`] consumes it.
fn skip_into_error(p: &mut Parser<'_>) {
    if !p.at_eof() {
        let error = p.start();
        skip_balanced(p);
        error.complete(p, SyntaxKind::ERROR);
    }
}

/// Consumes the current token and, if it opens a bracket, everything up to the matching
/// closer. Stops early at a closer that does not match, at the end of the file, and at a
/// top-level declaration on a line of its own.
fn skip_balanced(p: &mut Parser<'_>) {
    let mut closers = Vec::new();
    loop {
        let kind = p.current();
        match kind {
            L_PAREN => closers.push(R_PAREN),
            L_BRACK => closers.push(R_BRACK),
            L_BRACE => closers.push(R_BRACE),
            R_PAREN | R_BRACK | R_BRACE if !closers.is_empty() => {
                if closers.last() != Some(&kind) {
                    return;
                }
                closers.pop();
            }
            _ => {}
        }
        p.bump();
        if closers.is_empty() || p.at_eof() || at_item_start(p) {
            return;
        }
    }
}

/// Enters one level of nesting, or wraps the current bracketed group in an ERROR node
/// without descending into it and returns false.
fn enter(p: &mut Parser<'_>) -> bool {
    if p.enter(MAX_DEPTH) {
        return true;
    }
    p.error("nesting is too deep");
    skip_into_error(p);
    false
}

/// The separator after a statement, declaration or field. It may be left out before one
/// of the `closers` and before a declaration that closes unterminated blocks.
fn separator(p: &mut Parser<'_>, closers: TokenSet) {
    if !p.eat(SEMICOLON) && !p.at_set(closers) && !p.at_eof() && !at_item_start(p) {
        p.error("expected `;` or newline");
    }
}

/// Parses `element` repeatedly between `open` and `close`, separated by commas, with an
/// optional trailing comma. Elements report their own errors; tokens they leave behind go
/// into ERROR nodes.
fn comma_list(
    p: &mut Parser<'_>,
    open: SyntaxKind,
    close: SyntaxKind,
    mut element: impl FnMut(&mut Parser<'_>),
) {
    const STOP: TokenSet = TokenSet::new(&[COMMA, R_PAREN, R_BRACK, R_BRACE, SEMICOLON]);
    if !p.expect(open) {
        return;
    }
    while !p.at(close) && !p.at_eof() && !at_item_start(p) {
        let before = p.position();
        element(p);
        if p.position() == before {
            if p.at_set(STOP) && !p.at(COMMA) {
                break;
            }
            if !p.at(COMMA) {
                skip_into_error(p);
            }
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    if p.at(SEMICOLON) && p.nth_at(1, close) && p.current_text().is_empty() {
        error_bump(p, "expected `,` before newline", TokenSet::EMPTY);
    }
    p.expect(close);
}
