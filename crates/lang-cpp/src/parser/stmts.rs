//! Statements and blocks.

use tx0_syntax::{SyntaxKind, TokenSet};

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
    CO_RETURN_KW,
    CASE_KW,
    DEFAULT_KW,
    ASM_KW,
    TRY_KW,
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
    let saved = (std::mem::replace(&mut p.no_gt, false), std::mem::replace(&mut p.no_brace, false));
    let classes = std::mem::take(&mut p.classes);
    p.in_function += 1;
    while !p.at(R_BRACE) && !p.at_eof() && !p.at_block_end(indent) {
        let before = p.pos();
        block_item(p);
        if p.pos() == before {
            p.error_and_skip("statement expected", TokenSet::EMPTY);
        }
    }
    p.in_function -= 1;
    p.classes = classes;
    (p.no_gt, p.no_brace) = saved;
    p.expect(R_BRACE);
    m.complete(p, COMPOUND_STMT);
    p.leave();
}

/// A statement or a declaration in a block.
fn block_item(p: &mut P<'_, '_>) {
    match p.current() {
        STATIC_ASSERT_KW | USING_KW | NAMESPACE_KW | TEMPLATE_KW => decls::item(p, Place::Block),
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
        SWITCH_KW => condition_stmt(p, SWITCH_STMT, true),
        WHILE_KW => condition_stmt(p, WHILE_STMT, false),
        DO_KW => do_stmt(p),
        FOR_KW => for_stmt(p),
        TRY_KW => try_stmt(p, false),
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
        RETURN_KW | CO_RETURN_KW => {
            let kind = if p.at(RETURN_KW) { RETURN_STMT } else { CO_RETURN_STMT };
            let m = p.start();
            p.bump();
            if p.at(L_BRACE) {
                decls::initializer_list(p);
            } else if !p.at(SEMICOLON) && exprs::expr(p).is_none() {
                p.error("expression expected");
            }
            semicolon(p);
            m.complete(p, kind);
        }
        SEMICOLON => {
            p.bump_node(EMPTY_STMT);
        }
        ASM_KW => asm_stmt(p),
        CASE_KW | DEFAULT_KW => labeled_stmt(p),
        IDENT if p.nth_at(1, COLON) => labeled_stmt(p),
        L_BRACK if p.nth_at(1, L_BRACK) => {
            if lookahead::at_declaration(p) {
                decls::declaration(p, Place::Block);
            } else {
                types::attribute_spec(p);
                if !p.at(R_BRACE) {
                    block_item(p);
                }
            }
        }
        STATIC_ASSERT_KW | USING_KW | NAMESPACE_KW => decls::item(p, Place::Block),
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
        if p.at(CONSTEXPR_KW) {
            p.bump();
        }
        let consteval = p.at(CONSTEVAL_KW) || p.at(BANG) && p.nth_at(1, CONSTEVAL_KW);
        if consteval {
            p.eat(BANG);
            p.bump();
        } else {
            condition(p, true);
        }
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

/// A parenthesized condition, with an init statement before it if `init` allows one, and
/// a declaration or an expression.
fn condition(p: &mut P<'_, '_>, init: bool) {
    if p.at(IDENT) && p.nth_at(1, L_PAREN) {
        // A macro that makes the parenthesized condition, as in `if likely(x) {`.
        exprs::expr(p);
        return;
    }
    let open = p.pos();
    if !p.expect(L_PAREN) {
        return;
    }
    p.with_gt(|p| {
        if init && lookahead::init_statement_ahead(p, open) {
            init_statement(p);
        }
        if lookahead::at_declaration(p) && !p.at(L_PAREN) {
            decls::declaration(p, Place::Condition);
        } else if exprs::expr(p).is_none() {
            p.error("condition expected");
        }
        p.expect(R_PAREN);
    });
}

/// The init statement of `if`, `switch` and `for`: a declaration, an alias declaration or
/// an expression, with its `;`.
fn init_statement(p: &mut P<'_, '_>) {
    if p.at(SEMICOLON) {
        p.bump();
    } else if p.at(USING_KW) {
        decls::using(p);
    } else if lookahead::at_declaration(p) {
        decls::declaration(p, Place::For);
    } else {
        let m = p.start();
        if exprs::expr(p).is_none() {
            p.error("expression expected");
        }
        p.expect(SEMICOLON);
        m.complete(p, EXPR_STMT);
    }
}

fn condition_stmt(p: &mut P<'_, '_>, kind: SyntaxKind, init: bool) {
    let m = p.start();
    p.bump();
    condition(p, init);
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
        condition(p, false);
    }
    semicolon(p);
    m.complete(p, DO_STMT);
}

fn for_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    let open = p.pos();
    let range = lookahead::range_for_ahead(p, open);
    if p.expect(L_PAREN) {
        p.with_gt(|p| {
            if range {
                if lookahead::init_statement_ahead(p, open) {
                    init_statement(p);
                }
                decls::declaration(p, Place::Condition);
                p.expect(COLON);
                if p.at(L_BRACE) {
                    decls::initializer_list(p);
                } else if exprs::expr(p).is_none() {
                    p.error("range expected");
                }
            } else {
                init_statement(p);
                if !p.at(SEMICOLON) {
                    if lookahead::at_declaration(p) {
                        decls::declaration(p, Place::Condition);
                    } else if exprs::expr(p).is_none() {
                        p.error("condition expected");
                    }
                }
                p.expect(SEMICOLON);
                if !p.at(R_PAREN) && exprs::expr(p).is_none() {
                    p.error("expression expected");
                }
            }
            p.expect(R_PAREN);
        });
    }
    statement(p);
    m.complete(p, if range { FOR_RANGE_STMT } else { FOR_STMT });
}

/// `try`, its block and its handlers. A function try block may have member initializers
/// before the block.
pub(super) fn try_stmt(p: &mut P<'_, '_>, function: bool) {
    let m = p.start();
    p.bump();
    if function && p.at(COLON) {
        decls::ctor_initializer(p);
    }
    compound_stmt(p);
    let mut handlers = 0;
    while p.at(CATCH_KW) {
        let c = p.start();
        p.bump();
        if p.expect(L_PAREN) {
            p.with_gt(|p| {
                if p.at(DOT3) {
                    p.bump();
                } else {
                    types::param(p);
                }
                p.expect(R_PAREN);
            });
        }
        compound_stmt(p);
        c.complete(p, CATCH_CLAUSE);
        handlers += 1;
    }
    if handlers == 0 {
        p.error("`catch` expected");
    }
    m.complete(p, TRY_STMT);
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
    if p.at(IDENT) && STATEMENT_KEYWORDS.contains(p.nth(1)) && lookahead::looks_like_attribute(p, start) {
        // A macro before a statement, as in `ABSL_INTERNAL_MUSTTAIL return f(x);`.
        p.bump_node(NAME_REF);
        statement(p);
        m.complete(p, MACRO_STMT);
        return;
    }
    if p.at(IDENT) && p.nth_at(1, L_BRACE) && !braced_init_ahead(p) {
        // A macro that takes a block, as in `SEH_TRY { ... }`.
        p.bump_node(NAME_REF);
        compound_stmt(p);
        m.complete(p, MACRO_STMT);
        return;
    }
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
            kind if kind == SyntaxKind::EOF => false,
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

/// Whether the name at the current token is followed by a braced initializer that the
/// statement goes on after, as in `Foo{1, 2}.run();`.
fn braced_init_ahead(p: &P<'_, '_>) -> bool {
    p.closer(p.pos() + 1).is_some_and(|closer| matches!(p.kind_at(closer + 1), SEMICOLON | DOT | ARROW))
        && !p.braces_hold_statements(p.pos() + 1)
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
        p.with_gt(|p| {
            p.in_asm = true;
            let template = exprs::assign_expr(p);
            p.in_asm = false;
            if template.is_none() {
                p.error("template expected");
            }
            while p.at(COLON) || p.at(COLON2) {
                // `::` stands for two empty sections.
                if p.at(COLON2) {
                    p.bump();
                    continue;
                }
                let section = p.start();
                p.bump();
                while !matches!(p.current(), COLON | COLON2 | R_PAREN) && !p.at_eof() {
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
        });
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
