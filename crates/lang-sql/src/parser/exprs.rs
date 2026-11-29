//! Expressions and data types.

use tx0_syntax::{CompletedMarker, SyntaxKind, TokenSet};

use super::query::{order_by_items, select_stmt};
use super::{P, error_bump, skip_balanced};
use crate::Dialect;
use crate::kind::*;

/// Keywords that may stand for a column or another name in an expression. The others end
/// the expression or start a construct of their own.
const NAME_KEYWORDS: TokenSet = TokenSet::new(&[
    ADD_KW,
    BODY_KW,
    BREAK_KW,
    CALL_KW,
    CATCH_KW,
    CLOSE_KW,
    COLUMN_KW,
    COMMIT_KW,
    CONTINUE_KW,
    CURSOR_KW,
    DATABASE_KW,
    DEALLOCATE_KW,
    DO_KW,
    EXCEPTION_KW,
    EXIT_KW,
    FUNCTION_KW,
    GOTO_KW,
    HANDLER_KW,
    IMMEDIATE_KW,
    INDEX_KW,
    KEY_KW,
    LANGUAGE_KW,
    NULLS_KW,
    OPEN_KW,
    PACKAGE_KW,
    PARTITION_KW,
    PRAGMA_KW,
    PRINT_KW,
    PROC_KW,
    PROCEDURE_KW,
    PUBLIC_KW,
    RAISE_KW,
    RECURSIVE_KW,
    REPEAT_KW,
    RETURNS_KW,
    ROLLBACK_KW,
    SAVEPOINT_KW,
    SCHEMA_KW,
    SEQUENCE_KW,
    THROW_KW,
    TOP_KW,
    TRAN_KW,
    TRANSACTION_KW,
    TRIGGER_KW,
    TRY_KW,
    TYPE_KW,
    UNTIL_KW,
    USE_KW,
    VIEW_KW,
    TABLE_KW,
    OVER_KW,
    WINDOW_KW,
    VALUES_KW,
    MINUS_KW,
    LIMIT_KW,
    OFFSET_KW,
    ESCAPE_KW,
    DEFAULT_KW,
]);

/// Keywords that cannot be function names, although `(` may follow them.
const NOT_CALLABLE: TokenSet = TokenSet::new(&[
    SELECT_KW, IN_KW, EXISTS_KW, AND_KW, OR_KW, NOT_KW, ON_KW, USING_KW, AS_KW, FROM_KW, WHERE_KW, WITH_KW,
    OVER_KW, THEN_KW, ELSE_KW, WHEN_KW, INTO_KW, JOIN_KW, CASE_KW, END_KW, IS_KW, LIKE_KW, BETWEEN_KW,
    UNION_KW,
]);

/// Whether an expression can start here.
pub(super) fn at_expr_start(p: &P<'_, '_>) -> bool {
    let kind = p.current();
    match kind {
        INT | FLOAT | STRING | VARIABLE | IDENT | QUOTED_IDENT | L_PAREN | MINUS | PLUS | TILDE | STAR
        | NULL_KW | TRUE_KW | FALSE_KW | CASE_KW | CAST_KW | EXISTS_KW | NOT_KW | INTERVAL_KW
        | DEFAULT_KW => true,
        ANY_KW | SOME_KW | ALL_KW => p.nth_at(1, L_PAREN),
        BANG => p.dialect == Dialect::MySql,
        OPERATOR | L_BRACK => p.dialect == Dialect::Postgres,
        _ if is_keyword(kind) => {
            NAME_KEYWORDS.contains(kind) || p.nth_at(1, L_PAREN) && !NOT_CALLABLE.contains(kind)
        }
        _ => false,
    }
}

/// Parses an expression, or reports that one is missing.
pub(super) fn expr(p: &mut P<'_, '_>) -> Option<CompletedMarker> {
    expr_bp(p, 0)
}

/// The target of an assignment written with `=`, which must not take the `=` as a
/// comparison.
pub(super) fn assignment_target(p: &mut P<'_, '_>) -> Option<CompletedMarker> {
    expr_bp(p, 41)
}

/// An expression that binds tighter than `AND`, for `BETWEEN a AND b`.
fn expr_above_and(p: &mut P<'_, '_>) -> Option<CompletedMarker> {
    expr_bp(p, 31)
}

/// Binding power of a binary operator, or `None` if the token is not one here.
fn infix_power(p: &P<'_, '_>) -> Option<u8> {
    let kind = p.current();
    Some(match kind {
        COLON_EQ if p.dialect == Dialect::MySql => 5,
        OR_KW => 10,
        PIPE2 if p.dialect == Dialect::MySql => 10,
        AND_KW => 20,
        EQ | EQ2 | NEQ | LT | GT | LT_EQ | GT_EQ => 40,
        OPERATOR | ARROW | ARROW2 | TILDE => 50,
        PIPE2 => 55,
        PIPE | AMP | CARET | SHL | SHR => 57,
        PLUS | MINUS => 60,
        STAR | SLASH | PERCENT => 70,
        IDENT if p.at_word(b"xor") => 15,
        IDENT if p.at_word(b"div") || p.at_word(b"mod") => 70,
        _ => return None,
    })
}

fn expr_bp(p: &mut P<'_, '_>, min: u8) -> Option<CompletedMarker> {
    if !p.enter() {
        return None;
    }
    let lhs = prefix(p, min);
    let result = lhs.map(|lhs| infix_loop(p, lhs, min));
    p.leave();
    result
}

fn prefix(p: &mut P<'_, '_>, min: u8) -> Option<CompletedMarker> {
    let kind = p.current();
    let unary = match kind {
        NOT_KW => Some(30),
        MINUS | PLUS | TILDE => Some(80),
        BANG if p.dialect == Dialect::MySql => Some(80),
        OPERATOR if p.dialect == Dialect::Postgres => Some(80),
        IDENT if p.at_word(b"prior") && p.dialect == Dialect::PlSql => Some(80),
        IDENT if p.at_word(b"connect_by_root") && p.dialect == Dialect::PlSql => Some(80),
        _ => None,
    };
    if let Some(power) = unary {
        // `NOT EXISTS`, `NOT IN` at the start are parsed as a prefix `NOT` all the same.
        let m = p.start();
        p.bump();
        let _ = min;
        if expr_bp(p, power).is_none() {
            p.error("expected an expression");
        }
        return Some(p.complete(m, PREFIX_EXPR));
    }
    let lhs = primary(p)?;
    Some(postfix(p, lhs))
}

#[allow(clippy::too_many_lines, reason = "the operators of all dialects, which read best in one place")]
fn infix_loop(p: &mut P<'_, '_>, mut lhs: CompletedMarker, min: u8) -> CompletedMarker {
    loop {
        // Tests and comparisons that are written with words.
        let negated = p.at(NOT_KW);
        let test = usize::from(negated);
        let kind = p.nth(test);
        let is_test = match kind {
            IN_KW | BETWEEN_KW | LIKE_KW => true,
            IDENT => {
                let n = test;
                p.nth_word(n, b"ilike")
                    || p.nth_word(n, b"rlike")
                    || p.nth_word(n, b"regexp")
                    || p.nth_word(n, b"glob")
                    || p.nth_word(n, b"similar") && p.nth_at(n + 1, TO_KW)
                    || p.nth_word(n, b"match") && p.dialect == Dialect::Sqlite
            }
            _ => false,
        };
        if is_test && min < 40 {
            let m = p.precede(lhs);
            p.eat(NOT_KW);
            lhs = match kind {
                IN_KW => {
                    p.bump();
                    in_list(p);
                    p.complete(m, IN_EXPR)
                }
                BETWEEN_KW => {
                    p.bump();
                    p.eat_word(b"symmetric");
                    p.eat_word(b"asymmetric");
                    if expr_above_and(p).is_none() {
                        p.error("expected an expression");
                    }
                    p.expect(AND_KW);
                    if expr_above_and(p).is_none() {
                        p.error("expected an expression");
                    }
                    p.complete(m, BETWEEN_EXPR)
                }
                _ => {
                    if p.at_word(b"similar") {
                        p.bump();
                    }
                    p.bump();
                    p.eat(ALL_KW);
                    p.eat(ANY_KW);
                    if expr_bp(p, 41).is_none() {
                        p.error("expected a pattern");
                    }
                    if p.eat(ESCAPE_KW) && expr_bp(p, 41).is_none() {
                        p.error("expected an escape character");
                    }
                    p.complete(m, LIKE_EXPR)
                }
            };
            continue;
        }
        if p.at(IS_KW) && min < 40 {
            let m = p.precede(lhs);
            p.bump();
            p.eat(NOT_KW);
            if p.eat(DISTINCT_KW) {
                p.expect(FROM_KW);
                if expr_bp(p, 41).is_none() {
                    p.error("expected an expression");
                }
            } else if p.at(NULL_KW) || p.at(TRUE_KW) || p.at(FALSE_KW) || p.at_name() {
                // `NULL`, `TRUE`, `UNKNOWN`, `NAN`, `JSON`, `OF TYPE (...)`, `A SET`.
                p.bump();
                if p.at(L_PAREN) {
                    skip_balanced(p);
                }
            } else {
                p.error("expected `NULL`, `TRUE`, `FALSE` or `DISTINCT FROM`");
            }
            lhs = p.complete(m, IS_EXPR);
            continue;
        }
        if (p.at_word(b"isnull") || p.at_word(b"notnull")) && p.dialect == Dialect::Postgres && min < 40 {
            let m = p.precede(lhs);
            p.bump();
            lhs = p.complete(m, IS_EXPR);
            continue;
        }
        if p.plsql() && (p.nth_word(test, b"member") || p.nth_word(test, b"submultiset")) && min < 40 {
            let m = p.precede(lhs);
            p.eat(NOT_KW);
            p.bump();
            p.eat_word(b"of");
            if expr_bp(p, 41).is_none() {
                p.error("expected a collection");
            }
            lhs = p.complete(m, BINARY_EXPR);
            continue;
        }
        let Some(power) = infix_power(p) else { break };
        if power <= min {
            break;
        }
        let m = p.precede(lhs);
        p.bump();
        if power == 40 && (p.at(ANY_KW) || p.at(SOME_KW) || p.at(ALL_KW)) && p.nth_at(1, L_PAREN) {
            let q = p.start();
            p.bump();
            paren_query_or_exprs(p);
            p.complete(q, QUANTIFIED_EXPR);
        } else if expr_bp(p, power).is_none() {
            p.error("expected an expression");
        }
        lhs = p.complete(m, BINARY_EXPR);
    }
    lhs
}

/// The operand of `IN`: a parenthesized list or query, or in PostgreSQL also a subquery
/// alone.
fn in_list(p: &mut P<'_, '_>) {
    if p.at(L_PAREN) {
        paren_query_or_exprs(p);
    } else if expr_bp(p, 80).is_none() {
        p.error("expected a list");
    }
}

/// `'(' Query ')'` as a `SUBQUERY`, or `'(' Expr {',' Expr} ')'` as an `EXPR_LIST`.
fn paren_query_or_exprs(p: &mut P<'_, '_>) {
    if at_subquery(p) {
        subquery(p);
        return;
    }
    let m = p.start();
    p.bump();
    expr_list_until(p, R_PAREN);
    p.expect(R_PAREN);
    p.complete(m, EXPR_LIST);
}

/// Whether `(` opens a query: `(` followed by `SELECT`, `WITH` or `VALUES`, possibly after
/// more `(`.
pub(super) fn at_paren_query(p: &P<'_, '_>) -> bool {
    let mut n = 0;
    while p.nth_at(n, L_PAREN) && n < 64 {
        n += 1;
    }
    n > 0 && matches!(p.nth(n), SELECT_KW | WITH_KW)
        || n == 1 && p.nth_at(1, VALUES_KW) && p.nth_at(2, L_PAREN)
}

/// Whether `(` opens a query directly: `(SELECT`, `(WITH`, `(VALUES (`. In expressions a
/// second `(` starts an expression, as in `((SELECT 1) + 1)`.
pub(super) fn at_subquery(p: &P<'_, '_>) -> bool {
    p.at(L_PAREN)
        && (matches!(p.nth(1), SELECT_KW | WITH_KW) || p.nth_at(1, VALUES_KW) && p.nth_at(2, L_PAREN))
}

/// `'(' SELECT_STMT ')'`.
pub(super) fn subquery(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    select_stmt(p);
    while !p.at(R_PAREN) && !p.at_terminator() && !p.at_eof() {
        error_bump(p, "expected `)`", TokenSet::EMPTY);
    }
    p.expect(R_PAREN);
    p.complete(m, SUBQUERY)
}

/// Comma-separated expressions up to `close`, which is left for the caller.
pub(super) fn expr_list_until(p: &mut P<'_, '_>, close: SyntaxKind) {
    loop {
        if p.at(close) {
            break;
        }
        let before = p.pos();
        if expr(p).is_none() && p.pos() == before && !p.at(COMMA) {
            if p.at_terminator() || p.at(R_PAREN) || p.at(R_BRACK) {
                p.error("expected an expression");
                break;
            }
            error_bump(p, "expected an expression", TokenSet::new(&[COMMA]));
        }
        if !p.eat(COMMA) {
            break;
        }
    }
}

#[allow(clippy::too_many_lines, reason = "one case per kind of operand")]
fn primary(p: &mut P<'_, '_>) -> Option<CompletedMarker> {
    let kind = p.current();
    let m = p.start();
    let done = match kind {
        STRING => {
            p.bump();
            // Adjacent strings are one string in the standard and in MySQL.
            while p.at(STRING) {
                p.bump();
            }
            p.complete(m, LITERAL)
        }
        INT | FLOAT | NULL_KW | TRUE_KW | FALSE_KW | DEFAULT_KW => {
            p.bump();
            p.complete(m, LITERAL)
        }
        VARIABLE => {
            p.bump();
            let mut dotted = false;
            while p.at(DOT) && (p.nth_name(1) || p.nth_at(1, STAR)) {
                p.bump();
                p.bump();
                dotted = true;
            }
            let reference = p.complete(m, VARIABLE_REF);
            if dotted && p.at(L_PAREN) {
                // A method of a variable, such as T-SQL's `@xml.value(...)`.
                let call = p.precede(reference);
                arg_list(p);
                p.complete(call, CALL_EXPR)
            } else {
                reference
            }
        }
        STAR => {
            p.bump();
            p.complete(m, STAR_EXPR)
        }
        L_PAREN => {
            m.abandon(p.inner);
            return Some(paren(p));
        }
        L_BRACK if p.dialect == Dialect::Postgres => {
            p.bump();
            expr_list_until(p, R_BRACK);
            p.expect(R_BRACK);
            p.complete(m, ARRAY_EXPR)
        }
        CASE_KW => {
            m.abandon(p.inner);
            return Some(case_expr(p));
        }
        CAST_KW => {
            m.abandon(p.inner);
            return Some(cast_expr(p));
        }
        EXISTS_KW if p.nth_at(1, L_PAREN) => {
            p.bump();
            if at_subquery(p) {
                subquery(p);
            } else {
                paren(p);
            }
            p.complete(m, EXISTS_EXPR)
        }
        ANY_KW | SOME_KW | ALL_KW if p.nth_at(1, L_PAREN) => {
            p.bump();
            paren_query_or_exprs(p);
            p.complete(m, QUANTIFIED_EXPR)
        }
        INTERVAL_KW
            if matches!(p.nth(1), STRING | INT | FLOAT | VARIABLE | L_PAREN | MINUS)
                || p.nth_at(1, IDENT) && !p.nth_at(2, COMMA) =>
        {
            p.bump();
            if expr_bp(p, 80).is_none() {
                p.error("expected an interval");
            }
            interval_units(p);
            p.complete(m, INTERVAL_EXPR)
        }
        IDENT if p.at_word(b"next") && p.nth_word(1, b"value") && p.nth_at(2, FOR_KW) => {
            p.bump();
            p.bump();
            p.bump();
            super::object_name(p);
            p.complete(m, CALL_EXPR)
        }
        IDENT if p.nth_at(1, STRING) && is_typed_literal_prefix(p) => {
            p.bump();
            p.bump();
            p.complete(m, LITERAL)
        }
        IDENT
            if p.at_word(b"array")
                && (p.nth_at(1, L_BRACK) || p.nth_at(1, L_PAREN) && p.dialect == Dialect::Postgres) =>
        {
            p.bump();
            if p.at(L_BRACK) {
                p.bump();
                expr_list_until(p, R_BRACK);
                p.expect(R_BRACK);
            } else {
                paren_query_or_exprs(p);
            }
            p.complete(m, ARRAY_EXPR)
        }
        _ if kind == IDENT
            || kind == QUOTED_IDENT
            || is_keyword(kind)
                && (NAME_KEYWORDS.contains(kind) || p.nth_at(1, L_PAREN) && !NOT_CALLABLE.contains(kind)) =>
        {
            m.abandon(p.inner);
            return Some(name_or_call(p));
        }
        _ => {
            m.abandon(p.inner);
            return None;
        }
    };
    Some(done)
}

/// `DATE '2020-01-01'`, `TIMESTAMP '...'`, PostgreSQL's `int4 '1'`: a type name and a
/// string. Only the common ones, since a name and a string after it can also be an
/// expression and an alias in a select list.
fn is_typed_literal_prefix(p: &P<'_, '_>) -> bool {
    p.at_any_word(&[
        b"date",
        b"time",
        b"timestamp",
        b"timestamptz",
        b"json",
        b"jsonb",
        b"uuid",
        b"inet",
        b"bytea",
        b"interval",
        b"numeric",
        b"decimal",
        b"point",
        b"box",
        b"xml",
    ])
}

/// The units after an interval: `DAY`, `HOUR TO SECOND`, `YEAR(2) TO MONTH`.
fn interval_units(p: &mut P<'_, '_>) {
    const UNITS: &[&[u8]] = &[
        b"year",
        b"years",
        b"month",
        b"months",
        b"day",
        b"days",
        b"hour",
        b"hours",
        b"minute",
        b"minutes",
        b"second",
        b"seconds",
        b"week",
        b"weeks",
        b"quarter",
        b"microsecond",
        b"millisecond",
        b"day_hour",
        b"day_minute",
        b"day_second",
        b"hour_minute",
        b"hour_second",
        b"minute_second",
        b"year_month",
    ];
    while p.at_any_word(UNITS) {
        p.bump();
        if p.at(L_PAREN) {
            skip_balanced(p);
        }
        if p.at(TO_KW) && p.nth_at(1, IDENT) {
            p.bump();
        }
    }
}

/// `(` starts a subquery, a parenthesized expression or a row.
fn paren(p: &mut P<'_, '_>) -> CompletedMarker {
    if at_subquery(p) {
        let sub = subquery(p);
        return sub;
    }
    let m = p.start();
    p.bump();
    if p.eat(R_PAREN) {
        return p.complete(m, ROW_EXPR);
    }
    let mut count = 0;
    loop {
        if expr(p).is_none() && !p.at(COMMA) {
            error_bump(p, "expected an expression", TokenSet::new(&[COMMA, R_PAREN]));
        }
        count += 1;
        if !p.eat(COMMA) {
            break;
        }
    }
    p.expect(R_PAREN);
    p.complete(m, if count == 1 { PAREN_EXPR } else { ROW_EXPR })
}

/// `CASE [Expr] WHEN_CLAUSE+ [ELSE_CLAUSE] END`.
fn case_expr(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    if !p.at(WHEN_KW) {
        expr(p);
    }
    while p.at(WHEN_KW) {
        let w = p.start();
        p.bump();
        if expr(p).is_none() {
            p.error("expected a condition");
        }
        p.expect(THEN_KW);
        if expr(p).is_none() {
            p.error("expected a result");
        }
        p.complete(w, WHEN_CLAUSE);
    }
    if p.at(ELSE_KW) {
        let e = p.start();
        p.bump();
        if expr(p).is_none() {
            p.error("expected a result");
        }
        p.complete(e, ELSE_CLAUSE);
    }
    p.expect(END_KW);
    p.complete(m, CASE_EXPR)
}

/// `CAST '(' Expr AS DATA_TYPE ')'`, and PostgreSQL's `CAST(x AS t ARRAY)`, MySQL's
/// `CAST(x AS CHAR CHARACTER SET utf8)`.
fn cast_expr(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    if p.expect(L_PAREN) {
        if expr(p).is_none() {
            p.error("expected an expression");
        }
        if p.expect(AS_KW) {
            data_type(p);
        }
        while !p.at(R_PAREN) && !p.at_terminator() {
            skip_balanced(p);
        }
        p.expect(R_PAREN);
    }
    p.complete(m, CAST_EXPR)
}

/// A name, a qualified name, a qualified star, or a call, with what may follow a call.
fn name_or_call(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    let mut star = false;
    while (p.at(DOT) || p.at(DOT2) && p.tsql())
        && (p.nth_name(1) || p.nth_at(1, STAR) || p.nth_at(1, VARIABLE))
    {
        p.bump();
        star = p.at(STAR);
        p.bump();
        if star {
            break;
        }
    }
    if star {
        return p.complete(m, STAR_EXPR);
    }
    let name = p.complete(m, NAME_REF);
    if p.at(L_PAREN) {
        if p.plsql() && p.nth_at(1, PLUS) && p.nth_at(2, R_PAREN) {
            let mark = p.precede(name);
            p.bump();
            p.bump();
            p.bump();
            return p.complete(mark, OUTER_JOIN_MARK);
        }
        let call = p.precede(name);
        arg_list(p);
        let mut done = p.complete(call, CALL_EXPR);
        done = call_suffixes(p, done);
        return done;
    }
    if p.plsql() && p.at(PERCENT) && p.nth_name(1) {
        let attr = p.precede(name);
        p.bump();
        p.bump();
        return p.complete(attr, ATTRIBUTE_EXPR);
    }
    name
}

/// What may follow a call: `WITHIN GROUP (...)`, `FILTER (WHERE ...)`, `OVER (...)`,
/// Oracle's `KEEP (...)`, `IGNORE NULLS`.
fn call_suffixes(p: &mut P<'_, '_>, mut done: CompletedMarker) -> CompletedMarker {
    loop {
        if p.at_word(b"within") && p.nth_at(1, GROUP_KW) && p.nth_at(2, L_PAREN) {
            let m = p.precede(done);
            p.bump();
            p.bump();
            window_spec(p);
            done = p.complete(m, CALL_EXPR);
        } else if p.at_word(b"filter") && p.nth_at(1, L_PAREN) {
            let m = p.precede(done);
            let f = p.start();
            p.bump();
            p.bump();
            if p.eat(WHERE_KW) && expr(p).is_none() {
                p.error("expected a condition");
            }
            p.expect(R_PAREN);
            p.complete(f, FILTER_CLAUSE);
            done = p.complete(m, CALL_EXPR);
        } else if p.at_word(b"keep") && p.nth_at(1, L_PAREN) {
            let m = p.precede(done);
            p.bump();
            skip_balanced(p);
            done = p.complete(m, CALL_EXPR);
        } else if (p.at_word(b"ignore") || p.at_word(b"respect")) && p.nth_at(1, NULLS_KW) {
            let m = p.precede(done);
            p.bump();
            p.bump();
            done = p.complete(m, CALL_EXPR);
        } else if p.at(OVER_KW) {
            let m = p.precede(done);
            let o = p.start();
            p.bump();
            if p.at(L_PAREN) {
                window_spec(p);
            } else {
                p.name();
            }
            p.complete(o, OVER_CLAUSE);
            done = p.complete(m, CALL_EXPR);
        } else {
            return done;
        }
    }
}

/// `'(' [name] [PARTITION BY ...] [ORDER BY ...] [frame] ')'`.
pub(super) fn window_spec(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.at_name()
        && !p.at(PARTITION_KW)
        && !p.at_word(b"rows")
        && !p.at_word(b"range")
        && !p.at_word(b"groups")
    {
        p.bump();
    }
    if p.at(PARTITION_KW) && p.nth_at(1, BY_KW) {
        p.bump();
        p.bump();
        expr_list_until(p, R_PAREN);
    }
    if p.at(ORDER_KW) && p.nth_at(1, BY_KW) {
        let o = p.start();
        p.bump();
        p.bump();
        order_by_items(p);
        p.complete(o, ORDER_BY_CLAUSE);
    }
    while !p.at(R_PAREN) && !p.at_terminator() {
        // The frame: `ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW` and the like.
        if expr(p).is_none() {
            skip_balanced(p);
        }
    }
    p.expect(R_PAREN);
    p.complete(m, WINDOW_SPEC);
}

/// `'(' [ALL | DISTINCT] arg {',' arg} ')'`. Arguments may hold keyword-introduced parts,
/// as in `EXTRACT(YEAR FROM d)`, `SUBSTRING(s FROM 1 FOR 2)`, `TRIM(LEADING '0' FROM s)`,
/// `STRING_AGG(x, ',' ORDER BY y)` or `GROUP_CONCAT(x SEPARATOR ',')`, and named
/// arguments `name => value`.
pub(super) fn arg_list(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.at(DISTINCT_KW) || p.at(ALL_KW) && !p.nth_at(1, L_PAREN) || p.at_word(b"unique") {
        p.bump();
    }
    loop {
        if p.at(R_PAREN) {
            break;
        }
        let before = p.pos();
        argument(p);
        if p.pos() == before {
            if p.at(COMMA) {
                p.error("expected an argument");
            } else if p.at_terminator() {
                break;
            } else {
                error_bump(p, "expected an argument", TokenSet::new(&[COMMA, R_PAREN]));
            }
        }
        if !p.eat(COMMA) {
            if p.at(R_PAREN) || p.at_terminator() || p.at_eof() {
                break;
            }
            // Something the argument grammar did not expect: keep it inside the list.
            error_bump(p, "expected `,` or `)`", TokenSet::new(&[COMMA, R_PAREN]));
            if !p.eat(COMMA) && !p.at(R_PAREN) {
                break;
            }
        }
    }
    p.expect(R_PAREN);
    p.complete(m, ARG_LIST);
}

fn argument(p: &mut P<'_, '_>) {
    if p.at_name() && (p.nth_at(1, FAT_ARROW) || p.nth_at(1, COLON_EQ) && p.dialect == Dialect::Postgres) {
        let m = p.start();
        p.bump();
        p.bump();
        if expr(p).is_none() {
            p.error("expected an expression");
        }
        p.complete(m, NAMED_ARG);
        return;
    }
    if p.at(SELECT_KW) || p.at(WITH_KW) {
        // `EXISTS`-like functions taking a bare query, such as `ARRAY(SELECT ...)`.
        select_stmt(p);
        return;
    }
    let mut first = true;
    loop {
        let parsed = if p.at(ORDER_KW) && p.nth_at(1, BY_KW) {
            let o = p.start();
            p.bump();
            p.bump();
            order_by_items(p);
            p.complete(o, ORDER_BY_CLAUSE);
            true
        } else if p.at(FROM_KW)
            || p.at(FOR_KW)
            || p.at(IN_KW)
            || p.at(AS_KW)
            || p.at(USING_KW)
            || p.at_word(b"separator")
        {
            if first {
                p.error("expected an expression");
            }
            let as_type = p.at(AS_KW);
            p.bump();
            if as_type {
                data_type(p);
            } else if expr(p).is_none() && !p.at(R_PAREN) {
                p.bump();
            }
            true
        } else if first || at_expr_start(p) && !p.at(STAR) {
            expr(p).is_some()
        } else {
            false
        };
        first = false;
        if !parsed || p.at(COMMA) || p.at(R_PAREN) || p.at_terminator() {
            break;
        }
    }
}

/// Postfix operators: `::` casts, subscripts, `COLLATE`, `AT TIME ZONE`.
fn postfix(p: &mut P<'_, '_>, mut lhs: CompletedMarker) -> CompletedMarker {
    loop {
        if p.at(COLON2) {
            let m = p.precede(lhs);
            p.bump();
            data_type(p);
            lhs = p.complete(m, POSTFIX_CAST);
        } else if p.at(L_BRACK) && p.dialect == Dialect::Postgres {
            let m = p.precede(lhs);
            p.bump();
            if !p.at(COLON) {
                expr(p);
            }
            if p.eat(COLON) && !p.at(R_BRACK) {
                expr(p);
            }
            p.expect(R_BRACK);
            lhs = p.complete(m, INDEX_EXPR);
        } else if p.at(COLLATE_KW) {
            let m = p.precede(lhs);
            p.bump();
            if p.at(STRING) {
                p.bump();
            } else {
                super::object_name(p);
            }
            lhs = p.complete(m, COLLATE_EXPR);
        } else if p.at_word(b"at")
            && (p.nth_word(1, b"time") && p.nth_word(2, b"zone") || p.nth_word(1, b"local"))
        {
            let m = p.precede(lhs);
            p.bump();
            if p.eat_word(b"local") {
            } else {
                p.bump();
                p.bump();
                if expr_bp(p, 80).is_none() {
                    p.error("expected a time zone");
                }
            }
            lhs = p.complete(m, BINARY_EXPR);
        } else if p.at(DOT) && p.nth_name(1) && lhs.kind() != NAME_REF {
            // A field of a composite value, `(row).field`, or a method, `f(x).next(y)`.
            let m = p.precede(lhs);
            p.bump();
            p.bump();
            while p.at(DOT) && p.nth_name(1) {
                p.bump();
                p.bump();
            }
            lhs = p.complete(m, NAME_REF);
            if p.at(L_PAREN) {
                let call = p.precede(lhs);
                arg_list(p);
                lhs = p.complete(call, CALL_EXPR);
            }
        } else {
            return lhs;
        }
    }
}

/// A data type: a possibly qualified name of one or more words, arguments, array
/// brackets, and PL/SQL's `%TYPE` and `%ROWTYPE`.
pub(super) fn data_type(p: &mut P<'_, '_>) -> bool {
    if !(p.at_name() || is_keyword(p.current())) {
        p.error("expected a type");
        return false;
    }
    let m = p.start();
    let double = p.at_word(b"double");
    let long = p.at_word(b"long");
    let national = p.at_word(b"national");
    let char_like = p.at_any_word(&[b"char", b"character", b"nchar", b"varchar", b"bit"]);
    let time_like = p.at_any_word(&[b"timestamp", b"time"]);
    let interval = p.at(INTERVAL_KW);
    p.bump();
    while (p.at(DOT) || p.at(DOT2)) && p.nth_name(1) {
        p.bump();
        p.bump();
    }
    if double {
        p.eat_word(b"precision");
    }
    if long {
        p.eat_word(b"raw");
        p.eat_word(b"varchar");
    }
    if national {
        p.eat_word(b"char");
        p.eat_word(b"character");
    }
    if char_like || national {
        p.eat_word(b"varying");
        p.eat_word(b"large");
        p.eat_word(b"object");
    }
    if p.at(L_PAREN) {
        skip_balanced(p);
    }
    if interval {
        interval_units(p);
    }
    if time_like
        && (p.at(WITH_KW) || p.at_word(b"without"))
        && (p.nth_word(1, b"time") || p.nth_word(1, b"local"))
    {
        p.bump();
        p.eat_word(b"local");
        p.eat_word(b"time");
        p.eat_word(b"zone");
    }
    if p.plsql() && p.at(PERCENT) && p.nth_name(1) {
        p.bump();
        p.bump();
    }
    while p.at_any_word(&[b"unsigned", b"signed", b"zerofill"]) {
        p.bump();
    }
    if char_like && p.at_word(b"byte") {
        p.bump();
    }
    while p.at(L_BRACK) && p.dialect == Dialect::Postgres {
        p.bump();
        p.eat(INT);
        p.expect(R_BRACK);
    }
    if p.dialect == Dialect::Postgres && p.at_word(b"array") {
        p.bump();
        if p.at(L_BRACK) {
            skip_balanced(p);
        }
    }
    p.complete(m, DATA_TYPE);
    true
}
