//! Statements, inline HTML and the alternative syntax of control structures.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::{P, decls, exprs, types};
use crate::kind::*;

/// The end keywords of the alternative syntax and the other tokens that end a list of
/// statements in it.
const ALT_ENDS: TokenSet = TokenSet::new(&[
    ELSEIF_KW,
    ELSE_KW,
    ENDIF_KW,
    ENDWHILE_KW,
    ENDFOR_KW,
    ENDFOREACH_KW,
    ENDSWITCH_KW,
    ENDDECLARE_KW,
    CASE_KW,
    DEFAULT_KW,
]);

pub(super) fn source_file(p: &mut P<'_, '_>) {
    while !p.at_eof() {
        let before = p.pos();
        if p.at(R_BRACE) || p.at_set(ALT_ENDS) {
            p.error_and_skip("unexpected token", TokenSet::EMPTY);
            continue;
        }
        statement(p);
        if p.pos() == before {
            p.error_and_skip("unexpected token", TokenSet::EMPTY);
        }
    }
}

/// Statements up to a token in `stop`, a `}` or the end of the file.
fn statements_until(p: &mut P<'_, '_>, stop: TokenSet) {
    loop {
        if p.at_eof() || p.at(R_BRACE) || p.at_set(stop) || p.at_item_start() {
            return;
        }
        let before = p.pos();
        statement(p);
        if p.pos() == before {
            p.error_and_skip("unexpected token", TokenSet::EMPTY);
        }
    }
}

/// One statement or declaration.
pub(super) fn statement(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    statement_inner(p);
    p.leave();
}

#[allow(clippy::too_many_lines)]
fn statement_inner(p: &mut P<'_, '_>) {
    match p.current() {
        INLINE_HTML => {
            let m = p.start();
            p.bump();
            p.eat(OPEN_TAG);
            m.complete(p, INLINE_HTML_STMT);
        }
        OPEN_TAG => {
            let m = p.start();
            p.bump();
            m.complete(p, INLINE_HTML_STMT);
        }
        OPEN_TAG_ECHO | ECHO_KW => {
            let m = p.start();
            p.bump();
            expr_list(p);
            p.expect_end();
            m.complete(p, ECHO_STMT);
        }
        SEMICOLON | CLOSE_TAG => {
            let m = p.start();
            p.bump();
            m.complete(p, EMPTY_STMT);
        }
        L_BRACE => block(p),
        IF_KW => if_stmt(p),
        WHILE_KW => {
            let m = p.start();
            p.bump();
            paren_condition(p);
            body(p, ENDWHILE_KW);
            m.complete(p, WHILE_STMT);
        }
        DO_KW => {
            let m = p.start();
            p.bump();
            statement(p);
            p.expect(WHILE_KW);
            paren_condition(p);
            p.expect_end();
            m.complete(p, DO_STMT);
        }
        FOR_KW => for_stmt(p),
        FOREACH_KW => foreach_stmt(p),
        SWITCH_KW => switch_stmt(p),
        BREAK_KW | CONTINUE_KW | RETURN_KW => {
            let kind = match p.current() {
                BREAK_KW => BREAK_STMT,
                CONTINUE_KW => CONTINUE_STMT,
                _ => RETURN_STMT,
            };
            let m = p.start();
            p.bump();
            if !p.at_end() && exprs::at_expr_start(p) {
                exprs::expr(p);
            }
            p.expect_end();
            m.complete(p, kind);
        }
        GLOBAL_KW => {
            let m = p.start();
            p.bump();
            loop {
                exprs::simple_variable(p);
                if !p.eat(COMMA) {
                    break;
                }
            }
            p.expect_end();
            m.complete(p, GLOBAL_STMT);
        }
        STATIC_KW if p.nth_at(1, VAR_NAME) => {
            let m = p.start();
            p.bump();
            loop {
                let v = p.start();
                exprs::simple_variable(p);
                if p.eat(EQ) {
                    exprs::expr(p);
                }
                v.complete(p, STATIC_VAR);
                if !p.eat(COMMA) {
                    break;
                }
            }
            p.expect_end();
            m.complete(p, STATIC_STMT);
        }
        UNSET_KW => {
            let m = p.start();
            p.bump();
            p.nonempty_comma_list(L_PAREN, R_PAREN, "expected a variable", |p| exprs::expr(p).is_some());
            p.expect_end();
            m.complete(p, UNSET_STMT);
        }
        TRY_KW => try_stmt(p),
        GOTO_KW => {
            let m = p.start();
            p.bump();
            decls::name(p);
            p.expect_end();
            m.complete(p, GOTO_STMT);
        }
        DECLARE_KW => declare_stmt(p),
        HALT_COMPILER_KW => {
            let m = p.start();
            p.bump();
            p.expect(L_PAREN);
            p.expect(R_PAREN);
            p.expect_end();
            p.eat(INLINE_HTML);
            m.complete(p, HALT_STMT);
        }
        NAMESPACE_KW => namespace_decl(p),
        USE_KW => use_decl(p),
        CONST_KW => decls::const_decl(p),
        FUNCTION_KW if !is_closure(p, 1) => decls::function_decl(p),
        CLASS_KW | INTERFACE_KW | TRAIT_KW => decls::type_decl(p),
        ABSTRACT_KW | FINAL_KW | READONLY_KW
            if matches!(p.nth(1), CLASS_KW | ABSTRACT_KW | FINAL_KW | READONLY_KW) =>
        {
            decls::type_decl(p);
        }
        IDENT if decls::at_enum(p, 0) => decls::type_decl(p),
        ATTR_OPEN => attributed(p),
        IDENT if p.nth_at(1, COLON) => {
            let m = p.start();
            decls::name(p);
            p.bump();
            m.complete(p, LABEL_STMT);
        }
        _ if exprs::at_expr_start(p) => {
            let m = p.start();
            exprs::expr(p);
            p.expect_end();
            m.complete(p, EXPR_STMT);
        }
        _ => p.error_and_skip("expected a statement", TokenSet::new(&[R_BRACE])),
    }
}

/// Whether the `function` or `fn` at `n` is followed by a parameter list, which makes it
/// a closure rather than a declaration.
fn is_closure(p: &P<'_, '_>, n: usize) -> bool {
    p.nth_at(n, L_PAREN) || p.nth_at(n, AMP) && p.nth_at(n + 1, L_PAREN)
}

/// A statement that starts with attributes: a declaration, or an expression with a
/// closure.
fn attributed(p: &mut P<'_, '_>) {
    // Find the token after the attributes. Their tokens are looked at once more here,
    // which keeps the work linear.
    let mut n = 0;
    let mut depth = 0usize;
    loop {
        match p.nth(n) {
            ATTR_OPEN | L_BRACK | L_PAREN | L_BRACE => depth += 1,
            R_BRACK | R_PAREN | R_BRACE => depth = depth.saturating_sub(1),
            SyntaxKind::EOF => break,
            _ if depth == 0 => break,
            _ => {}
        }
        n += 1;
    }
    match p.nth(n) {
        FUNCTION_KW if !is_closure(p, n + 1) => decls::function_decl(p),
        CLASS_KW | INTERFACE_KW | TRAIT_KW | ABSTRACT_KW | FINAL_KW | READONLY_KW => decls::type_decl(p),
        IDENT if decls::at_enum(p, n) => decls::type_decl(p),
        CONST_KW => decls::const_decl(p),
        _ => {
            let m = p.start();
            exprs::expr(p);
            p.expect_end();
            m.complete(p, EXPR_STMT);
        }
    }
}

/// Expressions separated by commas, as after `echo`.
fn expr_list(p: &mut P<'_, '_>) {
    loop {
        exprs::expr(p);
        if !p.eat(COMMA) {
            break;
        }
    }
}

pub(super) fn block(p: &mut P<'_, '_>) {
    let m = p.start();
    if !p.expect(L_BRACE) {
        m.abandon(p);
        return;
    }
    statements_until(p, TokenSet::EMPTY);
    p.expect(R_BRACE);
    m.complete(p, BLOCK);
}

fn paren_condition(p: &mut P<'_, '_>) {
    p.expect(L_PAREN);
    exprs::expr(p);
    p.expect(R_PAREN);
}

/// The body of a loop or `declare`: a statement, or a colon block that ends with `end`
/// and `;`.
fn body(p: &mut P<'_, '_>, end: SyntaxKind) {
    if p.at(COLON) {
        colon_block(p);
        p.expect(end);
        p.expect_end();
    } else {
        statement(p);
    }
}

/// `:` and the statements after it, in the alternative syntax.
fn colon_block(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    statements_until(p, ALT_ENDS);
    m.complete(p, COLON_BLOCK);
}

fn if_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    paren_condition(p);
    let alternative = p.at(COLON);
    if_body(p, alternative);
    while p.at(ELSEIF_KW) {
        let clause = p.start();
        p.bump();
        paren_condition(p);
        if_body(p, alternative);
        clause.complete(p, ELSEIF_CLAUSE);
    }
    if p.at(ELSE_KW) {
        let clause = p.start();
        p.bump();
        if_body(p, alternative);
        clause.complete(p, ELSE_CLAUSE);
    }
    if alternative {
        p.expect(ENDIF_KW);
        p.expect_end();
    }
    m.complete(p, IF_STMT);
}

fn if_body(p: &mut P<'_, '_>, alternative: bool) {
    if alternative && p.at(COLON) {
        colon_block(p);
    } else if alternative {
        p.expect(COLON);
    } else {
        statement(p);
    }
}

fn for_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    p.expect(L_PAREN);
    for_part(p, FOR_INIT, SEMICOLON);
    p.expect(SEMICOLON);
    for_part(p, FOR_COND, SEMICOLON);
    p.expect(SEMICOLON);
    for_part(p, FOR_UPDATE, R_PAREN);
    p.expect(R_PAREN);
    body(p, ENDFOR_KW);
    m.complete(p, FOR_STMT);
}

fn for_part(p: &mut P<'_, '_>, kind: SyntaxKind, end: SyntaxKind) {
    if p.at(end) || !exprs::at_expr_start(p) {
        return;
    }
    let m = p.start();
    expr_list(p);
    m.complete(p, kind);
}

fn foreach_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    p.expect(L_PAREN);
    exprs::expr(p);
    p.expect(AS_KW);
    p.eat(AMP);
    exprs::expr(p);
    if p.eat(FAT_ARROW) {
        p.eat(AMP);
        exprs::expr(p);
    }
    p.expect(R_PAREN);
    body(p, ENDFOREACH_KW);
    m.complete(p, FOREACH_STMT);
}

fn switch_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    paren_condition(p);
    let b = p.start();
    let close = if p.eat(COLON) {
        ENDSWITCH_KW
    } else {
        p.expect(L_BRACE);
        R_BRACE
    };
    // `;` or a closing tag may come first, as in `switch ($x): ?>`, and the tags around
    // nothing but a line break.
    while p.eat(SEMICOLON) || p.eat(CLOSE_TAG) || p.eat(OPEN_TAG) {}
    loop {
        if p.at(CASE_KW) || p.at(DEFAULT_KW) {
            case_clause(p);
        } else if p.at(close) || p.at_eof() || p.at(R_BRACE) || p.at_item_start() {
            break;
        } else {
            p.error_and_skip("expected `case` or `default`", TokenSet::EMPTY);
        }
    }
    p.expect(close);
    if close == ENDSWITCH_KW {
        p.expect_end();
    }
    b.complete(p, SWITCH_BODY);
    m.complete(p, SWITCH_STMT);
}

fn case_clause(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.eat(CASE_KW) {
        exprs::expr(p);
    } else {
        p.bump();
    }
    if !p.eat(COLON) && !p.eat(SEMICOLON) {
        p.error("expected `:`");
    }
    statements_until(p, TokenSet::new(&[CASE_KW, DEFAULT_KW, ENDSWITCH_KW]));
    m.complete(p, CASE_CLAUSE);
}

fn try_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    block(p);
    let mut handled = false;
    while p.at(CATCH_KW) {
        handled = true;
        let c = p.start();
        p.bump();
        p.expect(L_PAREN);
        types::named_type(p);
        while p.eat(PIPE) {
            types::named_type(p);
        }
        if p.at(VAR_NAME) {
            p.bump_node(VARIABLE);
        }
        p.expect(R_PAREN);
        block(p);
        c.complete(p, CATCH_CLAUSE);
    }
    if p.at(FINALLY_KW) {
        handled = true;
        let f = p.start();
        p.bump();
        block(p);
        f.complete(p, FINALLY_CLAUSE);
    }
    if !handled {
        p.error("expected `catch` or `finally`");
    }
    m.complete(p, TRY_STMT);
}

fn declare_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    p.comma_list(L_PAREN, R_PAREN, |p| {
        let item = p.start();
        if p.at_set(NAME_LIKE) {
            p.bump();
        } else {
            p.error("expected a name");
        }
        p.expect(EQ);
        exprs::expr(p);
        item.complete(p, DECLARE_ITEM);
        true
    });
    if p.at_end() {
        p.expect_end();
    } else {
        body(p, ENDDECLARE_KW);
    }
    m.complete(p, DECLARE_STMT);
}

fn namespace_decl(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.at(QUALIFIED_NAME) || p.at_set(NAME_LIKE) {
        p.bump();
    }
    if p.at(L_BRACE) {
        let b = p.start();
        p.bump();
        statements_until(p, TokenSet::EMPTY);
        p.expect(R_BRACE);
        b.complete(p, NAMESPACE_BODY);
    } else {
        p.expect_end();
    }
    m.complete(p, NAMESPACE_DECL);
}

fn use_decl(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.at(FUNCTION_KW) || p.at(CONST_KW) {
        p.bump();
    }
    loop {
        use_item(p);
        if !p.eat(COMMA) {
            break;
        }
    }
    p.expect_end();
    m.complete(p, USE_DECL);
}

fn use_item(p: &mut P<'_, '_>) -> bool {
    let m = p.start();
    if p.at(FUNCTION_KW) || p.at(CONST_KW) {
        p.bump();
    }
    if p.at(QUALIFIED_NAME) || p.at_set(NAME_LIKE) {
        p.bump();
    } else {
        p.error("expected a name");
        m.abandon(p);
        return false;
    }
    if p.at(BACKSLASH) && p.nth_at(1, L_BRACE) {
        p.bump();
        p.comma_list(L_BRACE, R_BRACE, use_item);
        m.complete(p, USE_GROUP);
        return true;
    }
    if p.eat(AS_KW) {
        decls::name(p);
    }
    m.complete(p, USE_ITEM);
    true
}
