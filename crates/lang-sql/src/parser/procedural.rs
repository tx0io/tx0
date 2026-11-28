//! Statements by their first word, and the procedural parts of the dialects: routines,
//! triggers, packages, blocks, control flow, variables, cursors and dynamic SQL.
//!
//! Two styles of procedural code exist. T-SQL writes `IF cond stmt ELSE stmt` and `BEGIN
//! ... END` blocks, with `;` optional. PL/SQL, MySQL and PL/pgSQL write `IF cond THEN ...
//! END IF`, `LOOP ... END LOOP` and blocks with declarations and exception handlers, each
//! statement ended by `;`. Which one applies is decided by what follows, not only by the
//! dialect: an `IF` condition followed by `THEN` is the second style anywhere.

use tx0_syntax::{CompletedMarker, Marker, SyntaxKind, TokenSet};

use super::exprs::{arg_list, at_expr_start, at_paren_query, data_type, expr};
use super::query::{into_clause, select_stmt};
use super::stmts::{
    create, delete, drop, grant, insert, merge, table_elements, truncate, update, with_statement,
};
use super::{P, error_bump, generic, object_name, skip_balanced, skip_to_end, statement as nested_statement};
use crate::Dialect;
use crate::kind::*;

/// Keywords that close a list of statements and never start one.
const CLOSING: TokenSet =
    TokenSet::new(&[END_KW, ELSE_KW, ELSIF_KW, ELSEIF_KW, EXCEPTION_KW, WHEN_KW, THEN_KW, UNTIL_KW]);

/// Parses one statement by its first word.
#[allow(clippy::too_many_lines, reason = "one case per statement keyword")]
pub(super) fn statement(p: &mut P<'_, '_>) {
    let kind = p.current();
    match kind {
        SELECT_KW | VALUES_KW => {
            select_stmt(p);
        }
        L_PAREN if at_paren_query(p) => {
            select_stmt(p);
        }
        WITH_KW => {
            with_statement(p);
        }
        INSERT_KW => {
            insert(p);
        }
        REPLACE_KW if p.nth_at(1, INTO_KW) || p.dialect == Dialect::MySql && p.nth_name(1) => {
            insert(p);
        }
        UPDATE_KW if p.nth_word(1, b"statistics") => {
            let m = p.start();
            generic(p, m);
        }
        UPDATE_KW => {
            update(p);
        }
        DELETE_KW => {
            delete(p);
        }
        MERGE_KW => {
            merge(p);
        }
        TRUNCATE_KW => {
            truncate(p);
        }
        CREATE_KW => {
            create(p);
        }
        ALTER_KW => {
            if p.tsql() || p.nth_at(1, TABLE_KW) || p.dialect == Dialect::MySql && (p.nth_at(1, VIEW_KW)) {
                create(p);
            } else {
                let m = p.start();
                generic(p, m);
            }
        }
        DROP_KW => {
            drop(p);
        }
        GRANT_KW | REVOKE_KW => {
            grant(p);
        }
        BEGIN_KW => begin(p),
        DECLARE_KW if p.plsql() || p.dialect == Dialect::Postgres && p.body_depth > 0 => {
            block(p);
        }
        DECLARE_KW => declare(p),
        IF_KW => if_stmt(p),
        WHILE_KW => while_stmt(p),
        LOOP_KW => loop_stmt(p),
        FOR_KW if !p.tsql() => for_stmt(p),
        REPEAT_KW if !p.nth_at(1, L_PAREN) => repeat_stmt(p),
        CASE_KW if !p.tsql() => case_stmt(p),
        SET_KW => set_stmt(p),
        EXEC_KW | EXECUTE_KW => {
            exec_stmt(p);
        }
        CALL_KW => {
            let m = p.start();
            p.bump();
            call_target(p);
            skip_to_end(p, TokenSet::EMPTY);
            p.complete(m, CALL_STMT);
        }
        RETURN_KW if p.dialect == Dialect::Postgres && p.nth_word(1, b"query") => {
            let m = p.start();
            p.bump();
            p.bump();
            if p.at(EXECUTE_KW) {
                exec_stmt(p);
            } else {
                select_stmt(p);
            }
            p.complete(m, RETURN_STMT);
        }
        DO_KW if p.nth_at(1, DOLLAR_QUOTE) => {
            let m = p.start();
            p.bump();
            code_body(p);
            skip_to_end(p, TokenSet::EMPTY);
            p.complete(m, GENERIC_STMT);
        }
        RETURN_KW => {
            let m = p.start();
            p.bump();
            if at_expr_start(p) && !p.at_implicit_end() || p.at(SELECT_KW) {
                if p.at(SELECT_KW) {
                    select_stmt(p);
                } else {
                    expr(p);
                }
            }
            p.complete(m, RETURN_STMT);
        }
        RAISE_KW => simple(p, RAISE_STMT),
        THROW_KW => simple(p, THROW_STMT),
        PRINT_KW => {
            let m = p.start();
            p.bump();
            if expr(p).is_none() {
                p.error("expected an expression");
            }
            p.complete(m, PRINT_STMT);
        }
        GOTO_KW => {
            let m = p.start();
            p.bump();
            p.name();
            p.complete(m, GOTO_STMT);
        }
        EXIT_KW => exit_like(p, EXIT_STMT),
        CONTINUE_KW => exit_like(p, CONTINUE_STMT),
        BREAK_KW => {
            let m = p.start();
            p.bump();
            p.complete(m, BREAK_STMT);
        }
        NULL_KW if p.nth_at(1, SEMICOLON) || p.nth_at(1, SyntaxKind::EOF) => {
            let m = p.start();
            p.bump();
            p.complete(m, NULL_STMT);
        }
        OPEN_KW => open_stmt(p),
        FETCH_KW => simple(p, FETCH_STMT),
        CLOSE_KW => simple(p, CLOSE_STMT),
        DEALLOCATE_KW => simple(p, DEALLOCATE_STMT),
        COMMIT_KW => simple(p, COMMIT_STMT),
        ROLLBACK_KW => simple(p, ROLLBACK_STMT),
        SAVEPOINT_KW => simple(p, SAVEPOINT_STMT),
        USE_KW => simple(p, USE_STMT),
        SHL if p.nth_name(1) && p.nth_at(2, SHR) => {
            let m = p.start();
            p.bump();
            p.bump();
            p.bump();
            p.complete(m, LABEL);
        }
        R_PAREN | R_BRACK | R_BRACE => error_bump(p, "unexpected closing bracket", TokenSet::EMPTY),
        _ if CLOSING.contains(kind) => {
            error_bump(p, &format!("unexpected {}", p.inner_describe(kind)), TokenSet::EMPTY);
        }
        _ => named_statement(p),
    }
}

impl P<'_, '_> {
    fn inner_describe(&self, kind: SyntaxKind) -> &'static str {
        self.dialect.language().describe(kind)
    }
}

/// A statement that starts with a word that is not one of the statement keywords: a
/// label, a statement keyword of one dialect such as `RAISERROR` or `LEAVE`, an assignment
/// or a procedure call in procedural code, or a statement the grammar does not model.
fn named_statement(p: &mut P<'_, '_>) {
    let m = p.start();
    if (p.at(IDENT) || p.at(QUOTED_IDENT)) && p.nth_at(1, COLON) && !p.nth_at(2, EQ) {
        p.bump();
        p.bump();
        p.complete(m, LABEL);
        return;
    }
    if p.at_word(b"start") && (p.nth_at(1, TRANSACTION_KW) || p.nth_word(1, b"transaction")) {
        p.bump();
        skip_to_end(p, TokenSet::EMPTY);
        p.complete(m, BEGIN_TRANSACTION_STMT);
        return;
    }
    if p.at_word(b"save") && (p.nth_at(1, TRAN_KW) || p.nth_at(1, TRANSACTION_KW)) {
        p.bump();
        skip_to_end(p, TokenSet::EMPTY);
        p.complete(m, SAVEPOINT_STMT);
        return;
    }
    if p.at_word(b"raiserror") && p.nth_at(1, L_PAREN) {
        let c = p.start();
        let n = p.start();
        p.bump();
        p.complete(n, NAME_REF);
        arg_list(p);
        p.complete(c, CALL_EXPR);
        skip_to_end(p, TokenSet::EMPTY);
        p.complete(m, RAISE_STMT);
        return;
    }
    if p.at_word(b"leave") || p.at_word(b"iterate") {
        let kind = if p.at_word(b"leave") { EXIT_STMT } else { CONTINUE_STMT };
        p.bump();
        if p.at_name() {
            p.bump();
        }
        p.complete(m, kind);
        return;
    }
    if p.at_word(b"signal") || p.at_word(b"resignal") {
        p.bump();
        skip_to_end(p, TokenSet::EMPTY);
        p.complete(m, RAISE_STMT);
        return;
    }
    if p.at_word(b"forall") || p.at_word(b"foreach") && p.dialect == Dialect::Postgres {
        m.abandon(p.inner);
        for_stmt(p);
        return;
    }
    let assignment_ahead = (p.at_name() || p.at(VARIABLE)) && assignment_follows(p);
    let procedural = p.plsql() || assignment_ahead;
    let target = if procedural && (p.at_name() || p.at(VARIABLE)) {
        if assignment_ahead { super::exprs::assignment_target(p) } else { expr(p) }
    } else {
        None
    };
    if target.is_some() {
        {
            if p.at(COLON_EQ) || p.at(EQ) && assignment_ahead {
                p.bump();
                if expr(p).is_none() {
                    p.error("expected a value");
                }
                p.complete(m, ASSIGN_STMT);
                return;
            }
            if p.at_terminator() || p.at_set(CLOSING) {
                p.complete(m, CALL_STMT);
                return;
            }
        }
    }
    generic(p, m);
}

/// Whether `name {'.' name} :=` follows, which is an assignment in procedural code.
fn assignment_follows(p: &P<'_, '_>) -> bool {
    let mut n = 1;
    while n < 12 {
        match p.nth(n) {
            COLON_EQ => return true,
            EQ if p.dialect == Dialect::Postgres && p.body_depth > 0 => return true,
            DOT => n += 2,
            L_BRACK if p.dialect == Dialect::Postgres => n += 3,
            _ => return false,
        }
    }
    false
}

/// A keyword and the rest of the statement as tokens.
fn simple(p: &mut P<'_, '_>, kind: SyntaxKind) {
    let m = p.start();
    p.bump();
    skip_to_end(p, CLOSING_OR_ELSE);
    p.complete(m, kind);
}

/// In T-SQL an `ELSE` can follow a statement of the `IF` branch directly.
const CLOSING_OR_ELSE: TokenSet = TokenSet::new(&[ELSE_KW]);

/// `EXIT [label] [WHEN cond]`, `CONTINUE [label] [WHEN cond]`.
fn exit_like(p: &mut P<'_, '_>, kind: SyntaxKind) {
    let m = p.start();
    p.bump();
    if p.at_name() && !p.at(WHEN_KW) {
        p.bump();
    }
    if p.eat(WHEN_KW) && expr(p).is_none() {
        p.error("expected a condition");
    }
    p.complete(m, kind);
}

/// The procedure of a `CALL`: a name with arguments.
fn call_target(p: &mut P<'_, '_>) {
    if !p.at_name() {
        p.error("expected a procedure name");
        return;
    }
    let c = p.start();
    let n = p.start();
    p.bump();
    while p.at(DOT) && p.nth_name(1) {
        p.bump();
        p.bump();
    }
    p.complete(n, NAME_REF);
    if p.at(L_PAREN) {
        arg_list(p);
        p.complete(c, CALL_EXPR);
    } else {
        c.abandon(p.inner);
    }
}

/// `BEGIN` starts a transaction, a T-SQL `TRY` block, or a block.
fn begin(p: &mut P<'_, '_>) {
    if p.nth_at(1, TRY_KW) {
        try_stmt(p);
        return;
    }
    let transaction = !p.plsql()
        && (matches!(p.nth(1), TRAN_KW | TRANSACTION_KW)
            || !p.tsql() && matches!(p.nth(1), SEMICOLON | DELIMITER_END | GO_SEP | SyntaxKind::EOF)
            || [
                b"work".as_slice(),
                b"distributed",
                b"deferred",
                b"immediate",
                b"exclusive",
                b"isolation",
                b"read",
            ]
            .iter()
            .any(|w| p.nth_word(1, w)));
    if transaction {
        let m = p.start();
        p.bump();
        skip_to_end(p, TokenSet::EMPTY);
        p.complete(m, BEGIN_TRANSACTION_STMT);
        return;
    }
    block(p);
}

/// A block: T-SQL's `BEGIN ... END`, or `[DECLARE ...] BEGIN ... [EXCEPTION ...] END
/// [name]` elsewhere, also PostgreSQL's `BEGIN ATOMIC ... END`.
pub(super) fn block(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    if p.tsql() {
        p.expect(BEGIN_KW);
        if p.eat_word(b"atomic") && p.at(WITH_KW) && p.nth_at(1, L_PAREN) {
            p.bump();
            skip_balanced(p);
        }
        stmt_list(p, TokenSet::new(&[END_KW]));
        p.expect(END_KW);
        return p.complete(m, BLOCK);
    }
    if p.eat(DECLARE_KW) {
        declare_section(p);
    }
    block_rest(p);
    p.complete(m, BLOCK)
}

/// `BEGIN {Stmt} [EXCEPTION_SECTION] END [name]`, after the declarations.
fn block_rest(p: &mut P<'_, '_>) {
    if p.expect(BEGIN_KW) {
        p.eat_word(b"atomic");
        stmt_list(p, TokenSet::new(&[END_KW, EXCEPTION_KW]));
        if p.at(EXCEPTION_KW) {
            exception_section(p);
        }
    }
    p.expect(END_KW);
    end_name(p);
}

/// The name after `END` of a block or unit, written on the same line.
fn end_name(p: &mut P<'_, '_>) {
    const NOT_NAMES: TokenSet =
        TokenSet::new(&[IF_KW, LOOP_KW, CASE_KW, WHILE_KW, REPEAT_KW, TRY_KW, CATCH_KW]);
    let named =
        p.at(IDENT) || p.at(QUOTED_IDENT) || p.plsql() && is_keyword(p.current()) && !p.at_set(NOT_NAMES);
    if !p.tsql() && named && !p.first_on_line() {
        p.bump();
        while p.at(DOT) && p.nth_name(1) {
            p.bump();
            p.bump();
        }
    }
}

/// `EXCEPTION {WHEN name {OR name} THEN {Stmt}}`.
fn exception_section(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    while p.at(WHEN_KW) {
        let h = p.start();
        p.bump();
        loop {
            if p.at_name() || p.at(VARIABLE) {
                let n = p.start();
                p.bump();
                while p.at(DOT) && p.nth_name(1) {
                    p.bump();
                    p.bump();
                }
                p.complete(n, NAME_REF);
            } else if p.at(INT) || p.at(STRING) || p.at(MINUS) {
                // PL/pgSQL's `SQLSTATE '22012'` lands here after its name.
                p.bump();
            } else {
                p.error("expected an exception name");
                break;
            }
            if p.at(STRING) {
                p.bump();
            }
            if !p.eat(OR_KW) {
                break;
            }
        }
        p.expect(THEN_KW);
        stmt_list(p, TokenSet::new(&[WHEN_KW, END_KW]));
        p.complete(h, EXCEPTION_HANDLER);
    }
    p.complete(m, EXCEPTION_SECTION);
}

/// Statements up to a token in `stop`, each followed by an optional `;`.
pub(super) fn stmt_list(p: &mut P<'_, '_>, stop: TokenSet) {
    let m = p.start();
    p.body_depth += 1;
    loop {
        if p.at_set(stop)
            || p.at_eof()
            || p.at_set(TokenSet::new(&[GO_SEP, SLASH_SEP, DELIMITER_END, DELIMITER_CMD, DOLLAR_QUOTE]))
        {
            break;
        }
        if p.eat(SEMICOLON) {
            continue;
        }
        let before = p.pos();
        nested_statement(p);
        if p.pos() == before {
            error_bump(p, "expected a statement", stop);
            if p.pos() == before {
                break;
            }
        }
    }
    p.body_depth -= 1;
    p.complete(m, STMT_LIST);
}

/// One statement as the body of a T-SQL `IF` or `WHILE`.
fn single(p: &mut P<'_, '_>) {
    let m = p.start();
    p.body_depth += 1;
    if p.at_terminator() || p.at(ELSE_KW) {
        p.error("expected a statement");
    } else {
        nested_statement(p);
    }
    p.body_depth -= 1;
    p.complete(m, STMT_LIST);
}

/// `BEGIN TRY {Stmt} END TRY BEGIN CATCH {Stmt} END CATCH`.
fn try_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    p.bump();
    stmt_list(p, TokenSet::new(&[END_KW]));
    p.expect(END_KW);
    p.expect(TRY_KW);
    p.eat(SEMICOLON);
    if p.at(BEGIN_KW) && p.nth_at(1, CATCH_KW) {
        let c = p.start();
        p.bump();
        p.bump();
        stmt_list(p, TokenSet::new(&[END_KW]));
        p.expect(END_KW);
        p.expect(CATCH_KW);
        p.complete(c, CATCH_BLOCK);
    } else {
        p.error("expected `BEGIN CATCH`");
    }
    p.complete(m, TRY_STMT);
}

/// `IF cond THEN {Stmt} {ELSIF cond THEN {Stmt}} [ELSE {Stmt}] END IF`, or T-SQL's
/// `IF cond Stmt [ELSE Stmt]`.
fn if_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if expr(p).is_none() {
        p.error("expected a condition");
    }
    if p.eat(THEN_KW) {
        const STOP: TokenSet = TokenSet::new(&[ELSIF_KW, ELSEIF_KW, ELSE_KW, END_KW]);
        stmt_list(p, STOP);
        while p.at(ELSIF_KW) || p.at(ELSEIF_KW) {
            let e = p.start();
            p.bump();
            if expr(p).is_none() {
                p.error("expected a condition");
            }
            p.expect(THEN_KW);
            stmt_list(p, STOP);
            p.complete(e, ELSIF_CLAUSE);
        }
        if p.at(ELSE_KW) {
            let e = p.start();
            p.bump();
            stmt_list(p, TokenSet::new(&[END_KW]));
            p.complete(e, ELSE_CLAUSE);
        }
        p.expect(END_KW);
        p.expect(IF_KW);
    } else {
        single(p);
        if p.at(SEMICOLON) && p.nth_at(1, ELSE_KW) {
            p.bump();
        }
        if p.at(ELSE_KW) {
            let e = p.start();
            p.bump();
            single(p);
            p.complete(e, ELSE_CLAUSE);
        }
    }
    p.complete(m, IF_STMT);
}

/// `WHILE cond LOOP ... END LOOP`, MySQL's `WHILE cond DO ... END WHILE`, or T-SQL's
/// `WHILE cond Stmt`.
fn while_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if expr(p).is_none() {
        p.error("expected a condition");
    }
    if p.eat(LOOP_KW) {
        stmt_list(p, TokenSet::new(&[END_KW]));
        p.expect(END_KW);
        p.expect(LOOP_KW);
        end_name(p);
    } else if p.eat(DO_KW) {
        stmt_list(p, TokenSet::new(&[END_KW]));
        p.expect(END_KW);
        p.expect(WHILE_KW);
        end_name(p);
    } else {
        single(p);
    }
    p.complete(m, WHILE_STMT);
}

/// `LOOP {Stmt} END LOOP [label]`.
fn loop_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    stmt_list(p, TokenSet::new(&[END_KW]));
    p.expect(END_KW);
    p.expect(LOOP_KW);
    end_name(p);
    p.complete(m, LOOP_STMT);
}

/// `FOR name IN [REVERSE] range LOOP {Stmt} END LOOP`, where the range is `a .. b`, a
/// query, a cursor or PL/pgSQL's `EXECUTE expr`; and PL/SQL's `FORALL i IN range Stmt`.
fn for_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    let forall = p.at_word(b"forall");
    p.bump();
    loop {
        if !p.name() {
            break;
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    if p.eat_word(b"slice") {
        p.eat(INT);
    }
    p.expect(IN_KW);
    p.eat_word(b"reverse");
    p.eat_word(b"array");
    if (p.at_word(b"indices") || p.at(VALUES_KW)) && p.nth_word(1, b"of") {
        p.bump();
        p.eat_word(b"of");
        expr(p);
    } else if p.at(SELECT_KW) || p.at(WITH_KW) || p.at(VALUES_KW) {
        select_stmt(p);
    } else if p.at(EXECUTE_KW) {
        p.bump();
        expr(p);
        if p.at(USING_KW) {
            p.bump();
            loop {
                expr(p);
                if !p.eat(COMMA) {
                    break;
                }
            }
        }
    } else {
        if expr(p).is_none() {
            p.error("expected a range");
        }
        if p.eat(DOT2) && expr(p).is_none() {
            p.error("expected the end of the range");
        }
        if p.eat(BY_KW) {
            expr(p);
        }
    }
    if forall {
        if p.at_word(b"save") {
            p.bump();
            p.eat_word(b"exceptions");
        }
        single(p);
        p.complete(m, FOR_STMT);
        return;
    }
    if p.eat(LOOP_KW) {
        stmt_list(p, TokenSet::new(&[END_KW]));
        p.expect(END_KW);
        p.expect(LOOP_KW);
        end_name(p);
    } else {
        p.error("expected `LOOP`");
    }
    p.complete(m, FOR_STMT);
}

/// `REPEAT {Stmt} UNTIL cond END REPEAT [label]`.
fn repeat_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    stmt_list(p, TokenSet::new(&[UNTIL_KW, END_KW]));
    if p.eat(UNTIL_KW) && expr(p).is_none() {
        p.error("expected a condition");
    }
    p.expect(END_KW);
    p.expect(REPEAT_KW);
    end_name(p);
    p.complete(m, REPEAT_STMT);
}

/// `CASE [expr] {WHEN cond THEN {Stmt}} [ELSE {Stmt}] END CASE`.
fn case_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if !p.at(WHEN_KW) {
        expr(p);
    }
    while p.at(WHEN_KW) {
        let w = p.start();
        p.bump();
        expr(p);
        p.expect(THEN_KW);
        stmt_list(p, TokenSet::new(&[WHEN_KW, ELSE_KW, END_KW]));
        p.complete(w, WHEN_CLAUSE);
    }
    if p.at(ELSE_KW) {
        let e = p.start();
        p.bump();
        stmt_list(p, TokenSet::new(&[END_KW]));
        p.complete(e, ELSE_CLAUSE);
    }
    p.expect(END_KW);
    p.eat(CASE_KW);
    end_name(p);
    p.complete(m, CASE_STMT);
}

/// `DECLARE` in T-SQL, MySQL and PostgreSQL: variables, table variables, cursors and
/// handlers.
fn declare(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    loop {
        let d = p.start();
        if p.at_any_word(&[b"continue", b"exit", b"undo"]) || p.at(CONTINUE_KW) || p.at(EXIT_KW) {
            p.bump();
            p.expect(HANDLER_KW);
            p.expect(FOR_KW);
            loop {
                // `SQLEXCEPTION`, `NOT FOUND`, `SQLSTATE [VALUE] '23000'`, `1062`, a name.
                while !p.at(COMMA)
                    && !p.at_terminator()
                    && (p.at_name() || p.at(NOT_KW) || p.at(STRING) || p.at(INT))
                    && !at_handler_body(p)
                {
                    p.bump();
                }
                if !p.eat(COMMA) {
                    break;
                }
            }
            single(p);
            p.complete(d, HANDLER_DECL);
            break;
        }
        if p.at(VARIABLE) {
            p.bump();
            p.eat(AS_KW);
            if p.at(TABLE_KW) {
                p.bump();
                if p.at(L_PAREN) {
                    table_elements(p);
                }
            } else if p.at(CURSOR_KW) {
                cursor_rest(p);
                p.complete(d, CURSOR_DECL);
                break;
            } else {
                data_type(p);
            }
            if p.at(EQ) || p.at(DEFAULT_KW) {
                p.bump();
                if expr(p).is_none() {
                    p.error("expected a value");
                }
            }
            p.complete(d, VAR_DECL);
            if p.eat(COMMA) {
                continue;
            }
            break;
        }
        if p.at_name() && cursor_ahead(p) {
            p.bump();
            cursor_rest(p);
            p.complete(d, CURSOR_DECL);
            break;
        }
        if p.at_name() {
            // MySQL's `DECLARE a, b INT DEFAULT 0` and `DECLARE c CONDITION FOR ...`.
            p.bump();
            while p.eat(COMMA) {
                p.name();
            }
            if p.at_word(b"condition") {
                skip_to_end(p, TokenSet::EMPTY);
                p.complete(d, EXCEPTION_DECL);
                break;
            }
            data_type(p);
            // MySQL's `CHARSET utf8` and `COLLATE x` after the type.
            while !p.at(DEFAULT_KW) && !p.at_terminator() && !p.at_set(CLOSING) {
                skip_balanced(p);
            }
            if p.eat(DEFAULT_KW) && expr(p).is_none() {
                p.error("expected a value");
            }
            p.complete(d, VAR_DECL);
            break;
        }
        d.abandon(p.inner);
        p.error("expected a declaration");
        break;
    }
    p.complete(m, DECLARE_STMT);
}

fn at_handler_body(p: &P<'_, '_>) -> bool {
    matches!(
        p.current(),
        BEGIN_KW | SET_KW | SELECT_KW | INSERT_KW | UPDATE_KW | DELETE_KW | IF_KW | CALL_KW | RETURN_KW
    ) || p.at_any_word(&[b"signal", b"resignal", b"leave"])
}

/// Whether a cursor declaration follows the name: `c CURSOR` or `c SCROLL CURSOR`.
fn cursor_ahead(p: &P<'_, '_>) -> bool {
    (1..5).any(|n| p.nth_at(n, CURSOR_KW)) && (1..5).all(|n| !p.nth_at(n, SEMICOLON))
}

/// The rest of a cursor declaration: options, `CURSOR`, options, `FOR query`.
fn cursor_rest(p: &mut P<'_, '_>) {
    while !p.at(FOR_KW) && !p.at(IS_KW) && !p.at_terminator() && !p.at_implicit_end() {
        p.bump();
    }
    if p.eat(FOR_KW) || p.eat(IS_KW) {
        if p.at(SELECT_KW) || p.at(WITH_KW) || p.at(L_PAREN) {
            select_stmt(p);
        } else {
            skip_to_end(p, TokenSet::EMPTY);
        }
    }
}

/// `SET`: variables in T-SQL and MySQL, session options everywhere.
fn set_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    let assigns = match p.dialect {
        Dialect::TSql => p.at(VARIABLE) && (p.nth_at(1, EQ) || p.nth_at(1, OPERATOR)),
        Dialect::MySql => {
            p.at(VARIABLE)
                || p.at_name()
                    && (p.nth_at(1, EQ) || p.nth_at(1, COLON_EQ))
                    && !p.at_word(b"names")
                    && !p.at(TRANSACTION_KW)
        }
        _ => p.at(VARIABLE) && (p.nth_at(1, EQ) || p.nth_at(1, COLON_EQ)),
    };
    if assigns {
        loop {
            let a = p.start();
            if p.at(VARIABLE) {
                let v = p.start();
                p.bump();
                p.complete(v, VARIABLE_REF);
            } else if p.at_name() {
                let n = p.start();
                p.bump();
                while p.at(DOT) && p.nth_name(1) {
                    p.bump();
                    p.bump();
                }
                p.complete(n, NAME_REF);
            } else {
                a.abandon(p.inner);
                break;
            }
            if p.at(EQ) || p.at(COLON_EQ) || p.at(OPERATOR) {
                p.bump();
                if p.at(CURSOR_KW) {
                    cursor_rest(p);
                } else if expr(p).is_none() {
                    p.error("expected a value");
                }
            } else {
                p.error("expected `=`");
            }
            p.complete(a, ASSIGNMENT);
            if !p.eat(COMMA) {
                break;
            }
        }
    }
    skip_to_end(p, CLOSING_OR_ELSE);
    p.complete(m, SET_STMT);
}

/// `EXECUTE IMMEDIATE expr ...`, T-SQL's `EXEC (expr)` and `EXEC proc args`, PostgreSQL's
/// `EXECUTE expr` in functions and `EXECUTE name (args)` for prepared statements.
pub(super) fn exec_stmt(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    if p.eat(IMMEDIATE_KW) {
        if expr(p).is_none() {
            p.error("expected the statement to execute");
        }
        exec_tail(p);
        return p.complete(m, EXEC_STMT);
    }
    if p.at(L_PAREN) {
        expr(p);
        skip_to_end(p, CLOSING_OR_ELSE);
        return p.complete(m, EXEC_STMT);
    }
    if p.tsql() {
        if p.at(AS_KW) {
            // `EXECUTE AS LOGIN = '...'` changes the security context.
            skip_to_end(p, CLOSING_OR_ELSE);
            return p.complete(m, EXEC_STMT);
        }
        if p.at(VARIABLE) && p.nth_at(1, EQ) {
            let v = p.start();
            p.bump();
            p.complete(v, VARIABLE_REF);
            p.bump();
        }
        if p.at(VARIABLE) {
            let v = p.start();
            p.bump();
            p.complete(v, VARIABLE_REF);
        } else if !object_name(p) {
            skip_to_end(p, CLOSING_OR_ELSE);
            return p.complete(m, EXEC_STMT);
        }
        if p.at(SEMICOLON) && p.nth_at(1, INT) {
            p.bump();
            p.bump();
        }
        if at_expr_start(p) && !p.at_implicit_end() && !p.at(WITH_KW) || p.at(VARIABLE) {
            let a = p.start();
            loop {
                let arg = p.start();
                if p.at(VARIABLE) && p.nth_at(1, EQ) {
                    p.bump();
                    p.bump();
                    if expr(p).is_none() {
                        p.error("expected a value");
                    }
                    p.eat_word(b"output");
                    p.eat_word(b"out");
                    p.complete(arg, NAMED_ARG);
                } else {
                    arg.abandon(p.inner);
                    if expr(p).is_none() {
                        p.error("expected an argument");
                        break;
                    }
                    p.eat_word(b"output");
                    p.eat_word(b"out");
                }
                if !p.eat(COMMA) {
                    break;
                }
            }
            p.complete(a, ARG_LIST);
        }
        skip_to_end(p, CLOSING_OR_ELSE);
        return p.complete(m, EXEC_STMT);
    }
    if p.at_name() && !p.at(FUNCTION_KW) && !p.at(PROCEDURE_KW) {
        let dynamic = p.dialect == Dialect::Postgres && (p.body_depth > 0 || at_dynamic_operand(p));
        if !dynamic && (p.nth_at(1, L_PAREN) || p.nth_at(1, DOT) || p.plsql() || p.dialect != Dialect::Ansi) {
            call_target(p);
        } else {
            expr(p);
        }
    } else if at_expr_start(p) {
        expr(p);
    } else {
        // `EXECUTE FUNCTION f()` in a PostgreSQL trigger.
        p.eat(FUNCTION_KW);
        p.eat(PROCEDURE_KW);
        call_target(p);
    }
    exec_tail(p);
    p.complete(m, EXEC_STMT)
}

/// Whether the operand of a PostgreSQL `EXECUTE` is a dynamic statement rather than the
/// name of a prepared statement: a string, a variable, or an expression built of them.
fn at_dynamic_operand(p: &P<'_, '_>) -> bool {
    p.at(STRING)
        || p.at(VARIABLE)
        || p.nth_at(1, PIPE2)
        || p.at_name() && p.nth_at(1, SEMICOLON) && p.body_depth > 0
}

/// `[BULK COLLECT] INTO ...`, `USING ...`, `RETURNING INTO ...` of dynamic SQL.
fn exec_tail(p: &mut P<'_, '_>) {
    loop {
        if p.at(INTO_KW) || p.at_word(b"bulk") {
            into_clause(p);
        } else if p.at(USING_KW) {
            let u = p.start();
            p.bump();
            loop {
                while p.at(IN_KW) || p.at_word(b"out") {
                    p.bump();
                }
                if expr(p).is_none() {
                    p.error("expected an argument");
                    break;
                }
                if !p.eat(COMMA) {
                    break;
                }
            }
            p.complete(u, USING_CLAUSE);
        } else if p.at_word(b"returning") || p.at(RETURN_KW) {
            p.bump();
            if p.at(INTO_KW) || p.at_word(b"bulk") {
                into_clause(p);
            }
        } else {
            break;
        }
    }
    skip_to_end(p, CLOSING_OR_ELSE);
}

/// `OPEN cursor [(args)] [FOR query | FOR expr] [USING ...]`.
fn open_stmt(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    p.eat_word(b"global");
    if p.at_name() || p.at(VARIABLE) {
        let n = p.start();
        p.bump();
        p.complete(n, NAME_REF);
    }
    if p.at(L_PAREN) {
        arg_list(p);
    }
    if p.eat(FOR_KW) {
        if p.at(SELECT_KW) || p.at(WITH_KW) {
            select_stmt(p);
        } else if p.at(EXECUTE_KW) {
            p.bump();
            expr(p);
        } else {
            expr(p);
        }
    }
    exec_tail(p);
    p.complete(m, OPEN_STMT);
}

/// `CREATE FUNCTION` and `CREATE PROCEDURE` in every dialect, after the modifiers.
pub(super) fn routine(p: &mut P<'_, '_>, m: Marker, kind: SyntaxKind) -> CompletedMarker {
    p.bump();
    p.if_exists();
    object_name(p);
    if p.at(L_PAREN) {
        param_list(p, true);
    } else if p.tsql() && p.at(VARIABLE) {
        param_list(p, false);
    }
    if p.at(RETURNS_KW) || p.at(RETURN_KW) && p.plsql() {
        returns_clause(p);
    }
    match p.dialect {
        Dialect::TSql => {
            while !p.at(AS_KW) && !p.at_terminator() {
                let o = p.start();
                skip_balanced(p);
                while !p.at(AS_KW) && !p.at_terminator() && !p.at(COMMA)
                    || (p.at(EXECUTE_KW) || p.at(EXEC_KW)) && p.nth_at(1, AS_KW)
                {
                    if p.at(EXECUTE_KW) || p.at(EXEC_KW) {
                        // `WITH EXECUTE AS OWNER`.
                        p.bump();
                        p.bump();
                        continue;
                    }
                    skip_balanced(p);
                }
                p.eat(COMMA);
                p.complete(o, ROUTINE_OPTION);
            }
            if p.expect(AS_KW) {
                let b = p.start();
                if p.at_word(b"external") {
                    skip_to_end(p, TokenSet::EMPTY);
                } else {
                    stmt_list(p, TokenSet::EMPTY);
                }
                p.complete(b, ROUTINE_BODY);
            }
        }
        Dialect::PlSql => plsql_unit(p),
        _ => routine_rest(p),
    }
    p.complete(m, kind)
}

/// After the signature of a PL/SQL subprogram: options, then `IS` or `AS` and a body, a
/// call specification, or nothing for a declaration.
fn plsql_unit(p: &mut P<'_, '_>) {
    while !p.at(IS_KW) && !p.at(AS_KW) && !p.at_terminator() && !p.at(END_KW) {
        let o = p.start();
        skip_balanced(p);
        p.complete(o, ROUTINE_OPTION);
    }
    if !(p.eat(IS_KW) || p.eat(AS_KW)) {
        return;
    }
    if p.at(LANGUAGE_KW) || p.at_word(b"external") {
        skip_to_end(p, TokenSet::EMPTY);
        return;
    }
    let b = p.start();
    let block = p.start();
    declare_section(p);
    block_rest(p);
    p.complete(block, BLOCK);
    p.complete(b, ROUTINE_BODY);
}

/// After the signature of a routine in PostgreSQL, MySQL, SQLite and the common core:
/// options, and a body that is a string, a `RETURN`, or a statement.
fn routine_rest(p: &mut P<'_, '_>) {
    loop {
        if p.at_terminator() && !p.at(DOLLAR_QUOTE) || p.at_eof() {
            break;
        }
        if p.at(AS_KW) {
            p.bump();
            continue;
        }
        if p.at(DOLLAR_QUOTE) {
            code_body(p);
            continue;
        }
        if p.at(STRING) {
            let b = p.start();
            p.bump();
            while p.at(COMMA) && p.nth_at(1, STRING) {
                p.bump();
                p.bump();
            }
            p.complete(b, ROUTINE_BODY);
            continue;
        }
        let set_is_option = p.dialect == Dialect::Postgres && p.at(SET_KW);
        let body = !set_is_option
            && (matches!(
                p.current(),
                BEGIN_KW
                    | RETURN_KW
                    | SELECT_KW
                    | INSERT_KW
                    | UPDATE_KW
                    | DELETE_KW
                    | SET_KW
                    | IF_KW
                    | WHILE_KW
                    | LOOP_KW
                    | REPEAT_KW
                    | CALL_KW
                    | DECLARE_KW
                    | CASE_KW
                    | WITH_KW
            ) || (p.at(IDENT) || p.at(QUOTED_IDENT))
                && p.nth_at(1, COLON)
                && matches!(p.nth(2), BEGIN_KW | LOOP_KW | WHILE_KW | REPEAT_KW));
        if body {
            let b = p.start();
            nested_statement(p);
            p.complete(b, ROUTINE_BODY);
            break;
        }
        let o = p.start();
        skip_balanced(p);
        while !p.at_terminator() && !p.at(AS_KW) && !p.at(STRING) && !at_option_start(p) {
            skip_balanced(p);
        }
        p.complete(o, ROUTINE_OPTION);
    }
}

/// A PostgreSQL routine body in dollar quotes that the lexer found to be code: a PL/pgSQL
/// block, or SQL statements.
fn code_body(p: &mut P<'_, '_>) {
    let b = p.start();
    p.bump();
    p.body_depth += 1;
    while p.at(SHL) && p.nth_name(1) && p.nth_at(2, SHR) {
        let l = p.start();
        p.bump();
        p.bump();
        p.bump();
        p.complete(l, LABEL);
    }
    if p.at(DECLARE_KW) || p.at(BEGIN_KW) {
        block(p);
        p.eat(SEMICOLON);
    }
    p.body_depth -= 1;
    if !p.at(DOLLAR_QUOTE) {
        stmt_list(p, TokenSet::new(&[DOLLAR_QUOTE]));
    }
    p.expect(DOLLAR_QUOTE);
    p.complete(b, ROUTINE_BODY);
}

/// Words that start an option of a routine, or its body, so the option before ends.
fn at_option_start(p: &P<'_, '_>) -> bool {
    matches!(
        p.current(),
        LANGUAGE_KW
            | SET_KW
            | BEGIN_KW
            | RETURN_KW
            | RETURNS_KW
            | SELECT_KW
            | INSERT_KW
            | UPDATE_KW
            | DELETE_KW
            | DECLARE_KW
            | IF_KW
            | CALL_KW
            | WITH_KW
    ) || p.at_any_word(&[
        b"immutable",
        b"stable",
        b"volatile",
        b"strict",
        b"security",
        b"cost",
        b"rows",
        b"parallel",
        b"leakproof",
        b"comment",
        b"deterministic",
        b"contains",
        b"reads",
        b"modifies",
        b"sql",
        b"not",
        b"called",
        b"window",
        b"external",
        b"support",
    ]) || p.at(NOT_KW)
}

/// The parameters of a routine, with or without parentheses.
fn param_list(p: &mut P<'_, '_>, parenthesized: bool) {
    let m = p.start();
    if parenthesized {
        p.bump();
    }
    loop {
        if parenthesized && p.at(R_PAREN)
            || !parenthesized && (p.at(AS_KW) || p.at(WITH_KW) || p.at(FOR_KW) || p.at(RETURNS_KW))
        {
            break;
        }
        let before = p.pos();
        param(p);
        if p.pos() == before {
            if parenthesized && !p.at(COMMA) {
                error_bump(p, "expected a parameter", TokenSet::new(&[COMMA, R_PAREN]));
            } else if !parenthesized {
                break;
            }
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    if parenthesized {
        p.expect(R_PAREN);
    }
    p.complete(m, PARAM_LIST);
}

const MODES: &[&[u8]] = &[b"out", b"inout", b"variadic", b"nocopy"];

fn param(p: &mut P<'_, '_>) {
    if p.at_terminator() || p.at(R_PAREN) {
        return;
    }
    let m = p.start();
    while p.at(IN_KW)
        || p.at_any_word(MODES) && (p.nth_name(1) || p.nth_at(1, VARIABLE)) && !p.nth_at(1, COMMA)
    {
        p.bump();
    }
    let named = p.at(VARIABLE)
        || p.at_name()
            && !matches!(p.nth(1), COMMA | R_PAREN | DOT | PERCENT | L_PAREN | EQ | DEFAULT_KW | L_BRACK)
            && !p.nth_word(1, b"varying")
            && !p.nth_word(1, b"precision");
    if named {
        p.bump();
        // T-SQL's `@name AS type`.
        p.eat(AS_KW);
    }
    while p.at(IN_KW) || p.at_any_word(MODES) && !matches!(p.nth(1), COMMA | R_PAREN) {
        p.bump();
    }
    if !matches!(p.current(), COMMA | R_PAREN) {
        data_type(p);
    }
    while !matches!(p.current(), COMMA | R_PAREN | AS_KW | WITH_KW | RETURNS_KW) && !p.at_terminator() {
        if p.at(EQ) || p.at(DEFAULT_KW) || p.at(COLON_EQ) {
            p.bump();
            if expr(p).is_none() {
                p.error("expected a default value");
            }
        } else if p.at_any_word(&[b"output", b"out", b"readonly", b"null", b"not"])
            || p.at(NULL_KW)
            || p.at(NOT_KW)
        {
            p.bump();
        } else {
            break;
        }
    }
    p.complete(m, PARAM);
}

/// `RETURNS type`, `RETURNS TABLE (...)`, `RETURNS @t TABLE (...)`, `RETURNS SETOF type`,
/// PL/SQL's `RETURN type`.
fn returns_clause(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.at(VARIABLE) {
        p.bump();
    }
    if p.at(TABLE_KW) {
        p.bump();
        if p.at(L_PAREN) {
            table_elements(p);
        }
    } else {
        p.eat_word(b"setof");
        data_type(p);
        if p.plsql() && p.at(AS_KW) && p.nth_word(1, b"result") {
            // A constructor's `RETURN SELF AS RESULT`.
            p.bump();
            p.bump();
        }
    }
    p.complete(m, RETURNS_CLAUSE);
}

/// `CREATE TRIGGER` after the modifiers.
pub(super) fn trigger(p: &mut P<'_, '_>, m: Marker) -> CompletedMarker {
    p.bump();
    p.if_exists();
    object_name(p);
    let e = p.start();
    while !p.at_terminator() {
        if p.at(ON_KW) {
            p.bump();
            object_name(p);
            continue;
        }
        if p.tsql() && p.at(AS_KW) || at_trigger_body(p) {
            break;
        }
        if p.at(WHEN_KW) && p.nth_at(1, L_PAREN) {
            p.bump();
            p.bump();
            expr(p);
            p.expect(R_PAREN);
            continue;
        }
        if p.at(WHEN_KW) && p.dialect == Dialect::Sqlite {
            p.bump();
            expr(p);
            continue;
        }
        skip_balanced(p);
    }
    p.complete(e, TRIGGER_EVENT);
    let b = p.start();
    if p.tsql() {
        if p.eat(AS_KW) {
            stmt_list(p, TokenSet::EMPTY);
        }
    } else if p.at_word(b"compound") {
        while !p.at(SLASH_SEP) && !p.at_eof() {
            skip_balanced(p);
        }
    } else if p.at(BEGIN_KW) || p.at(DECLARE_KW) {
        block(p);
    } else if p.at(EXECUTE_KW) {
        exec_stmt(p);
    } else if !p.at_terminator() {
        nested_statement(p);
    }
    p.complete(b, ROUTINE_BODY);
    p.complete(m, CREATE_TRIGGER_STMT)
}

/// Whether the body of a trigger starts here, outside T-SQL.
fn at_trigger_body(p: &P<'_, '_>) -> bool {
    match p.current() {
        BEGIN_KW | DECLARE_KW | EXECUTE_KW | CALL_KW | SET_KW | INSERT_KW | UPDATE_KW | DELETE_KW | IF_KW
        | REPLACE_KW => {
            // `UPDATE OF col ON t` and `INSERT OR UPDATE` are events, not bodies.
            !(matches!(p.current(), UPDATE_KW | INSERT_KW | DELETE_KW)
                && !p.nth_at(1, SET_KW)
                && !p.nth_at(1, INTO_KW)
                && !p.nth_at(1, FROM_KW))
        }
        _ => p.at_word(b"compound") && p.nth_at(1, TRIGGER_KW),
    }
}

/// `CREATE PACKAGE [BODY] name IS|AS {declaration} [BEGIN ...] END [name]`, and PL/SQL's
/// `CREATE TYPE BODY`.
pub(super) fn package(p: &mut P<'_, '_>, m: Marker) -> CompletedMarker {
    p.bump();
    let body = p.eat(BODY_KW);
    p.if_exists();
    object_name(p);
    while !p.at(IS_KW) && !p.at(AS_KW) && !p.at_terminator() {
        skip_balanced(p);
    }
    if p.eat(IS_KW) || p.eat(AS_KW) {
        declare_section(p);
        if p.at(BEGIN_KW) {
            p.bump();
            stmt_list(p, TokenSet::new(&[END_KW, EXCEPTION_KW]));
            if p.at(EXCEPTION_KW) {
                exception_section(p);
            }
        }
        p.expect(END_KW);
        end_name(p);
    }
    p.complete(m, if body { CREATE_PACKAGE_BODY_STMT } else { CREATE_PACKAGE_STMT })
}

/// Declarations of a PL/SQL block, subprogram or package, up to `BEGIN` or `END`.
fn declare_section(p: &mut P<'_, '_>) {
    let m = p.start();
    p.body_depth += 1;
    loop {
        if p.at(BEGIN_KW) || p.at(END_KW) || p.at_eof() || p.at(SLASH_SEP) || p.at(GO_SEP) {
            break;
        }
        if p.eat(SEMICOLON) {
            continue;
        }
        let before = p.pos();
        declaration(p);
        if p.pos() == before {
            error_bump(p, "expected a declaration", TokenSet::new(&[SEMICOLON, BEGIN_KW, END_KW]));
        }
    }
    p.body_depth -= 1;
    p.complete(m, DECLARE_SECTION);
}

const SUBPROGRAM_PREFIXES: &[&[u8]] = &[
    b"member",
    b"static",
    b"constructor",
    b"map",
    b"order",
    b"overriding",
    b"final",
    b"instantiable",
    b"not",
];

fn declaration(p: &mut P<'_, '_>) {
    let m = p.start();
    let mut n = 0;
    while n < 6
        && (p.nth_word(n, b"member")
            || SUBPROGRAM_PREFIXES.iter().any(|w| p.nth_word(n, w))
            || p.nth_at(n, NOT_KW)
            || p.nth_at(n, ORDER_KW))
    {
        n += 1;
    }
    if p.nth_at(n, PROCEDURE_KW) || p.nth_at(n, FUNCTION_KW) {
        for _ in 0..n {
            p.bump();
        }
        p.bump();
        // Subprograms may be called like keywords: `delete`, `print`, `open`.
        if p.at_name() || is_keyword(p.current()) {
            p.bump();
        } else {
            p.error("expected a name");
        }
        if p.at(L_PAREN) {
            param_list(p, true);
        }
        if p.at(RETURN_KW) {
            returns_clause(p);
        }
        plsql_unit(p);
        p.complete(m, SUBPROGRAM);
        return;
    }
    match p.current() {
        CURSOR_KW => {
            p.bump();
            p.name();
            if p.at(L_PAREN) {
                param_list(p, true);
            }
            if p.at(RETURN_KW) {
                returns_clause(p);
            }
            if p.eat(IS_KW) {
                select_stmt(p);
            }
            skip_to_end(p, TokenSet::EMPTY);
            p.complete(m, CURSOR_DECL);
        }
        TYPE_KW => {
            skip_to_end(p, TokenSet::EMPTY);
            p.complete(m, TYPE_DECL);
        }
        PRAGMA_KW => {
            skip_to_end(p, TokenSet::EMPTY);
            p.complete(m, PRAGMA_DECL);
        }
        _ if p.at_word(b"subtype") => {
            skip_to_end(p, TokenSet::EMPTY);
            p.complete(m, TYPE_DECL);
        }
        _ if p.at_name() && p.nth_at(1, EXCEPTION_KW) => {
            p.bump();
            p.bump();
            p.complete(m, EXCEPTION_DECL);
        }
        _ if p.at_name() => {
            p.bump();
            p.eat_word(b"constant");
            if p.at_word(b"alias") && p.nth_at(1, FOR_KW) {
                skip_to_end(p, TokenSet::EMPTY);
                p.complete(m, VAR_DECL);
                return;
            }
            data_type(p);
            if p.at(NOT_KW) && p.nth_at(1, NULL_KW) {
                p.bump();
                p.bump();
            }
            if p.at(COLON_EQ) || p.at(DEFAULT_KW) || p.at(EQ) {
                p.bump();
                if expr(p).is_none() {
                    p.error("expected a value");
                }
            }
            skip_to_end(p, TokenSet::EMPTY);
            p.complete(m, VAR_DECL);
        }
        _ => {
            m.abandon(p.inner);
        }
    }
}
