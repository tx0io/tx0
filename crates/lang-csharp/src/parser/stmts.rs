//! Statements.

use tx0_syntax::TokenSet;

use super::lookahead::{Mode, Shape};
use super::{Done, Marker, P, decls, exprs, patterns, types};
use crate::kind::contextual::{ASYNC, SCOPED, WHEN};
use crate::kind::*;

/// `'{' Stmt* '}'`.
pub(super) fn block(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    let indent = p.line_indent();
    if !p.expect(L_BRACE) {
        return m.complete(p, BLOCK);
    }
    let mut indented = false;
    while !p.at(R_BRACE) && !p.at_eof() {
        if p.at_block_end(indent, &mut indented) {
            break;
        }
        statement_or_skip(p);
    }
    p.expect(R_BRACE);
    m.complete(p, BLOCK)
}

/// A statement, or an error over the current token if none starts there.
fn statement_or_skip(p: &mut P<'_, '_>) {
    let before = p.pos();
    statement(p);
    if p.pos() == before {
        p.error_and_skip("statement expected", TokenSet::EMPTY);
    }
}

/// One statement.
pub(super) fn statement(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let done = statement_inner(p);
    p.leave();
    done
}

#[allow(clippy::too_many_lines, reason = "one arm per kind of statement, which reads best in one piece")]
fn statement_inner(p: &mut P<'_, '_>) -> Option<Done> {
    let done = match p.current() {
        L_BRACE => block(p),
        SEMICOLON => p.bump_node(EMPTY_STMT),
        IF_KW => if_stmt(p),
        WHILE_KW => {
            let m = p.start();
            p.bump();
            condition(p);
            embedded(p);
            m.complete(p, WHILE_STMT)
        }
        DO_KW => {
            let m = p.start();
            p.bump();
            embedded(p);
            p.expect(WHILE_KW);
            condition(p);
            p.expect(SEMICOLON);
            m.complete(p, DO_STMT)
        }
        FOR_KW => for_stmt(p),
        FOREACH_KW => {
            let m = p.start();
            foreach_stmt(p, m)
        }
        SWITCH_KW => switch_stmt(p),
        BREAK_KW => keyword_stmt(p, BREAK_STMT, false),
        CONTINUE_KW => keyword_stmt(p, CONTINUE_STMT, false),
        RETURN_KW => keyword_stmt(p, RETURN_STMT, true),
        THROW_KW => keyword_stmt(p, THROW_STMT, true),
        GOTO_KW => {
            let m = p.start();
            p.bump();
            if p.eat(CASE_KW) {
                exprs::expr(p);
            } else if !p.eat(DEFAULT_KW) {
                p.expect(IDENT);
            }
            p.expect(SEMICOLON);
            m.complete(p, GOTO_STMT)
        }
        TRY_KW => try_stmt(p),
        CHECKED_KW | UNCHECKED_KW if p.nth_at(1, L_BRACE) => {
            let m = p.start();
            p.bump();
            block(p);
            m.complete(p, CHECKED_STMT)
        }
        UNSAFE_KW if p.nth_at(1, L_BRACE) => {
            let m = p.start();
            p.bump();
            block(p);
            m.complete(p, UNSAFE_STMT)
        }
        LOCK_KW => {
            let m = p.start();
            p.bump();
            condition(p);
            embedded(p);
            m.complete(p, LOCK_STMT)
        }
        FIXED_KW => {
            let m = p.start();
            p.bump();
            p.expect(L_PAREN);
            let decl = p.start();
            local_decl_rest(p, decl, false);
            p.expect(R_PAREN);
            embedded(p);
            m.complete(p, FIXED_STMT)
        }
        USING_KW => {
            let m = p.start();
            using(p, m)
        }
        IDENT if p.at_await_statement() => {
            let m = p.start();
            p.bump();
            if p.at(FOREACH_KW) { foreach_stmt(p, m) } else { using(p, m) }
        }
        IDENT if p.at_yield() => {
            let m = p.start();
            p.bump();
            if p.eat(RETURN_KW) {
                exprs::expr(p);
            } else {
                p.bump();
            }
            p.expect(SEMICOLON);
            m.complete(p, YIELD_STMT)
        }
        IDENT if p.nth_at(1, COLON) => {
            let m = p.start();
            p.bump_node(NAME);
            p.bump();
            if !p.at(R_BRACE) {
                embedded(p);
            }
            m.complete(p, LABELED_STMT)
        }
        L_BRACK
            if p.closer(p.pos())
                .is_some_and(|c| p.modifier_follows(c + 1) || p.kind_at(c + 1) == L_BRACK) =>
        {
            // Attributes on a local function.
            let m = p.start();
            local_modifiers(p);
            match p.statement_shape(false) {
                Shape::Decl => local_decl_rest(p, m, true),
                _ => local_function_rest(p, m),
            }
        }
        _ => match p.statement_shape(false) {
            Shape::Decl => {
                let m = p.start();
                local_modifiers(p);
                local_decl_rest(p, m, true)
            }
            Shape::Function => {
                let m = p.start();
                local_modifiers(p);
                local_function_rest(p, m)
            }
            Shape::Other => return expr_stmt(p),
        },
    };
    Some(done)
}

/// A statement inside another, as the body of `if` or `while`.
fn embedded(p: &mut P<'_, '_>) {
    let before = p.pos();
    statement(p);
    if p.pos() == before {
        p.error("statement expected");
    }
}

/// `'(' Expr ')'`.
fn condition(p: &mut P<'_, '_>) {
    p.expect(L_PAREN);
    exprs::nested_expr(p);
    p.expect(R_PAREN);
}

fn expr_stmt(p: &mut P<'_, '_>) -> Option<Done> {
    let m = p.start();
    let before = p.pos();
    exprs::expr(p);
    if p.pos() == before {
        m.abandon(p);
        return None;
    }
    p.expect(SEMICOLON);
    Some(m.complete(p, EXPR_STMT))
}

/// `break;`, `continue;`, and `return` and `throw` with an optional expression.
fn keyword_stmt(p: &mut P<'_, '_>, kind: tx0_syntax::SyntaxKind, value: bool) -> Done {
    let m = p.start();
    p.bump();
    if value && !p.at(SEMICOLON) {
        exprs::expr(p);
    }
    p.expect(SEMICOLON);
    m.complete(p, kind)
}

/// `if`, with chains of `else if` read in a loop, so that a long chain does not count as
/// nesting.
fn if_stmt(p: &mut P<'_, '_>) -> Done {
    let mut open = Vec::new();
    loop {
        open.push(p.start());
        p.bump();
        condition(p);
        embedded(p);
        if p.eat(ELSE_KW) {
            if p.at(IF_KW) {
                continue;
            }
            embedded(p);
        }
        break;
    }
    let mut done = None;
    while let Some(m) = open.pop() {
        done = Some(m.complete(p, IF_STMT));
    }
    done.expect("an if statement was opened")
}

fn for_stmt(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    p.expect(L_PAREN);
    if !p.at(SEMICOLON) {
        if p.statement_shape(false) == Shape::Decl {
            let decl = p.start();
            local_modifiers(p);
            local_decl_rest(p, decl, false);
        } else {
            expr_list(p, FOR_INIT);
        }
    }
    p.expect(SEMICOLON);
    if !p.at(SEMICOLON) {
        exprs::nested_expr(p);
    }
    p.expect(SEMICOLON);
    if !p.at(R_PAREN) {
        expr_list(p, FOR_UPDATE);
    }
    p.expect(R_PAREN);
    embedded(p);
    m.complete(p, FOR_STMT)
}

fn expr_list(p: &mut P<'_, '_>, kind: tx0_syntax::SyntaxKind) {
    let m = p.start();
    loop {
        exprs::nested_expr(p);
        if !p.eat(COMMA) {
            break;
        }
    }
    m.complete(p, kind);
}

/// `foreach (Type name in expr) stmt`, from `foreach`, with `await` already consumed.
fn foreach_stmt(p: &mut P<'_, '_>, m: Marker) -> Done {
    p.expect(FOREACH_KW);
    p.expect(L_PAREN);
    if p.statement_shape(true) == Shape::Decl {
        types::ty(p, Mode::Decl);
        exprs::name(p);
    } else {
        exprs::nested_expr(p);
    }
    p.expect(IN_KW);
    exprs::nested_expr(p);
    p.expect(R_PAREN);
    embedded(p);
    m.complete(p, FOREACH_STMT)
}

/// `using (...) stmt` or `using T x = ...;`, from `using`, with `await` already consumed.
fn using(p: &mut P<'_, '_>, m: Marker) -> Done {
    p.expect(USING_KW);
    if p.eat(L_PAREN) {
        if p.statement_shape(false) == Shape::Decl {
            let decl = p.start();
            local_decl_rest(p, decl, false);
        } else {
            exprs::nested_expr(p);
        }
        p.expect(R_PAREN);
        embedded(p);
        return m.complete(p, USING_STMT);
    }
    local_modifiers(p);
    local_decl_rest(p, m, true)
}

fn switch_stmt(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    exprs::nested_expr(p);
    let indent = p.line_indent();
    if p.expect(L_BRACE) {
        let mut indented = false;
        while !p.at(R_BRACE) && !p.at_eof() {
            if p.at_block_end(indent, &mut indented) {
                break;
            }
            if at_label(p) {
                switch_section(p);
            } else {
                p.error_and_skip("`case` or `default` expected", TokenSet::EMPTY);
            }
        }
        p.expect(R_BRACE);
    }
    m.complete(p, SWITCH_STMT)
}

fn at_label(p: &P<'_, '_>) -> bool {
    p.at(CASE_KW) || (p.at(DEFAULT_KW) && p.nth_at(1, COLON))
}

fn switch_section(p: &mut P<'_, '_>) {
    let m = p.start();
    while at_label(p) {
        let label = p.start();
        if p.at(DEFAULT_KW) {
            p.bump_n(2);
            label.complete(p, DEFAULT_LABEL);
            continue;
        }
        p.bump();
        patterns::pattern(p);
        if p.at_contextual(WHEN) {
            exprs::when_clause(p);
        }
        p.expect(COLON);
        label.complete(p, CASE_LABEL);
    }
    while !at_label(p) && !p.at(R_BRACE) && !p.at_eof() {
        if p.tokens.unbalanced && p.at_item_start() {
            break;
        }
        statement_or_skip(p);
    }
    m.complete(p, SWITCH_SECTION);
}

fn try_stmt(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    block(p);
    while p.at(CATCH_KW) {
        let clause = p.start();
        p.bump();
        if p.at(L_PAREN) {
            let decl = p.start();
            p.bump();
            types::ty(p, Mode::Decl);
            if p.at(IDENT) {
                p.bump_node(NAME);
            }
            p.expect(R_PAREN);
            decl.complete(p, CATCH_DECL);
        }
        if p.at_contextual(WHEN) {
            let filter = p.start();
            p.bump();
            condition(p);
            filter.complete(p, CATCH_FILTER);
        }
        block(p);
        clause.complete(p, CATCH_CLAUSE);
    }
    if p.at(FINALLY_KW) {
        let clause = p.start();
        p.bump();
        block(p);
        clause.complete(p, FINALLY_CLAUSE);
    }
    m.complete(p, TRY_STMT)
}

/// The modifiers of a local declaration or function, with attributes.
fn local_modifiers(p: &mut P<'_, '_>) {
    let m = p.start();
    let mut any = false;
    loop {
        match p.current() {
            L_BRACK => decls::attribute_list(p),
            STATIC_KW | CONST_KW | VOLATILE_KW | UNSAFE_KW | EXTERN_KW => p.bump(),
            IDENT if matches!(p.nth_contextual(0), ASYNC | SCOPED) && p.modifier_follows(p.pos() + 1) => {
                p.bump();
            }
            _ => break,
        }
        any = true;
    }
    if any {
        m.complete(p, MODIFIERS);
    } else {
        m.abandon(p);
    }
}

/// The type and declarators of a local declaration, after its modifiers.
pub(super) fn local_decl_rest(p: &mut P<'_, '_>, m: Marker, semicolon: bool) -> Done {
    types::ty(p, Mode::Decl);
    loop {
        decls::var_declarator(p);
        if !p.eat(COMMA) {
            break;
        }
    }
    if semicolon {
        p.expect(SEMICOLON);
    }
    m.complete(p, LOCAL_DECL)
}

fn local_function_rest(p: &mut P<'_, '_>, m: Marker) -> Done {
    types::ty(p, Mode::Decl);
    exprs::name(p);
    if p.at(LT) {
        decls::type_params(p);
    }
    decls::param_list(p);
    decls::constraints(p);
    decls::body(p);
    m.complete(p, LOCAL_FUNCTION)
}
