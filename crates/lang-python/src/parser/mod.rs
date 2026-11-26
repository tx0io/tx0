//! The Python grammar: recursive descent over significant tokens, with precedence
//! climbing for binary operators.
//!
//! Every function consumes what it can and reports what is missing, so it always returns
//! with a well-formed piece of tree. Unexpected tokens go into ERROR nodes together with
//! any brackets they open.
//!
//! Recovery follows the lines of the program. A simple statement ends at its `NEWLINE`:
//! whatever it leaves on its line becomes one ERROR node, and the next line starts fresh.
//! A compound statement whose header is broken still parses its block, which the
//! indentation delimits. The lexer keeps an unclosed bracket from swallowing the lines
//! after it, so an error stays within its statement, and a statement within its block.
//! Nesting deeper than [`MAX_DEPTH`] becomes one ERROR node, so deep input cannot exhaust
//! the stack.
//!
//! What `CPython` rejects in its parser is rejected here too: targets that cannot be
//! assigned or deleted, misplaced starred expressions, arguments and parameters in the
//! wrong order, and the like. What it only rejects when compiling, such as `return`
//! outside a function or `await` outside a coroutine, is left to analysis.

mod exprs;
mod patterns;
mod signatures;
mod stmts;

use tx0_syntax::{Parser, SyntaxKind, TokenSet};

use crate::kind::*;

pub(crate) use stmts::module;

/// Nesting limit for blocks, statements, expressions and patterns. `CPython` allows 100
/// levels of indentation and 200 levels of brackets, which stays well below.
const MAX_DEPTH: u32 = 1024;

/// Tokens where a logical line ends.
const LINE_END: TokenSet = TokenSet::new(&[NEWLINE, SyntaxKind::EOF]);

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

/// Reports an error and, unless the current token is in `recovery` or ends the line,
/// wraps it in an ERROR node, together with everything up to its matching closer if it
/// opens a bracket. An invalid character has been reported by the lexer already.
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
    if !p.at_set(LINE_END) {
        let error = p.start();
        skip_balanced(p);
        error.complete(p, SyntaxKind::ERROR);
    }
}

/// Consumes the current token and, if it opens a bracket, everything up to the matching
/// closer. Stops early at a closer that does not match and at the end of the line.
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
        if closers.is_empty() || p.at_set(LINE_END) {
            return;
        }
    }
}

/// Wraps the rest of the logical line in one ERROR node.
fn skip_line(p: &mut Parser<'_>) {
    if !p.at_set(LINE_END) {
        let error = p.start();
        while !p.at_set(LINE_END) {
            p.bump();
        }
        error.complete(p, SyntaxKind::ERROR);
    }
}

/// Whether the current token is the soft keyword `word`: an identifier with that text.
fn at_word(p: &Parser<'_>, word: &[u8]) -> bool {
    p.at(IDENT) && p.current_text() == word
}
