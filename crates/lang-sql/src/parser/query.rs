//! Queries: `SELECT` with its clauses, set operations, `VALUES`, common table expressions,
//! and the tables of `FROM`.

use tx0_syntax::{CompletedMarker, TokenSet};

use super::exprs::{arg_list, at_subquery, expr, expr_list_until, subquery, window_spec};
use super::{P, RESERVED, STATEMENT_KEYWORDS, column_list, object_name, skip_balanced};
use crate::Dialect;
use crate::kind::*;

/// Keywords that cannot be an alias written without `AS`, because they continue the query
/// or start the next statement.
const ALIAS_STOP: TokenSet = RESERVED.union(STATEMENT_KEYWORDS).union(TokenSet::new(&[
    LEFT_KW,
    RIGHT_KW,
    FULL_KW,
    OUTER_KW,
    NATURAL_KW,
    USING_KW,
    LIMIT_KW,
    OFFSET_KW,
    FETCH_KW,
    WINDOW_KW,
    SET_KW,
    VALUES_KW,
    FOR_KW,
    MINUS_KW,
    RETURN_KW,
    COLLATE_KW,
    OVER_KW,
    PARTITION_KW,
    USE_KW,
    ESCAPE_KW,
    TO_KW,
    DO_KW,
    RETURNS_KW,
    LANGUAGE_KW,
    INTERVAL_KW,
]));

/// Words that continue a query after a table or expression, so they are no alias either.
const ALIAS_STOP_WORDS: &[&[u8]] = &[
    b"returning",
    b"option",
    b"pivot",
    b"unpivot",
    b"qualify",
    b"tablesample",
    b"lock",
    b"output",
    b"straight_join",
    b"connect",
    b"start",
    b"model",
    b"force",
    b"ignore",
    b"bulk",
    b"log",
    b"sample",
    b"apply",
    b"lateral",
    b"inner",
    b"go",
];

/// Whether a name here is an alias written without `AS`.
fn at_implicit_alias(p: &P<'_, '_>) -> bool {
    let kind = p.current();
    if kind == QUOTED_IDENT {
        return true;
    }
    if !(kind == IDENT || is_keyword(kind)) || ALIAS_STOP.contains(kind) {
        return false;
    }
    if p.at_implicit_end() {
        return false;
    }
    !p.at_any_word(ALIAS_STOP_WORDS)
}

/// `[WITH_CLAUSE] Query [ORDER_BY_CLAUSE] [LIMIT_CLAUSE] {LOCKING_CLAUSE | QUERY_OPTION}`.
pub(super) fn select_stmt(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    if p.at(WITH_KW) {
        with_clause(p);
        // `WITH ... INSERT/UPDATE/DELETE` in a subquery or a statement.
        match p.current() {
            INSERT_KW | UPDATE_KW | DELETE_KW | MERGE_KW => {
                super::stmts::dml_after_with(p);
                return p.complete(m, SELECT_STMT);
            }
            _ => {}
        }
    }
    query_expr(p);
    query_tail(p);
    p.complete(m, SELECT_STMT)
}

/// The clauses after the query proper.
pub(super) fn query_tail(p: &mut P<'_, '_>) {
    if p.at(ORDER_KW) && (p.nth_at(1, BY_KW) || p.nth_word(1, b"siblings")) {
        order_by(p);
    }
    limit_clause(p);
    loop {
        if p.at(FOR_KW) {
            let m = p.start();
            p.bump();
            while !p.at_terminator() && !p.at(R_PAREN) && !p.at_implicit_end() && !p.at(SEMICOLON) {
                if p.at_word(b"option") && p.nth_at(1, L_PAREN) {
                    break;
                }
                skip_balanced(p);
            }
            p.complete(m, LOCKING_CLAUSE);
        } else if p.at_word(b"lock") && p.nth_at(1, IN_KW) {
            let m = p.start();
            for _ in 0..4 {
                p.bump();
            }
            p.complete(m, LOCKING_CLAUSE);
        } else if p.at_word(b"option") && p.nth_at(1, L_PAREN) {
            let m = p.start();
            p.bump();
            skip_balanced(p);
            p.complete(m, QUERY_OPTION);
        } else if p.at(INTO_KW) && p.dialect == Dialect::MySql {
            into_clause(p);
        } else {
            break;
        }
    }
}

/// `WITH [RECURSIVE] CTE {',' CTE}`.
pub(super) fn with_clause(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    p.eat(RECURSIVE_KW);
    if p.at_word(b"xmlnamespaces") && p.nth_at(1, L_PAREN) {
        p.bump();
        skip_balanced(p);
        if !p.eat(COMMA) {
            p.complete(m, WITH_CLAUSE);
            return;
        }
    }
    loop {
        let c = p.start();
        if !p.name() {
            p.complete(c, CTE);
            break;
        }
        if p.at(L_PAREN) {
            column_list(p);
        }
        p.expect(AS_KW);
        p.eat(NOT_KW);
        p.eat_word(b"materialized");
        if p.at(L_PAREN) {
            let s = p.start();
            p.bump();
            if p.at_set(TokenSet::new(&[INSERT_KW, UPDATE_KW, DELETE_KW])) {
                super::stmts::dml_after_with(p);
            } else {
                select_stmt(p);
            }
            p.expect(R_PAREN);
            p.complete(s, SUBQUERY);
        } else {
            p.error("expected `(`");
        }
        // PostgreSQL's `SEARCH` and `CYCLE` clauses.
        while p.at_word(b"search") || p.at_word(b"cycle") {
            while !p.at(COMMA) && !p.at_terminator() && !p.at(SELECT_KW) && !p.at_eof() {
                skip_balanced(p);
            }
        }
        p.complete(c, CTE);
        if !p.eat(COMMA) {
            break;
        }
    }
    p.complete(m, WITH_CLAUSE);
}

/// Queries joined by set operators, left to right.
pub(super) fn query_expr(p: &mut P<'_, '_>) {
    let Some(mut lhs) = query_primary(p) else {
        p.error("expected a query");
        return;
    };
    while matches!(p.current(), UNION_KW | INTERSECT_KW | EXCEPT_KW | MINUS_KW)
        && !(p.at(MINUS_KW) && p.dialect != Dialect::PlSql && !p.nth_at(1, SELECT_KW))
    {
        let m = p.precede(lhs);
        p.bump();
        if p.at(ALL_KW) || p.at(DISTINCT_KW) {
            p.bump();
        }
        if query_primary(p).is_none() {
            p.error("expected a query");
        }
        lhs = p.complete(m, COMPOUND_QUERY);
    }
}

fn query_primary(p: &mut P<'_, '_>) -> Option<CompletedMarker> {
    match p.current() {
        SELECT_KW => Some(query_spec(p)),
        VALUES_KW => Some(values_clause(p)),
        L_PAREN => {
            if !p.enter() {
                return None;
            }
            let m = p.start();
            p.bump();
            select_stmt(p);
            p.expect(R_PAREN);
            p.leave();
            Some(p.complete(m, SUBQUERY))
        }
        TABLE_KW if p.nth_name(1) => {
            let m = p.start();
            p.bump();
            object_name(p);
            Some(p.complete(m, QUERY_SPEC))
        }
        _ => None,
    }
}

/// `VALUES row {',' row}`.
pub(super) fn values_clause(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    loop {
        if p.at(L_PAREN) {
            let r = p.start();
            p.bump();
            expr_list_until(p, R_PAREN);
            p.expect(R_PAREN);
            p.complete(r, ROW_EXPR);
        } else if p.at_word(b"row") && p.nth_at(1, L_PAREN) {
            let r = p.start();
            p.bump();
            p.bump();
            expr_list_until(p, R_PAREN);
            p.expect(R_PAREN);
            p.complete(r, ROW_EXPR);
        } else if expr(p).is_none() {
            p.error("expected a row");
            break;
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    p.complete(m, VALUES_CLAUSE)
}

/// `SELECT [TOP] [DISTINCT | ALL] SELECT_LIST [INTO] [FROM] [WHERE] [GROUP BY] [HAVING]
/// [WINDOW]`, with Oracle's hierarchical clauses.
fn query_spec(p: &mut P<'_, '_>) -> CompletedMarker {
    let m = p.start();
    p.bump();
    loop {
        if p.at(DISTINCT_KW) || p.at(ALL_KW) || p.at_word(b"unique") && p.plsql() {
            p.bump();
            if p.at(ON_KW) && p.nth_at(1, L_PAREN) {
                p.bump();
                skip_balanced(p);
            }
        } else if p.at(TOP_KW) && p.tsql() {
            top_clause(p);
        } else if p.dialect == Dialect::MySql
            && p.at_any_word(&[
                b"sql_calc_found_rows",
                b"straight_join",
                b"high_priority",
                b"sql_no_cache",
                b"sql_cache",
                b"sql_small_result",
                b"sql_big_result",
                b"sql_buffer_result",
            ])
        {
            p.bump();
        } else {
            break;
        }
    }
    if p.at(INTO_KW) && p.dialect == Dialect::Postgres {
        // PL/pgSQL's `SELECT INTO target expr ...`.
        into_clause(p);
    }
    select_list(p);
    if p.at(INTO_KW) || p.at_word(b"bulk") && p.nth_word(1, b"collect") {
        into_clause(p);
    }
    if p.at(FROM_KW) {
        from_clause(p);
    }
    if p.at(WHERE_KW) {
        where_clause(p);
    }
    hierarchical(p);
    if p.at(GROUP_KW) && p.nth_at(1, BY_KW) {
        group_by(p);
    }
    hierarchical(p);
    if p.at(HAVING_KW) {
        let h = p.start();
        p.bump();
        if expr(p).is_none() {
            p.error("expected a condition");
        }
        p.complete(h, HAVING_CLAUSE);
    }
    if p.at(WINDOW_KW) && p.nth_name(1) && p.nth_at(2, AS_KW) {
        let w = p.start();
        p.bump();
        loop {
            p.name();
            p.expect(AS_KW);
            if p.at(L_PAREN) {
                window_spec(p);
            }
            if !p.eat(COMMA) {
                break;
            }
        }
        p.complete(w, WINDOW_CLAUSE);
    }
    if p.at_word(b"qualify") {
        let q = p.start();
        p.bump();
        expr(p);
        p.complete(q, QUERY_OPTION);
    }
    p.complete(m, QUERY_SPEC)
}

/// Oracle's `START WITH ... CONNECT BY ...`, in either order.
fn hierarchical(p: &mut P<'_, '_>) {
    loop {
        if p.at_word(b"start") && p.nth_at(1, WITH_KW) {
            let m = p.start();
            p.bump();
            p.bump();
            expr(p);
            p.complete(m, QUERY_OPTION);
        } else if p.at_word(b"connect") && p.nth_at(1, BY_KW) {
            let m = p.start();
            p.bump();
            p.bump();
            p.eat_word(b"nocycle");
            expr(p);
            p.complete(m, QUERY_OPTION);
        } else {
            return;
        }
    }
}

/// `TOP '(' Expr ')' | TOP INT [PERCENT] [WITH TIES]`.
pub(super) fn top_clause(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.at(L_PAREN) {
        let e = p.start();
        p.bump();
        expr(p);
        p.expect(R_PAREN);
        p.complete(e, PAREN_EXPR);
    } else if p.at(INT) || p.at(VARIABLE) || p.at(FLOAT) {
        let e = p.start();
        p.bump();
        p.complete(e, LITERAL);
    } else {
        p.error("expected a number of rows");
    }
    p.eat_word(b"percent");
    if p.at(WITH_KW) && p.nth_word(1, b"ties") {
        p.bump();
        p.bump();
    }
    p.complete(m, TOP_CLAUSE);
}

fn select_list(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.at(FROM_KW) || p.at_terminator() || p.at(R_PAREN) {
        // PostgreSQL allows an empty select list.
        p.complete(m, SELECT_LIST);
        return;
    }
    loop {
        if !select_item(p) {
            break;
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    p.complete(m, SELECT_LIST);
}

fn select_item(p: &mut P<'_, '_>) -> bool {
    let m = p.start();
    // T-SQL's `alias = expr` and `@variable = expr`.
    if p.tsql()
        && matches!(p.current(), IDENT | QUOTED_IDENT | VARIABLE | STRING)
        && (p.nth_at(1, EQ) || p.nth_at(1, OPERATOR) && p.current() == VARIABLE)
    {
        let a = p.start();
        p.bump();
        p.complete(a, ALIAS);
        p.bump();
        if expr(p).is_none() {
            p.error("expected an expression");
        }
        p.complete(m, SELECT_ITEM);
        return true;
    }
    if expr(p).is_none() {
        m.abandon(p.inner);
        p.error("expected an expression");
        return false;
    }
    alias(p, false);
    p.complete(m, SELECT_ITEM);
    true
}

/// `[AS] name`, or a string as an alias, and for tables a column list after it.
fn alias(p: &mut P<'_, '_>, columns: bool) {
    let explicit = p.at(AS_KW);
    let string_alias =
        p.at(STRING) && matches!(p.dialect, Dialect::TSql | Dialect::MySql | Dialect::Sqlite) && !columns;
    if !explicit && !at_implicit_alias(p) && !string_alias {
        return;
    }
    let m = p.start();
    if explicit {
        p.bump();
    }
    if p.at_name() || p.at(STRING) || is_keyword(p.current()) && explicit {
        p.bump();
    } else {
        p.error("expected an alias");
    }
    if columns && p.at(L_PAREN) && p.nth_name(1) {
        column_list(p);
    }
    p.complete(m, ALIAS);
}

/// `INTO target {',' target}`, with PL/SQL's `BULK COLLECT INTO` and T-SQL's `INTO #t`.
pub(super) fn into_clause(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.eat_word(b"bulk") {
        p.eat_word(b"collect");
    }
    p.expect(INTO_KW);
    if p.at_word(b"outfile") || p.at_word(b"dumpfile") {
        p.bump();
        while !p.at_terminator() && !p.at(FROM_KW) && !p.at(R_PAREN) {
            skip_balanced(p);
        }
        p.complete(m, INTO_CLAUSE);
        return;
    }
    p.eat_word(b"temporary");
    p.eat_word(b"temp");
    p.eat_word(b"unlogged");
    p.eat(TABLE_KW);
    loop {
        if p.at(VARIABLE) || p.at_name() {
            let t = p.start();
            p.bump();
            while (p.at(DOT) || p.at(DOT2)) && p.nth_name(1) {
                p.bump();
                p.bump();
            }
            p.complete(t, if p.tsql() { OBJECT_NAME } else { NAME_REF });
        } else {
            p.error("expected a target");
            break;
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    p.complete(m, INTO_CLAUSE);
}

/// `FROM TableRef {',' TableRef}`.
pub(super) fn from_clause(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    table_list(p);
    p.complete(m, FROM_CLAUSE);
}

pub(super) fn table_list(p: &mut P<'_, '_>) {
    loop {
        if table_ref(p).is_none() {
            p.error("expected a table");
            break;
        }
        if !p.eat(COMMA) {
            break;
        }
    }
}

/// A table with its joins.
pub(super) fn table_ref(p: &mut P<'_, '_>) -> Option<CompletedMarker> {
    if !p.enter() {
        return None;
    }
    let lhs = table_primary(p).map(|left| joins(p, left));
    p.leave();
    lhs
}

/// The joins after a table. A join that needs a condition and is followed directly by
/// another join nests it, as in `a LEFT JOIN b JOIN c ON x ON y`, which joins `a` with
/// `b JOIN c ON x`.
fn joins(p: &mut P<'_, '_>, mut left: CompletedMarker) -> CompletedMarker {
    while at_join(p) {
        let m = p.precede(left);
        let mut plain = true;
        while !p.at(JOIN_KW) && !p.at_word(b"apply") && !p.at_word(b"straight_join") && !p.at_eof() {
            plain &= !p.at(CROSS_KW) && !p.at(NATURAL_KW) && !p.at(OUTER_KW);
            p.bump();
        }
        p.bump();
        match table_primary(p) {
            Some(right) if plain && at_join(p) && p.enter() => {
                joins(p, right);
                p.leave();
            }
            Some(_) => {}
            None => p.error("expected a table"),
        }
        if p.at(ON_KW) {
            let c = p.start();
            p.bump();
            if expr(p).is_none() {
                p.error("expected a join condition");
            }
            p.complete(c, JOIN_CONDITION);
        } else if p.at(USING_KW) && p.nth_at(1, L_PAREN) {
            let u = p.start();
            p.bump();
            column_list(p);
            p.complete(u, USING_CLAUSE);
        }
        left = p.complete(m, JOIN_EXPR);
    }
    left
}

/// Whether a join starts here.
fn at_join(p: &P<'_, '_>) -> bool {
    match p.current() {
        JOIN_KW | INNER_KW | NATURAL_KW => true,
        LEFT_KW | RIGHT_KW | FULL_KW => !p.nth_at(1, L_PAREN),
        CROSS_KW => p.nth_at(1, JOIN_KW) || p.nth_word(1, b"apply"),
        OUTER_KW => p.nth_word(1, b"apply"),
        IDENT => {
            p.at_word(b"straight_join")
                || p.tsql() && p.at_any_word(&[b"hash", b"merge", b"loop", b"remote"]) && p.nth_at(1, JOIN_KW)
        }
        _ => false,
    }
}

/// A table without its joins: a named table, a table variable, a derived table, a table
/// function, or a parenthesized join.
fn table_primary(p: &mut P<'_, '_>) -> Option<CompletedMarker> {
    if p.at_word(b"lateral") && (p.nth_at(1, L_PAREN) || p.nth_name(1)) {
        let m = p.start();
        p.bump();
        if table_primary(p).is_none() {
            p.error("expected a table");
        }
        return Some(p.complete(m, DERIVED_TABLE));
    }
    if p.at(L_PAREN) {
        let m = p.start();
        if at_subquery(p) || p.nth_at(1, L_PAREN) && parenthesized_set_operation(p) {
            subquery(p);
            alias(p, true);
            return Some(p.complete(m, DERIVED_TABLE));
        }
        p.bump();
        if table_ref(p).is_none() {
            p.error("expected a table");
        }
        p.expect(R_PAREN);
        alias(p, true);
        return Some(p.complete(m, JOIN_EXPR));
    }
    if p.at(COLON2) && p.tsql() && p.nth_name(1) {
        // The old `::fn_name(...)` form of system table functions.
        p.bump();
    }
    if !(p.at_name() || p.at(VARIABLE)) || p.at_implicit_end() && p.current() != IDENT {
        return None;
    }
    if p.at(VARIABLE) && p.nth_at(1, DOT) && p.nth_at(3, L_PAREN) {
        // A method of a variable as a table, such as T-SQL's `@xml.nodes('...') AS t(c)`.
        let m = p.start();
        expr(p);
        alias(p, true);
        return Some(p.complete(m, DERIVED_TABLE));
    }
    let m = p.start();
    let call = p.nth_at(1, L_PAREN) && !(p.tsql() && p.nth_at(2, IDENT) && is_hint_word(p, 2))
        || p.nth_at(1, DOT) && p.nth_name(2) && p.nth_at(3, L_PAREN)
        || p.nth_at(1, DOT) && p.nth_name(2) && p.nth_at(3, DOT) && p.nth_name(4) && p.nth_at(5, L_PAREN);
    if call && p.at_name() {
        let c = p.start();
        let n = p.start();
        p.bump();
        while p.at(DOT) && p.nth_name(1) {
            p.bump();
            p.bump();
        }
        p.complete(n, NAME_REF);
        arg_list(p);
        p.complete(c, CALL_EXPR);
        if p.tsql() && p.at(WITH_KW) && p.nth_at(1, L_PAREN) {
            // The schema of `OPENJSON(...) WITH (name type 'path', ...)`.
            p.bump();
            skip_balanced(p);
        }
        if p.at_word(b"with") && p.nth_word(1, b"ordinality") {
            p.bump();
            p.bump();
        }
        alias(p, true);
        return Some(p.complete(m, DERIVED_TABLE));
    }
    object_name(p);
    if p.at(PARTITION_KW) && p.nth_at(1, L_PAREN) {
        p.bump();
        skip_balanced(p);
    }
    if p.at(STAR) && p.dialect == Dialect::Postgres {
        p.bump();
    }
    if p.at_word(b"for") && p.nth_word(1, b"system_time") {
        p.bump();
        p.bump();
        while !p.at_terminator() && !p.at(AS_KW) && !at_implicit_alias(p) {
            p.bump();
        }
    }
    alias(p, true);
    table_hints(p);
    Some(p.complete(m, TABLE_REF))
}

/// Whether `( (` opens a query whose first part is parenthesized and followed by a set
/// operator, as in `FROM ((SELECT ...) UNION (SELECT ...)) t`. The scan for the closer of
/// the inner parenthesis is bounded.
fn parenthesized_set_operation(p: &P<'_, '_>) -> bool {
    const LIMIT: usize = 4096;
    if !matches!(p.nth(2), SELECT_KW | WITH_KW) {
        return false;
    }
    let mut depth = 0usize;
    for n in 1..LIMIT {
        match p.nth(n) {
            L_PAREN => depth += 1,
            R_PAREN => {
                depth -= 1;
                if depth == 0 {
                    return matches!(p.nth(n + 1), UNION_KW | INTERSECT_KW | EXCEPT_KW | MINUS_KW);
                }
            }
            k if k == tx0_syntax::SyntaxKind::EOF => return false,
            _ => {}
        }
    }
    false
}

/// T-SQL's table hints that may be written without `WITH`.
fn is_hint_word(p: &P<'_, '_>, n: usize) -> bool {
    const HINTS: &[&[u8]] = &[
        b"nolock",
        b"readuncommitted",
        b"readcommitted",
        b"readpast",
        b"rowlock",
        b"tablock",
        b"tablockx",
        b"updlock",
        b"xlock",
        b"holdlock",
        b"paglock",
        b"serializable",
        b"repeatableread",
        b"nowait",
        b"index",
        b"forceseek",
        b"forcescan",
        b"noexpand",
        b"snapshot",
        b"readcommittedlock",
    ];
    HINTS.iter().any(|h| p.nth_word(n, h))
}

/// Table hints: T-SQL's `WITH (NOLOCK)` and `(NOLOCK)`, MySQL's `USE INDEX (i)`,
/// `FORCE INDEX (i)` and `IGNORE INDEX (i)`, and `TABLESAMPLE`.
fn table_hints(p: &mut P<'_, '_>) {
    loop {
        if p.at(WITH_KW) && p.nth_at(1, L_PAREN) && p.tsql()
            || p.tsql() && p.at(L_PAREN) && p.nth_at(1, IDENT) && is_hint_word(p, 1)
        {
            let m = p.start();
            p.eat(WITH_KW);
            skip_balanced(p);
            p.complete(m, TABLE_HINT);
        } else if p.dialect == Dialect::MySql
            && (p.at(USE_KW) || p.at_word(b"force") || p.at_word(b"ignore"))
            && (p.nth_at(1, INDEX_KW) || p.nth_at(1, KEY_KW))
        {
            let m = p.start();
            p.bump();
            p.bump();
            if p.at(FOR_KW) {
                p.bump();
                p.bump();
                if p.at(BY_KW) {
                    p.bump();
                }
            }
            if p.at(L_PAREN) {
                skip_balanced(p);
            }
            p.complete(m, TABLE_HINT);
        } else if p.at_word(b"tablesample") {
            let m = p.start();
            p.bump();
            p.bump();
            if p.at(L_PAREN) {
                skip_balanced(p);
            }
            if p.at_word(b"repeatable") {
                p.bump();
                skip_balanced(p);
            }
            p.complete(m, TABLE_HINT);
        } else {
            return;
        }
    }
}

/// `WHERE Expr | WHERE CURRENT OF cursor`.
pub(super) fn where_clause(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.at_word(b"current") && p.nth_word(1, b"of") {
        p.bump();
        p.bump();
        p.name();
    } else if expr(p).is_none() {
        p.error("expected a condition");
    }
    p.complete(m, WHERE_CLAUSE);
}

fn group_by(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    p.bump();
    if p.at(ALL_KW) || p.at(DISTINCT_KW) {
        p.bump();
    }
    loop {
        if p.at_word(b"grouping") && p.nth_word(1, b"sets") {
            p.bump();
            p.bump();
            if p.at(L_PAREN) {
                expr(p);
            }
        } else if expr(p).is_none() {
            p.error("expected an expression");
            break;
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    if p.at(WITH_KW) && (p.nth_word(1, b"rollup") || p.nth_word(1, b"cube")) {
        p.bump();
        p.bump();
    }
    p.complete(m, GROUP_BY_CLAUSE);
}

/// `ORDER [SIBLINGS] BY ORDER_ITEM {',' ORDER_ITEM}`.
pub(super) fn order_by(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    p.eat_word(b"siblings");
    p.expect(BY_KW);
    order_by_items(p);
    p.complete(m, ORDER_BY_CLAUSE);
}

pub(super) fn order_by_items(p: &mut P<'_, '_>) {
    loop {
        let m = p.start();
        if expr(p).is_none() {
            m.abandon(p.inner);
            p.error("expected a sort key");
            break;
        }
        if p.at(ASC_KW) || p.at(DESC_KW) {
            p.bump();
        }
        if p.at(USING_KW) && p.dialect == Dialect::Postgres {
            p.bump();
            p.bump();
        }
        if p.at(NULLS_KW) {
            p.bump();
            if p.at_word(b"first") || p.at_word(b"last") {
                p.bump();
            }
        }
        p.complete(m, ORDER_ITEM);
        if !p.eat(COMMA) {
            break;
        }
    }
}

/// `LIMIT`, `OFFSET` and `FETCH`, in the forms of each dialect.
pub(super) fn limit_clause(p: &mut P<'_, '_>) {
    let at_limit = |p: &P<'_, '_>| {
        p.at(LIMIT_KW) && !p.tsql()
            || p.at(OFFSET_KW) && !p.nth_at(1, COMMA)
            || p.at(FETCH_KW) && (p.nth_word(1, b"first") || p.nth_word(1, b"next"))
    };
    if !at_limit(p) {
        return;
    }
    let m = p.start();
    while at_limit(p) {
        let keyword = p.current();
        p.bump();
        if keyword == FETCH_KW {
            p.bump();
        }
        if p.at(ALL_KW) {
            p.bump();
        } else if !p.at_word(b"row") && !p.at_word(b"rows") {
            expr(p);
        }
        if keyword == LIMIT_KW && p.eat(COMMA) {
            expr(p);
        }
        if p.at_word(b"percent") {
            p.bump();
        }
        if p.at_word(b"row") || p.at_word(b"rows") {
            p.bump();
        }
        if p.at_word(b"only") {
            p.bump();
        } else if p.at(WITH_KW) && p.nth_word(1, b"ties") {
            p.bump();
            p.bump();
        }
    }
    p.complete(m, LIMIT_CLAUSE);
}

/// For `RETURNING` and `OUTPUT`: a select list, then PL/SQL's and T-SQL's `INTO`.
pub(super) fn returning(p: &mut P<'_, '_>, kind: tx0_syntax::SyntaxKind) {
    let m = p.start();
    p.bump();
    select_list(p);
    if p.at(INTO_KW) || p.at_word(b"bulk") {
        into_clause(p);
        if p.at(L_PAREN) {
            column_list(p);
        }
    }
    p.complete(m, kind);
}
