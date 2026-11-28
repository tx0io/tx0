//! Data manipulation and data definition statements.

use tx0_syntax::{CompletedMarker, Marker, SyntaxKind, TokenSet};

use super::exprs::{at_paren_query, data_type, expr, expr_list_until};
use super::query::{
    from_clause, limit_clause, order_by, returning, select_stmt, table_list, table_ref, top_clause,
    values_clause, where_clause, with_clause,
};
use super::{P, column_list, error_bump, generic, object_name, procedural, skip_balanced, skip_to_end};
use crate::kind::*;

/// After a `WITH` clause, the data-changing statement it belongs to, as part of the node
/// the caller opened.
pub(super) fn dml_after_with(p: &mut P<'_, '_>) {
    let m = p.start();
    match p.current() {
        INSERT_KW => insert_body(p, m),
        UPDATE_KW => update_body(p, m),
        DELETE_KW => delete_body(p, m),
        _ => merge_body(p, m),
    };
}

/// A statement that starts with `WITH`: a query, or `INSERT`, `UPDATE`, `DELETE` or
/// `MERGE` with common table expressions.
pub(super) fn with_statement(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    with_clause(p);
    match p.current() {
        INSERT_KW => insert_body(p, m),
        UPDATE_KW => update_body(p, m),
        DELETE_KW => delete_body(p, m),
        MERGE_KW => merge_body(p, m),
        _ => {
            super::query::query_expr(p);
            super::query::query_tail(p);
            p.complete(m, SELECT_STMT)
        }
    }
}

pub(super) fn insert(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    insert_body(p, m)
}

/// `INSERT [INTO] target [(columns)] source [conflict clause] [RETURNING ...]`, and MySQL's
/// `REPLACE INTO`.
#[allow(clippy::too_many_lines, reason = "the forms of INSERT of all dialects")]
fn insert_body(p: &mut P<'_, '_>, m: Marker) -> CompletedMarker {
    p.bump();
    if p.at(ALL_KW) || p.at_word(b"first") && p.plsql() {
        // Oracle's multi-table insert.
        return generic(p, m);
    }
    while p.at_any_word(&[b"ignore", b"low_priority", b"delayed", b"high_priority"]) {
        p.bump();
    }
    if p.at(OR_KW) {
        p.bump();
        p.bump();
    }
    if p.at(TOP_KW) && p.tsql() {
        top_clause(p);
    }
    p.eat(INTO_KW);
    if p.at(L_PAREN) && at_paren_query(p) {
        super::exprs::subquery(p);
    } else {
        object_name(p);
    }
    if p.at(AS_KW)
        || p.at_name()
            && !p.at_any_word(&[b"output", b"select", b"overriding", b"default"])
            && !p.at(VALUES_KW)
            && !p.at(SELECT_KW)
            && !p.at(SET_KW)
            && !p.at(EXEC_KW)
            && !p.at(EXECUTE_KW)
            && !p.at(WITH_KW)
            && !p.at(DEFAULT_KW)
            && !p.at_implicit_end()
    {
        let a = p.start();
        p.eat(AS_KW);
        p.name();
        p.complete(a, ALIAS);
    }
    if p.at(PARTITION_KW) && p.nth_at(1, L_PAREN) {
        p.bump();
        skip_balanced(p);
    }
    if p.tsql() && p.at(WITH_KW) && p.nth_at(1, L_PAREN) {
        let h = p.start();
        p.bump();
        skip_balanced(p);
        p.complete(h, TABLE_HINT);
    }
    if p.at(L_PAREN) && !at_paren_query(p) {
        column_list(p);
    }
    if p.at_word(b"output") {
        returning(p, OUTPUT_CLAUSE);
    }
    if p.at_word(b"overriding") {
        for _ in 0..3 {
            p.bump();
        }
    }
    match p.current() {
        VALUES_KW => {
            values_clause(p);
        }
        IDENT if p.at_word(b"value") && p.nth_at(1, L_PAREN) => {
            values_clause(p);
        }
        DEFAULT_KW => {
            p.bump();
            p.expect(VALUES_KW);
        }
        SELECT_KW | WITH_KW | L_PAREN => {
            select_stmt(p);
        }
        SET_KW => {
            set_clause(p);
        }
        EXEC_KW | EXECUTE_KW => {
            procedural::exec_stmt(p);
        }
        _ => p.error("expected `VALUES` or a query"),
    }
    if p.at(ON_KW) && p.nth_word(1, b"duplicate") {
        let c = p.start();
        p.bump();
        p.bump();
        p.bump();
        p.expect(UPDATE_KW);
        assignments(p);
        p.complete(c, ON_CONFLICT_CLAUSE);
    } else if p.at(ON_KW) && p.nth_word(1, b"conflict") {
        let c = p.start();
        p.bump();
        p.bump();
        if p.at(L_PAREN) {
            skip_balanced(p);
        } else if p.at(ON_KW) {
            p.bump();
            p.bump();
            p.name();
        }
        if p.at(WHERE_KW) {
            where_clause(p);
        }
        if p.expect(DO_KW) {
            if p.at(UPDATE_KW) {
                p.bump();
                set_clause(p);
                if p.at(WHERE_KW) {
                    where_clause(p);
                }
            } else {
                p.eat_word(b"nothing");
            }
        }
        p.complete(c, ON_CONFLICT_CLAUSE);
    }
    if p.at_word(b"returning") || p.at(RETURN_KW) && p.plsql() {
        returning(p, RETURNING_CLAUSE);
    }
    p.complete(m, INSERT_STMT)
}

pub(super) fn update(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    update_body(p, m)
}

/// `UPDATE [TOP] TableRef SET_CLAUSE [OUTPUT] [FROM] [WHERE] [ORDER BY] [LIMIT] [RETURNING]`.
fn update_body(p: &mut P<'_, '_>, m: Marker) -> CompletedMarker {
    p.bump();
    if p.at(TOP_KW) && p.tsql() {
        top_clause(p);
    }
    while p.at_any_word(&[b"low_priority", b"ignore", b"only"]) && !p.nth_at(1, SET_KW) {
        p.bump();
    }
    table_list(p);
    if p.at(SET_KW) {
        set_clause(p);
    } else {
        p.error("expected `SET`");
    }
    dml_tail(p);
    p.complete(m, UPDATE_STMT)
}

/// The clauses that `UPDATE` and `DELETE` share after their target.
fn dml_tail(p: &mut P<'_, '_>) {
    if p.at_word(b"output") {
        returning(p, OUTPUT_CLAUSE);
    }
    if p.at(FROM_KW) {
        from_clause(p);
    }
    if p.at(USING_KW) {
        let u = p.start();
        p.bump();
        table_list(p);
        p.complete(u, USING_CLAUSE);
    }
    if p.at(WHERE_KW) {
        where_clause(p);
    }
    if p.at(ORDER_KW) && p.nth_at(1, BY_KW) {
        order_by(p);
    }
    limit_clause(p);
    if p.at_word(b"returning") || p.at(RETURN_KW) && p.plsql() {
        returning(p, RETURNING_CLAUSE);
    }
    if p.at_word(b"option") && p.nth_at(1, L_PAREN) {
        let o = p.start();
        p.bump();
        skip_balanced(p);
        p.complete(o, QUERY_OPTION);
    }
}

/// `SET ASSIGNMENT {',' ASSIGNMENT}`.
pub(super) fn set_clause(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    assignments(p);
    p.complete(m, SET_CLAUSE);
}

fn assignments(p: &mut P<'_, '_>) {
    loop {
        let a = p.start();
        if p.at(L_PAREN) {
            column_list(p);
        } else if p.at(VARIABLE) {
            let v = p.start();
            p.bump();
            p.complete(v, VARIABLE_REF);
        } else if p.at_name() || is_keyword(p.current()) && p.nth_at(1, EQ) {
            let n = p.start();
            p.bump();
            while p.at(DOT) && p.nth_name(1) {
                p.bump();
                p.bump();
            }
            p.complete(n, NAME_REF);
            if p.at(L_BRACK) {
                skip_balanced(p);
            }
        } else {
            a.abandon(p.inner);
            p.error("expected a column");
            break;
        }
        if p.at(EQ) || p.at(OPERATOR) && p.tsql() || p.at(COLON_EQ) {
            p.bump();
            // T-SQL's `SET @v = column = expr`.
            if p.tsql() && (p.at_name() || p.at(VARIABLE)) && p.nth_at(1, EQ) {
                p.bump();
                p.bump();
            }
            if expr(p).is_none() {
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

pub(super) fn delete(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    delete_body(p, m)
}

/// `DELETE [TOP] [FROM] TableRef [OUTPUT] [FROM | USING ...] [WHERE] [RETURNING]`.
fn delete_body(p: &mut P<'_, '_>, m: Marker) -> CompletedMarker {
    p.bump();
    if p.at(TOP_KW) && p.tsql() {
        top_clause(p);
    }
    while p.at_any_word(&[b"low_priority", b"quick", b"ignore"]) {
        p.bump();
    }
    if p.at(FROM_KW) {
        p.bump();
    }
    if !p.at(WHERE_KW) {
        table_list(p);
    }
    dml_tail(p);
    p.complete(m, DELETE_STMT)
}

pub(super) fn merge(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    merge_body(p, m)
}

/// `MERGE [INTO] target USING source ON cond {MERGE_WHEN}`.
fn merge_body(p: &mut P<'_, '_>, m: Marker) -> CompletedMarker {
    p.bump();
    if p.at(TOP_KW) && p.tsql() {
        top_clause(p);
    }
    p.eat(INTO_KW);
    table_ref(p);
    if p.expect(USING_KW) {
        table_ref(p);
    }
    if p.at(ON_KW) {
        let c = p.start();
        p.bump();
        expr(p);
        p.complete(c, JOIN_CONDITION);
    }
    while p.at(WHEN_KW) {
        let w = p.start();
        p.bump();
        p.eat(NOT_KW);
        p.eat_word(b"matched");
        if p.at(BY_KW) {
            p.bump();
            p.bump();
        }
        if p.eat(AND_KW) {
            expr(p);
        }
        p.expect(THEN_KW);
        match p.current() {
            UPDATE_KW => {
                p.bump();
                if p.at(SET_KW) {
                    set_clause(p);
                }
                if p.at(WHERE_KW) {
                    where_clause(p);
                }
                if p.at(DELETE_KW) {
                    p.bump();
                    if p.at(WHERE_KW) {
                        where_clause(p);
                    }
                }
            }
            DELETE_KW => {
                p.bump();
                if p.at(WHERE_KW) {
                    where_clause(p);
                }
            }
            INSERT_KW => {
                p.bump();
                if p.at(L_PAREN) {
                    column_list(p);
                }
                if p.at(VALUES_KW) {
                    values_clause(p);
                } else if p.at(DEFAULT_KW) {
                    p.bump();
                    p.expect(VALUES_KW);
                }
                if p.at(WHERE_KW) {
                    where_clause(p);
                }
            }
            DO_KW => {
                p.bump();
                p.eat_word(b"nothing");
            }
            _ => p.error("expected `UPDATE`, `DELETE` or `INSERT`"),
        }
        p.complete(w, MERGE_WHEN);
    }
    if p.at_word(b"output") {
        returning(p, OUTPUT_CLAUSE);
    }
    if p.at_word(b"option") && p.nth_at(1, L_PAREN) {
        p.bump();
        skip_balanced(p);
    }
    p.complete(m, MERGE_STMT)
}

pub(super) fn truncate(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    p.eat(TABLE_KW);
    p.eat_word(b"only");
    p.if_exists();
    loop {
        if !object_name(p) {
            break;
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    skip_to_end(p, TokenSet::EMPTY);
    p.complete(m, TRUNCATE_STMT)
}

/// The kind of object a `CREATE` or `ALTER` statement is about, found by looking past its
/// modifiers, such as `OR REPLACE`, `TEMPORARY` or `DEFINER = ...`.
fn created_kind(p: &P<'_, '_>) -> (SyntaxKind, usize) {
    let mut n = 1;
    while n < 24 {
        let kind = p.nth(n);
        match kind {
            TABLE_KW | VIEW_KW | INDEX_KW | FUNCTION_KW | PROCEDURE_KW | PROC_KW | TRIGGER_KW
            | PACKAGE_KW | TYPE_KW => {
                return (kind, n);
            }
            SEMICOLON | GO_SEP | SLASH_SEP | DELIMITER_END | L_PAREN | AS_KW | IS_KW | ON_KW => {
                return (SyntaxKind::EOF, n);
            }
            SyntaxKind::EOF => return (kind, n),
            IDENT if p.nth_word(n, b"event") || p.nth_word(n, b"schema") => return (SyntaxKind::EOF, n),
            _ => n += 1,
        }
    }
    (SyntaxKind::EOF, n)
}

/// `CREATE ...` and, for routines and views, `ALTER ...` in T-SQL.
pub(super) fn create(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    let alter = p.at(ALTER_KW);
    let (kind, n) = created_kind(p);
    match kind {
        TABLE_KW if !alter => {
            // `CREATE TABLE`, also with `GLOBAL TEMPORARY`, `UNLOGGED` and the like.
            skip_n(p, n);
            create_table(p, m)
        }
        VIEW_KW => {
            skip_n(p, n);
            create_view(p, m)
        }
        INDEX_KW if !alter => {
            skip_n(p, n);
            create_index(p, m)
        }
        FUNCTION_KW | PROCEDURE_KW | PROC_KW => {
            skip_n(p, n);
            procedural::routine(
                p,
                m,
                if kind == FUNCTION_KW { CREATE_FUNCTION_STMT } else { CREATE_PROCEDURE_STMT },
            )
        }
        TRIGGER_KW => {
            skip_n(p, n);
            procedural::trigger(p, m)
        }
        PACKAGE_KW => {
            skip_n(p, n);
            procedural::package(p, m)
        }
        TYPE_KW if p.plsql() && p.nth_at(n + 1, BODY_KW) => {
            skip_n(p, n);
            procedural::package(p, m)
        }
        TABLE_KW if alter => {
            skip_n(p, n);
            alter_table(p, m)
        }
        _ => generic(p, m),
    }
}

fn skip_n(p: &mut P<'_, '_>, n: usize) {
    for _ in 0..n {
        p.bump();
    }
}

/// `CREATE TABLE [IF NOT EXISTS] name (TABLE_ELEMENTS | AS query) {option}`.
fn create_table(p: &mut P<'_, '_>, m: Marker) -> CompletedMarker {
    p.bump();
    p.if_exists();
    object_name(p);
    if p.at_word(b"of") || p.at_word(b"partition") && p.nth_word(1, b"of") {
        return generic(p, m);
    }
    if p.at(L_PAREN) && !at_paren_query(p) {
        table_elements(p);
    }
    loop {
        if p.at(AS_KW)
            && (p.nth_at(1, SELECT_KW)
                || p.nth_at(1, WITH_KW)
                || p.nth_at(1, L_PAREN)
                || p.nth_at(1, VALUES_KW))
        {
            p.bump();
            select_stmt(p);
        } else if p.at(SELECT_KW) || p.at(L_PAREN) && at_paren_query(p) {
            select_stmt(p);
        } else if p.at_terminator() || p.at_implicit_end() || p.at_set(TokenSet::new(&[R_PAREN])) {
            break;
        } else {
            let o = p.start();
            skip_balanced(p);
            while !p.at_terminator()
                && !p.at(COMMA)
                && !p.at(AS_KW)
                && !p.at_implicit_end()
                && !p.at(R_PAREN)
                && !p.at(SELECT_KW)
                && !table_option_start(p)
            {
                skip_balanced(p);
            }
            p.eat(COMMA);
            p.complete(o, TABLE_OPTION);
        }
    }
    p.complete(m, CREATE_TABLE_STMT)
}

fn table_option_start(p: &P<'_, '_>) -> bool {
    p.at_any_word(&[
        b"engine",
        b"tablespace",
        b"inherits",
        b"partition",
        b"without",
        b"strict",
        b"charset",
        b"comment",
        b"auto_increment",
        b"collate",
        b"organization",
        b"pctfree",
        b"storage",
        b"logging",
        b"nologging",
        b"compress",
        b"textimage_on",
        b"row_format",
    ]) || p.at(WITH_KW)
        || p.at(ON_KW)
        || p.at(DEFAULT_KW)
        || p.at(PARTITION_KW)
}

/// `'(' (COLUMN_DEF | TABLE_CONSTRAINT) {',' ...} ')'`.
pub(super) fn table_elements(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    loop {
        if p.at(R_PAREN) {
            break;
        }
        let before = p.pos();
        table_element(p);
        if p.pos() == before && !p.at(COMMA) {
            if p.at_terminator() {
                break;
            }
            error_bump(p, "expected a column or constraint", TokenSet::new(&[COMMA, R_PAREN]));
        }
        if !p.eat(COMMA) {
            if p.at(R_PAREN) || p.at_terminator() {
                break;
            }
            error_bump(p, "expected `,` or `)`", TokenSet::new(&[COMMA, R_PAREN]));
            if !p.eat(COMMA) {
                break;
            }
        }
    }
    p.expect(R_PAREN);
    p.complete(m, TABLE_ELEMENTS);
}

fn table_element(p: &mut P<'_, '_>) {
    if at_table_constraint(p) {
        table_constraint(p);
    } else if p.at_word(b"like") || p.at(LIKE_KW) {
        let m = p.start();
        skip_element(p);
        p.complete(m, TABLE_CONSTRAINT);
    } else if p.at_name() || is_keyword(p.current()) {
        column_def(p);
    }
}

fn at_table_constraint(p: &P<'_, '_>) -> bool {
    match p.current() {
        CONSTRAINT_KW | PRIMARY_KW | FOREIGN_KW | CHECK_KW => true,
        UNIQUE_KW => !p.nth_at(1, COMMA) && !p.nth_at(1, R_PAREN),
        KEY_KW | INDEX_KW => {
            // `KEY name (columns)` or `INDEX (columns)` against a column called `key`.
            p.nth_at(1, L_PAREN) && !p.nth_at(2, INT)
                || p.nth_name(1) && p.nth_at(2, L_PAREN) && !p.nth_at(3, INT)
                || p.nth_name(1) && p.nth_word(2, b"using")
                || p.nth_name(1) && (p.nth_word(2, b"clustered") || p.nth_word(2, b"nonclustered"))
        }
        IDENT => {
            (p.at_word(b"fulltext") || p.at_word(b"spatial"))
                && (p.nth_at(1, KEY_KW) || p.nth_at(1, INDEX_KW))
                || p.at_word(b"exclude") && (p.nth_at(1, USING_KW) || p.nth_at(1, L_PAREN))
                || p.at_word(b"period") && p.nth_at(1, FOR_KW)
        }
        _ => false,
    }
}

/// `[CONSTRAINT name] (PRIMARY KEY | UNIQUE | FOREIGN KEY | CHECK | KEY | INDEX) ...`.
fn table_constraint(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.eat(CONSTRAINT_KW) && !p.at(PRIMARY_KW) && !p.at(UNIQUE_KW) && !p.at(FOREIGN_KW) && !p.at(CHECK_KW) {
        p.name();
    }
    if p.at(CHECK_KW) {
        p.bump();
        if p.at(L_PAREN) {
            p.bump();
            expr(p);
            p.expect(R_PAREN);
        }
    }
    if p.at(FOREIGN_KW) {
        p.bump();
        p.eat(KEY_KW);
        if p.at_name() && !p.at(L_PAREN) {
            p.bump();
        }
        if p.at(L_PAREN) {
            column_list(p);
        }
        if p.at(REFERENCES_KW) {
            references(p);
        }
    }
    skip_element(p);
    p.complete(m, TABLE_CONSTRAINT);
}

/// `REFERENCES name [(columns)] {action}`.
fn references(p: &mut P<'_, '_>) {
    p.bump();
    object_name(p);
    if p.at(L_PAREN) {
        column_list(p);
    }
}

/// The rest of a table element, up to `,` or `)`.
fn skip_element(p: &mut P<'_, '_>) {
    while !p.at(COMMA) && !p.at(R_PAREN) && !p.at_terminator() {
        skip_balanced(p);
    }
}

/// `name DATA_TYPE {COLUMN_CONSTRAINT}`.
pub(super) fn column_def(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if !p.at(COMMA) && !p.at(R_PAREN) && !p.at_terminator() && !at_column_constraint(p) {
        if p.at(AS_KW) {
            // A computed column in T-SQL: `name AS (expr)`.
            p.bump();
            expr(p);
        } else {
            data_type(p);
        }
    }
    while !p.at(COMMA) && !p.at(R_PAREN) && !p.at_terminator() && !p.at_implicit_end() {
        if at_column_constraint(p) {
            column_constraint(p);
        } else {
            skip_balanced(p);
        }
    }
    p.complete(m, COLUMN_DEF);
}

fn at_column_constraint(p: &P<'_, '_>) -> bool {
    matches!(
        p.current(),
        CONSTRAINT_KW | PRIMARY_KW | UNIQUE_KW | CHECK_KW | REFERENCES_KW | DEFAULT_KW | NULL_KW
    ) || p.at(NOT_KW) && p.nth_at(1, NULL_KW)
}

fn column_constraint(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.eat(CONSTRAINT_KW) {
        p.name();
    }
    match p.current() {
        NOT_KW => {
            p.bump();
            p.bump();
        }
        NULL_KW => p.bump(),
        PRIMARY_KW | UNIQUE_KW => {
            p.bump();
            p.eat(KEY_KW);
        }
        CHECK_KW => {
            p.bump();
            if p.at(L_PAREN) {
                p.bump();
                expr(p);
                p.expect(R_PAREN);
            }
        }
        REFERENCES_KW => references(p),
        DEFAULT_KW => {
            p.bump();
            if expr(p).is_none() {
                p.error("expected a default value");
            }
        }
        _ => {}
    }
    p.complete(m, COLUMN_CONSTRAINT);
}

/// `CREATE VIEW [IF NOT EXISTS] name [(columns)] [WITH ...] AS query [WITH CHECK OPTION]`.
fn create_view(p: &mut P<'_, '_>, m: Marker) -> CompletedMarker {
    p.bump();
    p.if_exists();
    object_name(p);
    if p.at(L_PAREN) {
        column_list(p);
    }
    while !p.at(AS_KW) && !p.at_terminator() && !p.at_implicit_end() {
        skip_balanced(p);
    }
    if p.expect(AS_KW) {
        select_stmt(p);
    }
    if p.at(WITH_KW) && !p.nth_at(1, L_PAREN) {
        while !p.at_terminator() && !p.at_implicit_end() {
            p.bump();
        }
    }
    p.complete(m, CREATE_VIEW_STMT)
}

/// `CREATE INDEX [name] ON table [USING method] '(' columns ')' {option} [WHERE cond]`.
fn create_index(p: &mut P<'_, '_>, m: Marker) -> CompletedMarker {
    p.bump();
    while !p.at(ON_KW) && !p.at_terminator() && !p.at(L_PAREN) {
        p.bump();
    }
    if p.eat(ON_KW) {
        p.eat_word(b"only");
        object_name(p);
    }
    while !p.at(L_PAREN) && !p.at_terminator() && !p.at_implicit_end() {
        p.bump();
    }
    if p.at(L_PAREN) {
        let c = p.start();
        p.bump();
        expr_list_until(p, R_PAREN);
        while !p.at(R_PAREN) && !p.at_terminator() {
            skip_balanced(p);
        }
        p.expect(R_PAREN);
        p.complete(c, INDEX_COLUMNS);
    }
    while !p.at_terminator() && !p.at_implicit_end() {
        if p.at(WHERE_KW) {
            where_clause(p);
        } else {
            skip_balanced(p);
        }
    }
    p.complete(m, CREATE_INDEX_STMT)
}

/// `ALTER TABLE [IF EXISTS] name ALTER_ACTION {',' ALTER_ACTION}`.
fn alter_table(p: &mut P<'_, '_>, m: Marker) -> CompletedMarker {
    p.bump();
    p.if_exists();
    p.eat_word(b"only");
    object_name(p);
    let mut adding = false;
    loop {
        if p.at_terminator() || p.at_implicit_end() {
            break;
        }
        let a = p.start();
        if p.at(WITH_KW) && (p.nth_word(1, b"check") || p.nth_at(1, CHECK_KW) || p.nth_word(1, b"nocheck")) {
            p.bump();
            p.bump();
        }
        if p.at(ADD_KW) {
            adding = true;
            p.bump();
            if p.at(COLUMN_KW) {
                p.bump();
            }
            p.if_exists();
            if at_table_constraint(p) {
                table_constraint(p);
            } else if p.at(L_PAREN) {
                table_elements(p);
            } else if p.at_name() {
                column_def(p);
            }
        } else if adding
            && p.at_name()
            && !p.at_any_word(&[b"drop", b"alter", b"modify", b"rename", b"change"])
            && !p.at(DROP_KW)
            && !p.at(ALTER_KW)
        {
            // T-SQL's `ADD a INT, b INT`.
            column_def(p);
        } else {
            adding = false;
        }
        while !p.at(COMMA) && !p.at_terminator() && !p.at_implicit_end() {
            skip_balanced(p);
        }
        p.complete(a, ALTER_ACTION);
        if !p.eat(COMMA) {
            break;
        }
    }
    p.complete(m, ALTER_TABLE_STMT)
}

/// `DROP kind [IF EXISTS] name {',' name} {option}`.
#[allow(clippy::too_many_lines, reason = "a list of the kinds of objects")]
pub(super) fn drop(p: &mut P<'_, '_>) -> CompletedMarker {
    const KINDS: &[&[u8]] = &[
        b"materialized",
        b"temporary",
        b"concurrently",
        b"user",
        b"role",
        b"extension",
        b"synonym",
        b"foreign",
        b"domain",
        b"rule",
        b"policy",
        b"event",
        b"server",
        b"login",
        b"aggregate",
        b"operator",
        b"collation",
        b"publication",
        b"subscription",
        b"statistics",
        b"tablespace",
        b"owned",
        b"cast",
        b"conversion",
        b"text",
        b"search",
        b"configuration",
        b"dictionary",
        b"parser",
        b"template",
        b"family",
        b"class",
        b"access",
        b"method",
        b"transform",
        b"language",
        b"routine",
        b"assembly",
        b"default",
        b"fulltext",
        b"catalog",
        b"external",
        b"data",
        b"source",
        b"file",
        b"format",
        b"credential",
        b"scoped",
        b"partition",
        b"function",
        b"master",
        b"key",
        b"certificate",
        b"symmetric",
        b"asymmetric",
        b"queue",
        b"service",
        b"contract",
        b"message",
        b"route",
        b"endpoint",
        b"application",
        b"workload",
        b"group",
    ];
    let m = p.start();
    p.bump();
    while matches!(
        p.current(),
        TABLE_KW
            | VIEW_KW
            | INDEX_KW
            | FUNCTION_KW
            | PROCEDURE_KW
            | PROC_KW
            | TRIGGER_KW
            | PACKAGE_KW
            | BODY_KW
            | TYPE_KW
            | SEQUENCE_KW
            | SCHEMA_KW
            | DATABASE_KW
            | PUBLIC_KW
    ) || p.at_any_word(KINDS) && !p.nth_at(1, SEMICOLON) && !p.nth_at(1, COMMA)
    {
        p.bump();
        if p.at(IF_KW) {
            break;
        }
    }
    p.if_exists();
    loop {
        if !object_name(p) {
            break;
        }
        if p.at(L_PAREN) {
            skip_balanced(p);
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    skip_to_end(p, TokenSet::EMPTY);
    p.complete(m, DROP_STMT)
}

/// `GRANT ...` or `REVOKE ...`, kept as tokens: what rules need is who receives what.
pub(super) fn grant(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    let kind = if p.at(GRANT_KW) { GRANT_STMT } else { REVOKE_STMT };
    p.bump();
    skip_to_end(p, TokenSet::EMPTY);
    p.complete(m, kind)
}
