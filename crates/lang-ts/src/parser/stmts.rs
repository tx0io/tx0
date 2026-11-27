//! Source files, blocks and statements.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::{Context, P, decls, exprs};
use crate::kind::*;

pub(super) fn source_file(p: &mut P<'_, '_>) {
    statements(p, End::File);
}

/// What ends a list of statements.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    File,
    /// A `}`.
    Block,
    /// The next `case` or `default` of a `switch`, or its `}`.
    Clause,
}

pub(super) fn statements(p: &mut P<'_, '_>, end: End) {
    let mut indented = false;
    while !p.at_eof() {
        let closed = match end {
            End::File => false,
            End::Block => p.at(R_BRACE),
            End::Clause => matches!(p.current(), R_BRACE | CASE_KW | DEFAULT_KW),
        };
        if closed || end != End::File && p.at_outdented_item(&mut indented) {
            break;
        }
        let before = p.pos();
        if at_statement_start(p) {
            statement(p);
        }
        if p.pos() == before {
            p.error_and_skip("declaration or statement expected", TokenSet::EMPTY);
        }
    }
}

/// Whether the current token can start a statement, as the TypeScript compiler judges it.
pub(super) fn at_statement_start(p: &mut P<'_, '_>) -> bool {
    match p.current() {
        // Contextual keywords such as `type` are identifiers when they start no declaration.
        AT | SEMICOLON | L_BRACE | VAR_KW | LET_KW | FUNCTION_KW | CLASS_KW | ENUM_KW | IF_KW | DO_KW
        | WHILE_KW | FOR_KW | CONTINUE_KW | BREAK_KW | RETURN_KW | WITH_KW | SWITCH_KW | THROW_KW
        | TRY_KW | DEBUGGER_KW | CATCH_KW | FINALLY_KW | ASYNC_KW | DECLARE_KW | INTERFACE_KW | MODULE_KW
        | NAMESPACE_KW | TYPE_KW | GLOBAL_KW => true,
        IMPORT_KW => decls::at_declaration_start(p) || matches!(p.nth(1), L_PAREN | LT | DOT),
        CONST_KW | EXPORT_KW => decls::at_declaration_start(p),
        ACCESSOR_KW | PUBLIC_KW | PRIVATE_KW | PROTECTED_KW | STATIC_KW | READONLY_KW => {
            decls::at_declaration_start(p)
                || !p.nth_at_set(1, NAME_TOKENS.union(RESERVED_WORDS))
                || p.newline_before(1)
        }
        _ => exprs::at_expression_start(p),
    }
}

pub(super) fn statement(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    match p.current() {
        SEMICOLON => {
            p.bump_node(EMPTY_STMT);
        }
        L_BRACE => block(p),
        VAR_KW => var_statement(p),
        LET_KW if p.nth_is_binding_identifier(1) || p.nth_at(1, L_BRACK) || p.nth_at(1, L_BRACE) => {
            var_statement(p);
        }
        AWAIT_KW if p.nth_at(1, USING_KW) && decls::using_ahead(p, 1) => var_statement(p),
        USING_KW if decls::using_ahead(p, 0) => var_statement(p),
        FUNCTION_KW | CLASS_KW | AT => decls::declaration(p),
        IF_KW => if_stmt(p),
        DO_KW => do_stmt(p),
        WHILE_KW => keyword_condition_body(p, WHILE_STMT),
        WITH_KW => keyword_condition_body(p, WITH_STMT),
        FOR_KW => for_stmt(p),
        BREAK_KW | CONTINUE_KW => jump(p),
        RETURN_KW => {
            let m = p.start();
            p.bump();
            if !p.can_insert_semicolon() && !p.at(SEMICOLON) {
                exprs::expr_allow_in(p);
            }
            p.semicolon();
            m.complete(p, RETURN_STMT);
        }
        THROW_KW => {
            let m = p.start();
            p.bump();
            if !p.newline_before(0) {
                exprs::expr_allow_in(p);
            }
            p.semicolon();
            m.complete(p, THROW_STMT);
        }
        SWITCH_KW => switch_stmt(p),
        TRY_KW | CATCH_KW | FINALLY_KW => try_stmt(p),
        DEBUGGER_KW => {
            let m = p.start();
            p.bump();
            p.semicolon();
            m.complete(p, DEBUGGER_STMT);
        }
        ASYNC_KW | INTERFACE_KW | TYPE_KW | MODULE_KW | NAMESPACE_KW | DECLARE_KW | CONST_KW | ENUM_KW
        | EXPORT_KW | IMPORT_KW | PRIVATE_KW | PROTECTED_KW | PUBLIC_KW | ABSTRACT_KW | ACCESSOR_KW
        | STATIC_KW | READONLY_KW | GLOBAL_KW
            if decls::at_declaration_start(p) =>
        {
            decls::declaration(p);
        }
        _ if p.at_identifier() && p.nth_at(1, COLON) => {
            let m = p.start();
            p.bump_node(NAME);
            p.bump();
            statement(p);
            m.complete(p, LABELED_STMT);
        }
        _ => {
            let m = p.start();
            if exprs::expr_allow_in(p).is_some() {
                p.semicolon();
                m.complete(p, EXPR_STMT);
            } else {
                m.abandon(p);
            }
        }
    }
    p.leave();
}

fn var_statement(p: &mut P<'_, '_>) {
    let m = p.start();
    decls::var_decl(p, m, false);
}

pub(super) fn block(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.expect(L_BRACE) {
        statements(p, End::Block);
        p.expect(R_BRACE);
    }
    m.complete(p, BLOCK);
}

/// The body of a function, a `BLOCK`; the caller sets the context.
pub(super) fn function_body(p: &mut P<'_, '_>) {
    block(p);
}

/// `( expression )` after `if`, `while`, `with` and `switch`.
fn condition(p: &mut P<'_, '_>) {
    p.expect(L_PAREN);
    exprs::expr_allow_in(p);
    p.expect(R_PAREN);
}

/// A statement where one is required, such as the body of a loop.
fn sub_statement(p: &mut P<'_, '_>) {
    if at_statement_start(p) {
        statement(p);
    } else {
        p.error("statement expected");
    }
}

/// `if`, and the `else if` chain after it, which is parsed in a loop: a long chain is
/// nested in the tree but not in the parser.
fn if_stmt(p: &mut P<'_, '_>) {
    let mut open = Vec::new();
    loop {
        open.push(p.start());
        p.bump();
        condition(p);
        sub_statement(p);
        if !p.eat(ELSE_KW) {
            break;
        }
        if !p.at(IF_KW) {
            sub_statement(p);
            break;
        }
    }
    while let Some(m) = open.pop() {
        m.complete(p, IF_STMT);
    }
}

/// `do body while (condition)`. The semicolon after it may always be left out.
fn do_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    sub_statement(p);
    p.expect(WHILE_KW);
    condition(p);
    p.eat(SEMICOLON);
    m.complete(p, DO_STMT);
}

fn keyword_condition_body(p: &mut P<'_, '_>, kind: SyntaxKind) {
    let m = p.start();
    p.bump();
    condition(p);
    sub_statement(p);
    m.complete(p, kind);
}

fn for_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    let is_await = p.eat(AWAIT_KW);
    p.expect(L_PAREN);
    if !p.at(SEMICOLON) {
        let context = p.context.with(Context::NO_IN, true);
        p.with_context(context, |p| {
            if at_for_declaration(p) {
                let declaration = p.start();
                decls::var_decl(p, declaration, true);
            } else {
                exprs::expr(p);
            }
        });
    }
    let of = if is_await { p.expect(OF_KW) } else { p.eat(OF_KW) };
    let kind = if of {
        exprs::assign_allow_in(p);
        FOR_OF_STMT
    } else if p.eat(IN_KW) {
        exprs::expr_allow_in(p);
        FOR_IN_STMT
    } else {
        p.expect(SEMICOLON);
        if !p.at(SEMICOLON) && !p.at(R_PAREN) {
            exprs::expr_allow_in(p);
        }
        p.expect(SEMICOLON);
        if !p.at(R_PAREN) {
            exprs::expr_allow_in(p);
        }
        FOR_STMT
    };
    p.expect(R_PAREN);
    sub_statement(p);
    m.complete(p, kind);
}

/// In the head of a `for`: whether a declaration starts. `using of` declares `of` only
/// before `=`, `;` or `:`; otherwise it starts a loop over `using`.
fn at_for_declaration(p: &mut P<'_, '_>) -> bool {
    match p.current() {
        VAR_KW | LET_KW | CONST_KW => true,
        USING_KW if p.nth_at(1, OF_KW) => matches!(p.nth(2), EQ | SEMICOLON | COLON),
        USING_KW => decls::using_ahead(p, 0),
        AWAIT_KW => p.nth_at(1, USING_KW) && decls::using_ahead(p, 1),
        _ => false,
    }
}

/// `break` and `continue`, with a label on the same line.
fn jump(p: &mut P<'_, '_>) {
    let kind = if p.at(BREAK_KW) { BREAK_STMT } else { CONTINUE_STMT };
    let m = p.start();
    p.bump();
    if !p.can_insert_semicolon() && !p.at(SEMICOLON) {
        if p.at_identifier() {
            p.bump_node(NAME_REF);
        } else {
            p.error_identifier();
        }
    }
    p.semicolon();
    m.complete(p, kind);
}

fn switch_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    condition(p);
    if p.expect(L_BRACE) {
        while !p.at(R_BRACE) && !p.at_eof() {
            let clause = p.start();
            let kind = match p.current() {
                CASE_KW => {
                    p.bump();
                    exprs::expr_allow_in(p);
                    CASE_CLAUSE
                }
                DEFAULT_KW => {
                    p.bump();
                    DEFAULT_CLAUSE
                }
                _ => {
                    clause.abandon(p);
                    if p.at_list_stop() && !p.at(SEMICOLON) {
                        break;
                    }
                    p.error_and_skip("`case` or `default` expected", TokenSet::EMPTY);
                    continue;
                }
            };
            p.expect(COLON);
            statements(p, End::Clause);
            clause.complete(p, kind);
        }
        p.expect(R_BRACE);
    }
    m.complete(p, SWITCH_STMT);
}

/// `try`, with `catch`, `finally` or both. A `catch` or `finally` without `try` is parsed
/// as a try statement with the `try` part missing.
fn try_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.expect(TRY_KW) || p.at(L_BRACE) {
        block(p);
    }
    let has_catch = p.at(CATCH_KW);
    if has_catch {
        let clause = p.start();
        p.bump();
        if p.eat(L_PAREN) {
            let declarator = p.start();
            decls::binding(p);
            super::types::type_annotation_opt(p);
            if p.eat(EQ) {
                decls::initializer_value(p);
            }
            declarator.complete(p, DECLARATOR);
            p.expect(R_PAREN);
        }
        block(p);
        clause.complete(p, CATCH_CLAUSE);
    }
    if !has_catch || p.at(FINALLY_KW) {
        let clause = p.start();
        if p.expect(FINALLY_KW) {
            block(p);
        }
        clause.complete(p, FINALLY_CLAUSE);
    }
    m.complete(p, TRY_STMT);
}
