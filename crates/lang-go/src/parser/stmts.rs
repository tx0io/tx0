//! Blocks and statements.

use tx0_syntax::{CompletedMarker, Parser, TokenSet};

use super::exprs::{self, Restriction};
use super::{at_item_start, at_outdented_decl, decls, enter, error_bump, separator, types};
use crate::kind::*;

pub(super) fn block(p: &mut Parser<'_>) {
    if !enter(p) {
        return;
    }
    let m = p.start();
    p.expect(L_BRACE);
    statements(p, false);
    p.expect(R_BRACE);
    m.complete(p, BLOCK);
    p.leave();
}

/// Statements up to the closing brace, or up to the next clause inside `switch` and
/// `select`.
fn statements(p: &mut Parser<'_>, in_clause: bool) {
    let end =
        if in_clause { TokenSet::new(&[R_BRACE, CASE_KW, DEFAULT_KW]) } else { TokenSet::new(&[R_BRACE]) };
    let mut indented = false;
    while !p.at_set(end) && !p.at_eof() && !at_item_start(p) {
        if p.eat(SEMICOLON) {
            continue;
        }
        if at_outdented_decl(p, &mut indented) {
            break;
        }
        let before = p.position();
        statement(p);
        if p.position() == before {
            error_bump(p, "expected statement", end.union(TokenSet::new(&[SEMICOLON])));
        } else {
            separator(p, end);
        }
    }
}

fn statement(p: &mut Parser<'_>) {
    match p.current() {
        CONST_KW | VAR_KW | TYPE_KW => decls::decl(p),
        GO_KW => keyword_and_expr(p, GO_STMT),
        DEFER_KW => keyword_and_expr(p, DEFER_STMT),
        RETURN_KW => {
            let m = p.start();
            p.bump();
            if exprs::at_expr_start(p) {
                exprs::expr_list(p, Restriction::None);
            }
            m.complete(p, RETURN_STMT);
        }
        BREAK_KW | CONTINUE_KW => {
            let kind = if p.at(BREAK_KW) { BREAK_STMT } else { CONTINUE_STMT };
            let m = p.start();
            p.bump();
            p.eat(IDENT);
            m.complete(p, kind);
        }
        GOTO_KW => {
            let m = p.start();
            p.bump();
            p.expect(IDENT);
            m.complete(p, GOTO_STMT);
        }
        FALLTHROUGH_KW => {
            let m = p.start();
            p.bump();
            m.complete(p, FALLTHROUGH_STMT);
        }
        L_BRACE => block(p),
        IF_KW => if_stmt(p),
        SWITCH_KW => switch_stmt(p),
        SELECT_KW => select_stmt(p),
        FOR_KW => for_stmt(p),
        IDENT if p.nth_at(1, COLON) => {
            let m = p.start();
            p.bump();
            p.bump();
            if !p.at(R_BRACE) && !p.at(SEMICOLON) && enter(p) {
                statement(p);
                p.leave();
            }
            m.complete(p, LABELED_STMT);
        }
        _ if exprs::at_expr_start(p) => {
            simple_stmt(p, Restriction::None, false);
        }
        _ => {}
    }
}

fn keyword_and_expr(p: &mut Parser<'_>, kind: tx0_syntax::SyntaxKind) {
    let m = p.start();
    p.bump();
    exprs::expr(p, Restriction::None);
    m.complete(p, kind);
}

/// An expression statement, send, increment or decrement, assignment or short variable
/// declaration, or, in a `for` header with `range_ok`, a range clause.
fn simple_stmt(p: &mut Parser<'_>, r: Restriction, range_ok: bool) -> Option<CompletedMarker> {
    let m = p.start();
    if range_ok && p.eat(RANGE_KW) {
        exprs::expr(p, r);
        return Some(m.complete(p, RANGE_CLAUSE));
    }
    let Some(first) = exprs::expr(p, r) else {
        m.abandon(p);
        return None;
    };
    let mut lhs_len = 1;
    let lhs_list = p.at(COMMA).then(|| {
        let list = first.precede(p);
        while p.eat(COMMA) {
            exprs::expr(p, r);
            lhs_len += 1;
        }
        list.complete(p, EXPR_LIST)
    });
    let kind = match p.current() {
        COLON_EQ | EQ | PLUS_EQ | MINUS_EQ | STAR_EQ | SLASH_EQ | PERCENT_EQ | AMP_EQ | PIPE_EQ
        | CARET_EQ | SHL_EQ | SHR_EQ | AMP_CARET_EQ => {
            if lhs_list.is_none() {
                first.precede(p).complete(p, EXPR_LIST);
            }
            let define = p.at(COLON_EQ);
            let plain = define || p.at(EQ);
            p.bump();
            if range_ok && plain && p.at(RANGE_KW) {
                if lhs_len > 2 {
                    p.error("a range clause assigns at most two values");
                }
                p.bump();
                exprs::expr(p, r);
                return Some(m.complete(p, RANGE_CLAUSE));
            }
            exprs::expr_list(p, r);
            if define { SHORT_VAR_DECL } else { ASSIGN_STMT }
        }
        ARROW if lhs_list.is_none() => {
            p.bump();
            exprs::expr(p, r);
            SEND_STMT
        }
        PLUS_PLUS | MINUS_MINUS if lhs_list.is_none() => {
            p.bump();
            INC_DEC_STMT
        }
        _ => {
            if lhs_list.is_some() {
                p.error("expected `=` or `:=`");
            }
            EXPR_STMT
        }
    };
    Some(m.complete(p, kind))
}

/// `if` statements, with chains of `else if` parsed in a loop rather than by recursion.
fn if_stmt(p: &mut Parser<'_>) {
    let mut outer = Vec::new();
    loop {
        let m = p.start();
        p.bump();
        if_header(p);
        block(p);
        if p.eat(ELSE_KW) {
            if p.at(IF_KW) {
                outer.push(m);
                continue;
            }
            if p.at(L_BRACE) {
                block(p);
            } else {
                p.error("expected `if` or block after `else`");
            }
        }
        m.complete(p, IF_STMT);
        break;
    }
    while let Some(m) = outer.pop() {
        m.complete(p, IF_STMT);
    }
}

fn if_header(p: &mut Parser<'_>) {
    if p.at(L_BRACE) {
        p.error("expected condition");
        return;
    }
    let init = if p.at(SEMICOLON) { None } else { simple_stmt(p, Restriction::Header, false) };
    if p.eat(SEMICOLON) {
        if p.at(L_BRACE) {
            p.error("expected condition");
        } else {
            exprs::expr(p, Restriction::Header);
        }
    } else if let Some(init) = init {
        condition(p, init);
    }
}

/// Turns a statement in a header into the condition it must be.
fn condition(p: &mut Parser<'_>, stmt: CompletedMarker) {
    if stmt.kind() == EXPR_STMT {
        stmt.dissolve(p);
    } else {
        p.error("expected condition, found statement");
    }
}

fn switch_stmt(p: &mut Parser<'_>) {
    let m = p.start();
    p.bump();
    let mut type_switch = false;
    if !p.at(L_BRACE) {
        let mut guard = if p.at(SEMICOLON) { None } else { simple_stmt(p, Restriction::Header, false) };
        type_switch = guard.is_some() && ends_with_type_guard(p);
        if p.eat(SEMICOLON) && !p.at(L_BRACE) {
            guard = simple_stmt(p, Restriction::Header, false);
            type_switch = guard.is_some() && ends_with_type_guard(p);
        }
        if let Some(guard) = guard.filter(|guard| !type_switch && guard.kind() == EXPR_STMT) {
            guard.dissolve(p);
        }
    }
    clauses(p, |p| {
        let m = p.start();
        if p.eat(CASE_KW) {
            if type_switch {
                let list = p.start();
                types::type_(p);
                while p.eat(COMMA) {
                    types::type_(p);
                }
                list.complete(p, TYPE_LIST);
            } else {
                exprs::expr_list(p, Restriction::None);
            }
        } else {
            p.bump();
        }
        p.expect(COLON);
        statements(p, true);
        m.complete(p, CASE_CLAUSE);
    });
    m.complete(p, if type_switch { TYPE_SWITCH_STMT } else { SWITCH_STMT });
}

/// Whether the statement just parsed ends in `.(type)`, which makes a switch a type
/// switch.
fn ends_with_type_guard(p: &Parser<'_>) -> bool {
    p.prev(1) == R_PAREN && p.prev(2) == TYPE_KW
}

fn select_stmt(p: &mut Parser<'_>) {
    let m = p.start();
    p.bump();
    clauses(p, |p| {
        let m = p.start();
        if p.eat(CASE_KW) {
            if simple_stmt(p, Restriction::None, false).is_none() {
                p.error("expected send or receive");
            }
        } else {
            p.bump();
        }
        p.expect(COLON);
        statements(p, true);
        m.complete(p, COMM_CLAUSE);
    });
    m.complete(p, SELECT_STMT);
}

/// The body of `switch` and `select`: clauses that start at `case` or `default`.
fn clauses(p: &mut Parser<'_>, mut clause: impl FnMut(&mut Parser<'_>)) {
    p.expect(L_BRACE);
    while !p.at(R_BRACE) && !p.at_eof() && !at_item_start(p) {
        if p.at(CASE_KW) || p.at(DEFAULT_KW) {
            clause(p);
        } else {
            error_bump(p, "expected `case` or `default`", TokenSet::new(&[R_BRACE, CASE_KW, DEFAULT_KW]));
        }
    }
    p.expect(R_BRACE);
}

fn for_stmt(p: &mut Parser<'_>) {
    let m = p.start();
    p.bump();
    if !p.at(L_BRACE) {
        let init = if p.at(SEMICOLON) { None } else { simple_stmt(p, Restriction::Header, true) };
        match init {
            Some(clause) if clause.kind() == RANGE_CLAUSE => {}
            _ if p.at(SEMICOLON) => {
                let clause = match init {
                    Some(init) => init.precede(p),
                    None => p.start(),
                };
                p.bump();
                if !p.at(SEMICOLON) {
                    exprs::expr(p, Restriction::Header);
                }
                p.expect(SEMICOLON);
                if !p.at(L_BRACE) {
                    simple_stmt(p, Restriction::Header, false);
                }
                clause.complete(p, FOR_CLAUSE);
            }
            Some(init) => condition(p, init),
            None => {}
        }
    }
    block(p);
    m.complete(p, FOR_STMT);
}
