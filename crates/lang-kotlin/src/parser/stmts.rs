//! Blocks, statements, loops and assignments.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::decls::{self, Place};
use super::{P, exprs};
use crate::kind::*;

/// Statements and declarations up to `close`, which is `}` in blocks and lambdas and the
/// end of the file at the top level, where a script has statements.
pub(super) fn statements(p: &mut P<'_, '_>, close: SyntaxKind, place: Place) {
    let indent = p.line_indent();
    let mut indented = false;
    loop {
        while p.eat(SEMICOLON) {}
        if p.at(close) || p.at_eof() {
            break;
        }
        if close != SyntaxKind::EOF && (p.at(TEMPLATE_END) || p.at_block_end(indent, &mut indented)) {
            break;
        }
        if place == Place::File && p.at(R_BRACE) {
            p.error_and_skip("unexpected `}`", TokenSet::EMPTY);
            continue;
        }
        let before = p.pos();
        statement(p, place);
        if p.pos() == before {
            p.error_and_skip("statement expected", TokenSet::new(&[R_BRACE]));
            if p.at(R_BRACE) && close != R_BRACE {
                p.skip_into_error();
            }
            continue;
        }
        if !p.at_statement_end() && !p.at(close) {
            p.error("a statement ends at a line break or `;`");
        }
    }
}

/// One statement: a declaration, a loop, an assignment or an expression.
pub(super) fn statement(p: &mut P<'_, '_>, place: Place) {
    if !p.enter() {
        return;
    }
    match p.current() {
        FOR_KW => for_stmt(p),
        WHILE_KW => while_stmt(p),
        DO_KW => do_while_stmt(p),
        _ if p.at_name() && p.nth_at(1, AT) && p.joined(1) && p.nth_at_set(2, LOOPS) => {
            let m = p.start();
            let label = p.start();
            p.bump_n(2);
            label.complete(p, LABEL);
            statement(p, place);
            m.complete(p, LABELED_EXPR);
        }
        AT if LOOPS.contains(p.kind_at(p.skip_modifiers(p.pos()))) => {
            let m = p.start();
            while p.at(AT) {
                decls::annotation(p);
            }
            statement(p, place);
            m.complete(p, ANNOTATED_EXPR);
        }
        _ if decls::at_declaration(p) => decls::declaration(p, place),
        _ => expression_statement(p),
    }
    p.leave();
}

const LOOPS: TokenSet = TokenSet::new(&[FOR_KW, WHILE_KW, DO_KW]);

/// An expression, or an assignment, which Kotlin has as a statement only.
fn expression_statement(p: &mut P<'_, '_>) {
    let Some(lhs) = exprs::expr(p) else { return };
    if p.at_set(ASSIGN_OPS) {
        let m = lhs.precede(p);
        p.bump();
        exprs::expr(p);
        m.complete(p, ASSIGNMENT);
    }
}

/// `{ ... }` as a block.
pub(super) fn block(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    let saved = std::mem::replace(&mut p.newlines, true);
    p.bump();
    statements(p, R_BRACE, Place::Block);
    p.expect(R_BRACE);
    p.newlines = saved;
    m.complete(p, BLOCK);
    p.leave();
}

/// Whether a body follows, possibly on the next line: anything but a token that ends the
/// enclosing construct.
pub(super) fn at_body(p: &P<'_, '_>) -> bool {
    !p.at_set(TokenSet::new(&[SEMICOLON, R_BRACE, R_PAREN, R_BRACK, TEMPLATE_END, ELSE_KW, COMMA]))
        && !p.at_eof()
}

/// The body of a loop, an `if` branch or a `when` entry: a block or a single statement.
/// A lone `;` is an empty body and is left to the caller.
pub(super) fn control_body(p: &mut P<'_, '_>) {
    if p.at(L_BRACE) {
        block(p);
    } else if p.at(AT) && p.kind_at(p.skip_modifiers(p.pos())) == L_BRACE {
        // An annotated block: `else @Suppress("x") { ... }`.
        let m = p.start();
        while p.at(AT) {
            decls::annotation(p);
        }
        block(p);
        m.complete(p, ANNOTATED_EXPR);
    } else if !p.at(SEMICOLON) {
        let before = p.pos();
        statement(p, Place::Block);
        if p.pos() == before {
            p.error("statement expected");
        }
    }
}

fn for_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.expect(L_PAREN) {
        p.with_newlines(false, |p| {
            decls::loop_param(p);
            if p.expect(IN_KW) {
                exprs::expr(p);
            }
        });
        p.expect(R_PAREN);
    }
    if at_body(p) {
        control_body(p);
    }
    m.complete(p, FOR_STMT);
}

fn while_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    condition(p);
    if at_body(p) {
        control_body(p);
    }
    m.complete(p, WHILE_STMT);
}

fn do_while_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if !p.at(WHILE_KW) {
        control_body(p);
    }
    if p.expect(WHILE_KW) {
        condition(p);
    }
    m.complete(p, DO_WHILE_STMT);
}

/// `(expr)` after `if` and `while`.
pub(super) fn condition(p: &mut P<'_, '_>) {
    if p.expect(L_PAREN) {
        p.with_newlines(false, exprs::expr);
        if !p.at(R_PAREN) && !p.at_eof() {
            p.error("`)` expected");
            while !p.at(R_PAREN) && !p.at_list_stop() {
                p.skip_into_error();
            }
        }
        p.eat(R_PAREN);
    }
}
