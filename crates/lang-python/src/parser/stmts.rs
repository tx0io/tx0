//! Modules, blocks and statements.

use tx0_syntax::{Marker, Parser, SyntaxKind, TokenSet};

use super::exprs::{self, Use};
use super::{LINE_END, at_word, enter, error_bump, patterns, signatures, skip_balanced, skip_line};
use crate::kind::*;

pub(crate) fn module(p: &mut Parser<'_>) {
    let mut start = Start::Docstring;
    while start != Start::Done && (p.at(STRING) || p.at(FROM_KW)) {
        simple_line(p, &mut start);
    }
    statements(p, SyntaxKind::EOF);
}

/// Where a module is in its start, the docstring and the imports from `__future__` before
/// any other statement. `CPython` checks the names of these imports, and of no others.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Start {
    Docstring,
    Futures,
    Done,
}

/// Statements up to `end`: a `DEDENT` closing a block, or the end of the file.
fn statements(p: &mut Parser<'_>, end: SyntaxKind) {
    while !p.at(end) && !p.at_eof() {
        match p.current() {
            INDENT => unexpected_indent(p),
            // Only left over after errors, such as a block cut short by the nesting limit.
            NEWLINE | DEDENT => {
                let error = p.start();
                p.bump();
                error.complete(p, SyntaxKind::ERROR);
            }
            _ => statement(p),
        }
    }
}

/// An indented block where none can start. Its statements are parsed, inside an ERROR
/// node.
fn unexpected_indent(p: &mut Parser<'_>) {
    p.error("unexpected indent");
    let error = p.start();
    p.bump();
    if enter(p) {
        statements(p, DEDENT);
        p.leave();
    }
    p.eat(DEDENT);
    error.complete(p, SyntaxKind::ERROR);
}

fn statement(p: &mut Parser<'_>) {
    if !enter(p) {
        skip_line(p);
        p.eat(NEWLINE);
        return;
    }
    if !compound_stmt(p) {
        simple_stmts(p);
    }
    p.leave();
}

/// Parses a compound statement if one starts here.
fn compound_stmt(p: &mut Parser<'_>) -> bool {
    let m = p.start();
    match p.current() {
        IF_KW => if_stmt(p, m),
        WHILE_KW => while_stmt(p, m),
        FOR_KW => for_stmt(p, m),
        TRY_KW => try_stmt(p, m),
        WITH_KW => with_stmt(p, m),
        DEF_KW => function_def(p, m),
        CLASS_KW => class_def(p, m),
        AT => decorated(p, m),
        ASYNC_KW => match p.nth(1) {
            DEF_KW => function_def(p, m),
            FOR_KW => for_stmt(p, m),
            WITH_KW => with_stmt(p, m),
            _ => {
                p.error("expected `def`, `for` or `with` after `async`");
                skip_line(p);
                p.eat(NEWLINE);
                m.complete(p, SyntaxKind::ERROR);
            }
        },
        ELIF_KW | ELSE_KW | EXCEPT_KW | FINALLY_KW => stray_clause(p, m),
        IDENT if at_match_stmt(p) => match_stmt(p, m),
        _ => {
            m.abandon(p);
            return false;
        }
    }
    true
}

/// `elif`, `else`, `except` or `finally` without the statement it belongs to. The clause
/// and its block go into an ERROR node.
fn stray_clause(p: &mut Parser<'_>, m: Marker) {
    let keyword = match p.current() {
        ELIF_KW => "elif",
        ELSE_KW => "else",
        EXCEPT_KW => "except",
        _ => "finally",
    };
    p.error(format!("`{keyword}` without a matching statement"));
    p.bump();
    header_end(p);
    block(p);
    m.complete(p, SyntaxKind::ERROR);
}

/// One or more simple statements separated by `;`, up to the end of the line.
fn simple_stmts(p: &mut Parser<'_>) {
    simple_line(p, &mut Start::Done);
}

/// Simple statements up to the end of the line, keeping track of the start of the module.
fn simple_line(p: &mut Parser<'_>, start: &mut Start) {
    loop {
        if *start == Start::Docstring && !at_docstring(p) {
            *start = Start::Futures;
        }
        if !simple_stmt(p, start) {
            error_bump(p, "expected statement", LINE_END);
        }
        if !p.eat(SEMICOLON) || p.at_set(LINE_END) {
            break;
        }
    }
    end_of_line(p);
}

/// Whether a statement of plain string literals starts here.
fn at_docstring(p: &Parser<'_>) -> bool {
    let mut n = 0;
    while p.nth_at(n, STRING) {
        n += 1;
    }
    n > 0 && matches!(p.nth(n), NEWLINE | SEMICOLON | SyntaxKind::EOF)
}

/// Expects the `NEWLINE` that ends a logical line. Anything before it goes into an
/// ERROR node; an invalid character there has been reported by the lexer already.
fn end_of_line(p: &mut Parser<'_>) {
    if p.eat(NEWLINE) || p.at_eof() {
        return;
    }
    if !p.at(SyntaxKind::UNKNOWN) {
        p.error("expected newline");
    }
    skip_line(p);
    p.eat(NEWLINE);
}

/// Parses a simple statement, or returns false if none starts here. `start` tells and
/// tracks where the module is in its start.
fn simple_stmt(p: &mut Parser<'_>, start: &mut Start) -> bool {
    let m = p.start();
    *start = match *start {
        Start::Docstring => Start::Futures,
        Start::Futures if p.at(FROM_KW) => Start::Futures,
        _ => Start::Done,
    };
    let kind = match p.current() {
        PASS_KW | BREAK_KW | CONTINUE_KW => {
            let kind = match p.current() {
                PASS_KW => PASS_STMT,
                BREAK_KW => BREAK_STMT,
                _ => CONTINUE_STMT,
            };
            p.bump();
            kind
        }
        RETURN_KW => {
            p.bump();
            if exprs::at_expr_start(p) {
                exprs::star_expressions(p);
            }
            RETURN_STMT
        }
        RAISE_KW => {
            p.bump();
            if exprs::at_expr_start(p) {
                exprs::expression(p);
                if p.eat(FROM_KW) {
                    exprs::expression(p);
                }
            }
            RAISE_STMT
        }
        GLOBAL_KW | NONLOCAL_KW => {
            let kind = if p.at(GLOBAL_KW) { GLOBAL_STMT } else { NONLOCAL_STMT };
            p.bump();
            loop {
                p.expect(IDENT);
                if !p.eat(COMMA) {
                    break;
                }
            }
            kind
        }
        DEL_KW => {
            p.bump();
            if let Some(targets) = exprs::star_expressions(p) {
                exprs::check_target(p, targets, Use::Delete);
            }
            DEL_STMT
        }
        ASSERT_KW => {
            p.bump();
            exprs::expression(p);
            if p.eat(COMMA) {
                exprs::expression(p);
            }
            ASSERT_STMT
        }
        IMPORT_KW => {
            import(p);
            IMPORT_STMT
        }
        FROM_KW => {
            if !from_import(p, *start == Start::Futures) {
                *start = Start::Done;
            }
            IMPORT_FROM_STMT
        }
        // `lazy import` and `lazy from ... import` of Python 3.15: `lazy` is a soft keyword.
        IDENT if at_word(p, b"lazy") && p.nth_at(1, IMPORT_KW) => {
            p.bump();
            import(p);
            *start = Start::Done;
            IMPORT_STMT
        }
        IDENT if at_word(p, b"lazy") && p.nth_at(1, FROM_KW) => {
            p.bump();
            from_import(p, false);
            *start = Start::Done;
            IMPORT_FROM_STMT
        }
        IDENT if at_word(p, b"type") && p.nth_at(1, IDENT) => {
            p.bump();
            p.bump();
            if p.at(L_BRACK) {
                signatures::type_params(p);
            }
            p.expect(EQ);
            exprs::expression(p);
            TYPE_ALIAS_STMT
        }
        _ if exprs::at_expr_start(p) || p.at(YIELD_KW) => expr_stmt(p),
        _ => {
            m.abandon(p);
            return false;
        }
    };
    m.complete(p, kind);
    true
}

/// An expression statement or one of the assignments, after the first expression decides
/// which.
fn expr_stmt(p: &mut Parser<'_>) -> SyntaxKind {
    let Some(first) = exprs::rhs(p) else { return EXPR_STMT };
    match p.current() {
        EQ => {
            let mut target = first;
            while p.at(EQ) {
                exprs::check_target(p, target, Use::Assign);
                p.bump();
                match exprs::rhs(p) {
                    Some(value) => target = value,
                    None => break,
                }
            }
            ASSIGN_STMT
        }
        COLON => {
            exprs::check_target(p, first, Use::Annotate);
            p.bump();
            exprs::expression(p);
            if p.eat(EQ) {
                exprs::rhs(p);
            }
            ANN_ASSIGN_STMT
        }
        PLUS_EQ | MINUS_EQ | STAR_EQ | STAR_STAR_EQ | SLASH_EQ | SLASH_SLASH_EQ | PERCENT_EQ | AT_EQ
        | AMP_EQ | PIPE_EQ | CARET_EQ | SHL_EQ | SHR_EQ => {
            exprs::check_target(p, first, Use::Augment);
            p.bump();
            exprs::rhs(p);
            AUG_ASSIGN_STMT
        }
        _ => EXPR_STMT,
    }
}

fn import(p: &mut Parser<'_>) {
    p.bump();
    loop {
        let alias = p.start();
        dotted_name(p);
        alias_name(p);
        alias.complete(p, IMPORT_ALIAS);
        if !p.eat(COMMA) {
            break;
        }
    }
}

/// `'from' {'.'} [DOTTED_NAME] 'import' ...`, which checks the imported names if it is an
/// import from `__future__` and `check_future` is set. Returns whether it is one.
fn from_import(p: &mut Parser<'_>, check_future: bool) -> bool {
    p.bump();
    let mut relative = false;
    while p.at(DOT) || p.at(ELLIPSIS) {
        relative = true;
        p.bump();
    }
    let future = !relative && at_word(p, b"__future__") && !p.nth_at(1, DOT);
    if p.at(IDENT) || !relative {
        dotted_name(p);
    }
    p.expect(IMPORT_KW);
    if p.eat(STAR) {
        return future;
    }
    let parenthesized = p.eat(L_PAREN);
    loop {
        if future && check_future && p.at(IDENT) {
            future_feature(p);
        }
        let alias = p.start();
        p.expect(IDENT);
        alias_name(p);
        alias.complete(p, IMPORT_ALIAS);
        if !p.eat(COMMA) {
            break;
        }
        if p.at(R_PAREN) && parenthesized {
            break;
        }
        if p.at_set(LINE_END) {
            p.error("trailing comma not allowed without surrounding parentheses");
            break;
        }
    }
    if parenthesized {
        p.expect(R_PAREN);
    }
    future
}

/// Checks the name imported from `__future__`: `CPython` rejects features it does not know.
fn future_feature(p: &mut Parser<'_>) {
    const FEATURES: [&[u8]; 10] = [
        b"nested_scopes",
        b"generators",
        b"division",
        b"absolute_import",
        b"with_statement",
        b"print_function",
        b"unicode_literals",
        b"barry_as_FLUFL",
        b"generator_stop",
        b"annotations",
    ];
    let name = p.current_text();
    if name == b"braces" {
        p.error("not a chance");
    } else if !FEATURES.contains(&name) {
        p.error(format!("future feature {} is not defined", String::from_utf8_lossy(name)));
    }
}

/// `['as' IDENT]` after an imported name.
fn alias_name(p: &mut Parser<'_>) {
    if p.eat(AS_KW) {
        p.expect(IDENT);
        if p.at(DOT) {
            p.error("cannot use attribute as import target");
        }
    }
}

/// `IDENT {'.' IDENT}`
pub(super) fn dotted_name(p: &mut Parser<'_>) {
    let m = p.start();
    p.expect(IDENT);
    while p.at(DOT) {
        p.bump();
        p.expect(IDENT);
    }
    m.complete(p, DOTTED_NAME);
}

/// The `:` that ends the header of a compound statement. Whatever stands before it on
/// the line goes into an ERROR node, so a broken header still lets the block parse.
fn header_end(p: &mut Parser<'_>) {
    if p.eat(COLON) {
        return;
    }
    p.error("expected `:`");
    if !p.at_set(LINE_END) {
        let error = p.start();
        while !p.at(COLON) && !p.at_set(LINE_END) {
            skip_balanced(p);
        }
        error.complete(p, SyntaxKind::ERROR);
        p.eat(COLON);
    }
}

/// The body of a compound statement, after its `:`: an indented block, or simple
/// statements on the same line.
pub(super) fn block(p: &mut Parser<'_>) {
    let m = p.start();
    if p.at(NEWLINE) {
        p.bump();
        if p.eat(INDENT) {
            statements(p, DEDENT);
            p.eat(DEDENT);
        } else {
            p.error("expected an indented block");
        }
    } else if p.at_eof() {
        p.error("expected an indented block");
    } else if compound_stmt_start(p) {
        p.error("a compound statement cannot follow `:` on the same line");
        statement(p);
    } else {
        simple_stmts(p);
    }
    m.complete(p, BLOCK);
}

fn compound_stmt_start(p: &Parser<'_>) -> bool {
    const KEYWORDS: TokenSet =
        TokenSet::new(&[IF_KW, WHILE_KW, FOR_KW, TRY_KW, WITH_KW, DEF_KW, CLASS_KW, AT, ASYNC_KW]);
    p.at_set(KEYWORDS)
}

/// A clause header and its block: `kind` is the clause keyword, and `header` parses what
/// comes between it and the `:`.
fn clause(p: &mut Parser<'_>, kind: SyntaxKind, header: impl FnOnce(&mut Parser<'_>)) {
    let m = p.start();
    p.bump();
    header(p);
    header_end(p);
    block(p);
    m.complete(p, kind);
}

fn else_clause(p: &mut Parser<'_>) {
    if p.at(ELSE_KW) {
        clause(p, ELSE_CLAUSE, |_| {});
    }
}

fn condition(p: &mut Parser<'_>) {
    exprs::named_expr(p);
}

fn if_stmt(p: &mut Parser<'_>, m: Marker) {
    p.bump();
    condition(p);
    header_end(p);
    block(p);
    while p.at(ELIF_KW) {
        clause(p, ELIF_CLAUSE, condition);
    }
    else_clause(p);
    m.complete(p, IF_STMT);
}

fn while_stmt(p: &mut Parser<'_>, m: Marker) {
    p.bump();
    condition(p);
    header_end(p);
    block(p);
    else_clause(p);
    m.complete(p, WHILE_STMT);
}

/// `['async'] 'for' targets 'in' expressions ':' BLOCK [else]`, with `m` opened before
/// the first keyword.
fn for_stmt(p: &mut Parser<'_>, m: Marker) {
    p.eat(ASYNC_KW);
    p.bump();
    if let Some(targets) = exprs::star_targets(p) {
        exprs::check_target(p, targets, Use::Assign);
    }
    if p.expect(IN_KW) {
        exprs::star_expressions(p);
    }
    header_end(p);
    block(p);
    else_clause(p);
    m.complete(p, FOR_STMT);
}

fn try_stmt(p: &mut Parser<'_>, m: Marker) {
    p.bump();
    header_end(p);
    block(p);
    let (mut plain, mut star) = (false, false);
    while p.at(EXCEPT_KW) {
        let is_star = p.nth_at(1, STAR);
        if is_star && plain || !is_star && star {
            p.error("cannot have both 'except' and 'except*' on the same 'try'");
        }
        plain |= !is_star;
        star |= is_star;
        clause(p, EXCEPT_CLAUSE, |p| except_header(p, is_star));
    }
    let handled = plain || star;
    if p.at(ELSE_KW) {
        if !handled {
            p.error("expected 'except' or 'finally' block");
        }
        else_clause(p);
    }
    if p.at(FINALLY_KW) {
        clause(p, FINALLY_CLAUSE, |_| {});
    } else if !handled {
        p.error("expected 'except' or 'finally' block");
    }
    m.complete(p, TRY_STMT);
}

/// `['*'] [Expr ['as' IDENT]]`, where the expression may be a tuple without parentheses
/// unless `as` follows.
fn except_header(p: &mut Parser<'_>, star: bool) {
    if star {
        p.bump();
    }
    if p.at(COLON) {
        if star {
            p.error("expected one or more exception types");
        }
        return;
    }
    let Some(first) = exprs::expression(p) else { return };
    if p.at(COMMA) {
        let tuple = first.marker.precede(p);
        while p.eat(COMMA) && exprs::at_expr_start(p) {
            exprs::expression(p);
        }
        tuple.complete(p, TUPLE_EXPR);
        if p.at(AS_KW) {
            p.error("multiple exception types must be parenthesized when using 'as'");
        }
    }
    if p.eat(AS_KW) {
        p.expect(IDENT);
    }
}

/// `['async'] 'with' items ':' BLOCK`, with `m` opened before the first keyword.
fn with_stmt(p: &mut Parser<'_>, m: Marker) {
    p.eat(ASYNC_KW);
    p.bump();
    let parenthesized = p.at(L_PAREN) && parenthesized_items(p);
    if parenthesized {
        p.bump();
    }
    loop {
        with_item(p, parenthesized);
        if !p.eat(COMMA) || parenthesized && p.at(R_PAREN) {
            break;
        }
    }
    if parenthesized {
        p.expect(R_PAREN);
    }
    header_end(p);
    block(p);
    m.complete(p, WITH_STMT);
}

/// Whether the parenthesis at the current token holds the items of a `with` statement
/// rather than the start of the first expression: it closes right before the `:` of the
/// header and holds a comma or an `as`, but no comprehension and no starred element
/// outside the parameters of a lambda. `with (a, b):` has two items, while
/// `with (a, b) as c:`, `with (a, *b):` and `with (x for x in y):` have one.
fn parenthesized_items(p: &Parser<'_>) -> bool {
    let (mut n, mut depth, mut items, mut lambda) = (0, 0usize, false, false);
    loop {
        match p.nth(n) {
            L_PAREN | L_BRACK | L_BRACE => depth += 1,
            R_PAREN | R_BRACK | R_BRACE => {
                depth -= 1;
                if depth == 0 {
                    return items && p.nth_at(n + 1, COLON);
                }
            }
            LAMBDA_KW if depth == 1 => lambda = true,
            COLON if depth == 1 => lambda = false,
            COMMA | AS_KW if depth == 1 => items = true,
            FOR_KW if depth == 1 => return false,
            STAR if depth == 1 && !lambda && matches!(p.nth(n - 1), L_PAREN | COMMA) => return false,
            NEWLINE | SyntaxKind::EOF => return false,
            _ => {}
        }
        n += 1;
    }
}

/// `Expr ['as' target]`. In parentheses an item may also be an assignment expression,
/// which makes the parentheses a tuple in `CPython`'s reading and is just as valid.
fn with_item(p: &mut Parser<'_>, parenthesized: bool) {
    let m = p.start();
    if parenthesized {
        exprs::named_expr(p);
    } else {
        exprs::expression(p);
    }
    if p.eat(AS_KW)
        && let Some(target) = exprs::star_target(p)
    {
        exprs::check_target(p, target, Use::Assign);
    }
    m.complete(p, WITH_ITEM);
}

fn decorated(p: &mut Parser<'_>, m: Marker) {
    while p.at(AT) {
        let decorator = p.start();
        p.bump();
        exprs::named_expr(p);
        end_of_line(p);
        decorator.complete(p, DECORATOR);
    }
    match p.current() {
        DEF_KW => function_def(p, m),
        ASYNC_KW if p.nth_at(1, DEF_KW) => function_def(p, m),
        CLASS_KW => class_def(p, m),
        _ => {
            p.error("expected a function or class definition after the decorators");
            m.complete(p, SyntaxKind::ERROR);
        }
    }
}

/// `['async'] 'def' IDENT [TYPE_PARAMS] PARAMETERS ['->' Expr] ':' BLOCK`, with `m`
/// opened before any decorators.
fn function_def(p: &mut Parser<'_>, m: Marker) {
    p.eat(ASYNC_KW);
    p.bump();
    p.expect(IDENT);
    if p.at(L_BRACK) {
        signatures::type_params(p);
    }
    if p.at(L_PAREN) {
        signatures::parameters(p);
    } else {
        p.error("expected `(`");
    }
    if p.eat(ARROW) {
        exprs::expression(p);
    }
    header_end(p);
    block(p);
    m.complete(p, FUNCTION_DEF);
}

fn class_def(p: &mut Parser<'_>, m: Marker) {
    p.bump();
    p.expect(IDENT);
    if p.at(L_BRACK) {
        signatures::type_params(p);
    }
    if p.at(L_PAREN) {
        exprs::arguments(p, false);
    }
    header_end(p);
    block(p);
    m.complete(p, CLASS_DEF);
}

/// Whether the soft keyword `match` starts a match statement here rather than an
/// expression. The header of a match statement is the only logical line that starts
/// with `match` and ends with `:`; the tokens of the line are looked at once.
fn at_match_stmt(p: &Parser<'_>) -> bool {
    if !at_word(p, b"match") {
        return false;
    }
    let mut n = 1;
    loop {
        match p.nth(n) {
            NEWLINE | SEMICOLON | SyntaxKind::EOF => return p.nth_at(n - 1, COLON),
            EQ | COLON if n == 1 => return false,
            _ => n += 1,
        }
    }
}

/// `'match' subject ':' NEWLINE INDENT {CASE_CLAUSE} DEDENT`
fn match_stmt(p: &mut Parser<'_>, m: Marker) {
    p.bump();
    exprs::subject(p);
    header_end(p);
    let body = p.start();
    if p.eat(NEWLINE) && p.eat(INDENT) {
        while !p.at(DEDENT) && !p.at_eof() {
            if at_word(p, b"case") {
                case_clause(p);
            } else {
                p.error("expected `case`");
                let error = p.start();
                if p.at(INDENT) {
                    unexpected_indent(p);
                } else {
                    statement(p);
                }
                error.complete(p, SyntaxKind::ERROR);
            }
        }
        p.eat(DEDENT);
    } else {
        p.error("expected an indented block of `case` clauses");
        skip_line(p);
        p.eat(NEWLINE);
    }
    body.complete(p, MATCH_BLOCK);
    m.complete(p, MATCH_STMT);
}

fn case_clause(p: &mut Parser<'_>) {
    let m = p.start();
    p.bump();
    patterns::patterns(p);
    if p.at(IF_KW) {
        let guard = p.start();
        p.bump();
        exprs::named_expr(p);
        guard.complete(p, GUARD);
    }
    header_end(p);
    block(p);
    m.complete(p, CASE_CLAUSE);
}
