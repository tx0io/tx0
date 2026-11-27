//! Statements and blocks.

use tx0_syntax::TokenSet;

use super::decls::{self, Place};
use super::{Marker, P, exprs, lookahead, types};
use crate::kind::*;

/// Tokens that start a statement other than an expression statement.
const STATEMENT_KEYWORDS: TokenSet = TokenSet::new(&[
    IF_KW,
    SWITCH_KW,
    WHILE_KW,
    DO_KW,
    FOR_KW,
    GOTO_KW,
    CONTINUE_KW,
    BREAK_KW,
    RETURN_KW,
    CASE_KW,
    DEFAULT_KW,
    ASM_KW,
]);

pub(super) fn compound_stmt(p: &mut P<'_, '_>) {
    if !p.at(L_BRACE) {
        p.error("`{` expected");
        return;
    }
    if !p.enter() {
        return;
    }
    let m = p.start();
    let indent = p.indent(p.pos());
    p.bump();
    while !p.at(R_BRACE) && !p.at_eof() && !p.at_block_end(indent) {
        let before = p.pos();
        block_item(p);
        if p.pos() == before {
            p.error_and_skip("statement expected", TokenSet::EMPTY);
        }
    }
    p.expect(R_BRACE);
    m.complete(p, COMPOUND_STMT);
    p.leave();
}

/// A statement or a declaration in a block.
fn block_item(p: &mut P<'_, '_>) {
    match p.current() {
        STATIC_ASSERT_KW => decls::static_assert(p),
        LABEL_KW => local_label_decl(p),
        IDENT if p.nth_at(1, COLON) => statement(p),
        _ if lookahead::at_declaration(p) => decls::declaration(p, Place::Block),
        _ => statement(p),
    }
}

pub(super) fn statement(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    statement_inner(p);
    p.leave();
}

fn statement_inner(p: &mut P<'_, '_>) {
    match p.current() {
        L_BRACE => compound_stmt(p),
        IF_KW => if_stmt(p),
        SWITCH_KW => keyword_paren_stmt(p, SWITCH_STMT),
        WHILE_KW => keyword_paren_stmt(p, WHILE_STMT),
        DO_KW => do_stmt(p),
        FOR_KW => for_stmt(p),
        GOTO_KW => {
            let m = p.start();
            p.bump();
            if p.eat(STAR) {
                if exprs::expr(p).is_none() {
                    p.error("expression expected");
                }
            } else if p.at(IDENT) {
                p.bump_node(NAME);
            } else {
                p.error("label expected");
            }
            semicolon(p);
            m.complete(p, GOTO_STMT);
        }
        CONTINUE_KW | BREAK_KW => {
            let kind = if p.at(CONTINUE_KW) { CONTINUE_STMT } else { BREAK_STMT };
            let m = p.start();
            p.bump();
            semicolon(p);
            m.complete(p, kind);
        }
        RETURN_KW => {
            let m = p.start();
            p.bump();
            if !p.at(SEMICOLON) && exprs::expr(p).is_none() {
                p.error("expression expected");
            }
            semicolon(p);
            m.complete(p, RETURN_STMT);
        }
        SEMICOLON => {
            p.bump_node(EMPTY_STMT);
        }
        ASM_KW => asm_stmt(p),
        CASE_KW | DEFAULT_KW => labeled_stmt(p),
        IDENT if p.nth_at(1, COLON) => labeled_stmt(p),
        L_BRACK if p.nth_at(1, L_BRACK) => {
            types::attribute_spec(p);
            if !p.at(R_BRACE) {
                block_item(p);
            }
        }
        STATIC_ASSERT_KW => decls::static_assert(p),
        _ if lookahead::at_declaration(p) => decls::declaration(p, Place::Block),
        _ => expression_statement(p),
    }
}

/// A `;` after a statement. When it is missing at the end of a line, the error is
/// reported and nothing is skipped.
fn semicolon(p: &mut P<'_, '_>) {
    if p.eat(SEMICOLON) {
        return;
    }
    p.error("`;` expected");
    while !p.at_eof() && !p.at(SEMICOLON) && !p.newline_before(p.pos()) && !p.at_list_stop() && !p.at(L_BRACE)
    {
        p.skip_into_error();
    }
    p.eat(SEMICOLON);
}

fn labeled_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    loop {
        match p.current() {
            CASE_KW => {
                let label = p.start();
                p.bump();
                if exprs::conditional_expr(p).is_none() {
                    p.error("value expected");
                }
                if p.eat(DOT3) && exprs::conditional_expr(p).is_none() {
                    p.error("value expected");
                }
                p.expect(COLON);
                label.complete(p, CASE_LABEL);
            }
            DEFAULT_KW => {
                let label = p.start();
                p.bump();
                p.expect(COLON);
                label.complete(p, DEFAULT_LABEL);
            }
            IDENT if p.nth_at(1, COLON) => {
                let label = p.start();
                p.bump_node(NAME);
                p.bump();
                while p.at(ATTRIBUTE_KW) || p.at(L_BRACK) && p.nth_at(1, L_BRACK) {
                    types::attribute_spec(p);
                }
                label.complete(p, LABEL);
            }
            _ => break,
        }
    }
    if !p.at(R_BRACE) && !p.at_eof() {
        block_item(p);
    }
    m.complete(p, LABELED_STMT);
}

/// `if` with its `else if` chain, which is parsed in a loop so that a long chain does not
/// nest calls.
fn if_stmt(p: &mut P<'_, '_>) {
    let mut open: Vec<Marker> = Vec::new();
    loop {
        let m = p.start();
        p.bump();
        paren_condition(p);
        statement(p);
        open.push(m);
        if !p.eat(ELSE_KW) {
            break;
        }
        if !p.at(IF_KW) {
            statement(p);
            break;
        }
    }
    while let Some(m) = open.pop() {
        m.complete(p, IF_STMT);
    }
}

fn paren_condition(p: &mut P<'_, '_>) {
    if p.at(IDENT) && p.nth_at(1, L_PAREN) {
        // A macro that makes the parenthesized condition, as in `if likely(x) {`.
        exprs::expr(p);
        return;
    }
    if p.expect(L_PAREN) {
        if exprs::expr(p).is_none() {
            p.error("condition expected");
        }
        p.expect(R_PAREN);
    }
}

fn keyword_paren_stmt(p: &mut P<'_, '_>, kind: tx0_syntax::SyntaxKind) {
    let m = p.start();
    p.bump();
    paren_condition(p);
    statement(p);
    m.complete(p, kind);
}

fn do_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    statement(p);
    if p.at(IDENT) && p.nth_at(1, L_PAREN) {
        // A macro in place of `while`, as in `do { ... } while_each_thread(g, t);`.
        exprs::expr(p);
    } else if p.expect(WHILE_KW) {
        paren_condition(p);
    }
    semicolon(p);
    m.complete(p, DO_STMT);
}

fn for_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.expect(L_PAREN) {
        if p.at(SEMICOLON) {
            p.bump();
        } else if lookahead::at_declaration(p) {
            decls::declaration(p, Place::For);
        } else {
            if exprs::expr(p).is_none() {
                p.error("expression expected");
            }
            p.expect(SEMICOLON);
        }
        if !p.at(SEMICOLON) && exprs::expr(p).is_none() {
            p.error("condition expected");
        }
        p.expect(SEMICOLON);
        if !p.at(R_PAREN) && exprs::expr(p).is_none() {
            p.error("expression expected");
        }
        p.expect(R_PAREN);
    }
    statement(p);
    m.complete(p, FOR_STMT);
}

fn local_label_decl(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    loop {
        if p.at(IDENT) {
            p.bump_node(NAME);
        } else {
            p.error("label expected");
            break;
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    semicolon(p);
    m.complete(p, LOCAL_LABEL_DECL);
}

/// An expression statement, or a statement made by a macro: a call to a name followed by
/// a block, by a statement indented more than the call's line, or by a statement on the
/// same line, as in `list_for_each_entry(pos, head, member) { ... }`, or a call without a
/// `;` before `}` or before a line at the same indentation.
fn expression_statement(p: &mut P<'_, '_>) {
    let m = p.start();
    let start = p.pos();
    let Some(expr) = exprs::expr(p) else {
        m.abandon(p);
        p.error_and_skip("statement expected", TokenSet::new(&[R_BRACE]));
        return;
    };
    if p.eat(SEMICOLON) {
        m.complete(p, EXPR_STMT);
        return;
    }
    let bare_name = expr.kind() == NAME_REF && p.pos() == start + 1;
    if bare_name && p.at(L_BRACE) {
        // A macro that takes a block, as in `SEH_TRY { ... }`.
        compound_stmt(p);
        m.complete(p, MACRO_STMT);
        return;
    }
    if bare_name
        && p.newline_before(p.pos())
        && (STATEMENT_KEYWORDS.contains(p.current()) || matches!(p.current(), IDENT | R_BRACE))
    {
        // A macro that makes a statement, used without arguments or `;`.
        m.complete(p, MACRO_STMT);
        return;
    }
    let macro_call = expr.kind() == CALL_EXPR
        && p.kind_at(start) == IDENT
        && p.kind_at(start + 1) == L_PAREN
        && p.closer(start + 1) == Some(p.pos() - 1);
    if macro_call {
        let at = p.pos();
        let body = match p.current() {
            L_BRACE => true,
            R_BRACE => false,
            kind if kind == tx0_syntax::SyntaxKind::EOF => false,
            _ if p.newline_before(at) => p.indent(at) > p.indent(start),
            kind => STATEMENT_KEYWORDS.contains(kind) || kind == IDENT,
        };
        let end_of_line = p.newline_before(at) || p.at(R_BRACE) || p.at_eof();
        if body || end_of_line {
            if body {
                statement(p);
            }
            m.complete(p, MACRO_STMT);
            return;
        }
    }
    semicolon(p);
    m.complete(p, EXPR_STMT);
}

/// `asm` with its qualifiers, template and operand sections, at the top level or as a
/// statement.
pub(super) fn asm_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    while matches!(p.current(), VOLATILE_KW | INLINE_KW | GOTO_KW) {
        p.bump();
    }
    if p.expect(L_PAREN) {
        p.in_asm = true;
        let template = exprs::assign_expr(p);
        p.in_asm = false;
        if template.is_none() {
            p.error("template expected");
        }
        while p.at(COLON) {
            let section = p.start();
            p.bump();
            while !matches!(p.current(), COLON | R_PAREN) && !p.at_eof() {
                let before = p.pos();
                asm_operand(p);
                if !p.eat(COMMA) {
                    if p.pos() == before {
                        p.error_and_skip("operand expected", TokenSet::new(&[COLON, R_PAREN, SEMICOLON]));
                        if p.at(SEMICOLON) {
                            break;
                        }
                    }
                    break;
                }
            }
            section.complete(p, ASM_SECTION);
        }
        p.expect(R_PAREN);
    }
    semicolon(p);
    m.complete(p, ASM_STMT);
}

/// An operand: an optional `[name]`, a constraint and an expression in parentheses, or a
/// label.
fn asm_operand(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.at(L_BRACK) {
        p.bump();
        if p.at(IDENT) {
            p.bump();
        } else {
            p.error("name expected");
        }
        p.expect(R_BRACK);
    }
    match p.current() {
        STRING_LITERAL => {
            exprs::string(p);
        }
        IDENT if p.nth_at(1, STRING_LITERAL) => {
            exprs::string(p);
        }
        IDENT => {
            p.bump_node(NAME_REF);
        }
        _ => p.error("constraint expected"),
    }
    if p.eat(L_PAREN) {
        if exprs::expr(p).is_none() {
            p.error("expression expected");
        }
        p.expect(R_PAREN);
    }
    m.complete(p, ASM_OPERAND);
}
