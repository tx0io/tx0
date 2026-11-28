//! Expressions, by precedence climbing over the binary operators.

use tx0_syntax::TokenSet;

use super::lookahead::{EXPR_START, Mode};
use super::{Done, P, patterns, stmts, types};
use crate::kind::contextual::{
    ASCENDING, ASYNC, AWAIT, BY, DESCENDING, EQUALS, FROM, GROUP, INTO, JOIN, LET, ON, ORDERBY, SELECT, WHEN,
    WHERE, WITH,
};
use crate::kind::*;

/// Binding strengths, from loosest to tightest.
pub(super) const ASSIGN: u8 = 1;
const CONDITIONAL: u8 = 2;
const COALESCE: u8 = 3;
const OR: u8 = 4;
const AND: u8 = 5;
pub(super) const BIT_OR: u8 = 6;
const XOR: u8 = 7;
const BIT_AND: u8 = 8;
const EQUALITY: u8 = 9;
const RELATIONAL: u8 = 10;
pub(super) const SHIFT: u8 = 11;
const ADDITIVE: u8 = 12;
const MULTIPLICATIVE: u8 = 13;
const SWITCH: u8 = 14;
const RANGE: u8 = 15;

/// What a binary operator does to the parse.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Binary,
    Assign,
    Conditional,
    Coalesce,
    Is,
    As,
}

/// A whole expression, assignments and lambdas included.
pub(super) fn expr(p: &mut P<'_, '_>) -> Option<Done> {
    expr_bp(p, ASSIGN)
}

/// An expression whose operators bind at least as tightly as `min`.
pub(super) fn expr_bp(p: &mut P<'_, '_>, min: u8) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let done = expr_inner(p, min);
    p.leave();
    done
}

/// An expression inside brackets, where a lambda can start again.
pub(super) fn nested_expr(p: &mut P<'_, '_>) -> Option<Done> {
    let saved = std::mem::replace(&mut p.no_lambda, false);
    let done = expr(p);
    p.no_lambda = saved;
    done
}

fn expr_inner(p: &mut P<'_, '_>, min: u8) -> Option<Done> {
    let mut lhs = unary(p)?;
    if lhs.kind() == LAMBDA_EXPR {
        return Some(lhs);
    }
    loop {
        if min <= SWITCH && p.nth_at(1, L_BRACE) {
            if p.at(SWITCH_KW) {
                lhs = switch_expr(p, lhs);
                continue;
            }
            if p.at_contextual(WITH) {
                let m = lhs.precede(p);
                p.bump();
                initializer(p);
                lhs = m.complete(p, WITH_EXPR);
                continue;
            }
        }
        if p.at(DOT2) && min <= RANGE {
            let m = lhs.precede(p);
            p.bump();
            if range_operand_follows(p) {
                unary(p);
            }
            lhs = m.complete(p, RANGE_EXPR);
            continue;
        }
        let Some((prec, len, op)) = binary_op(p) else { break };
        if prec < min {
            break;
        }
        let m = lhs.precede(p);
        p.bump_n(len);
        let kind = match op {
            Op::Is => {
                patterns::pattern(p);
                IS_EXPR
            }
            Op::As => {
                types::ty(p, Mode::Expr);
                AS_EXPR
            }
            Op::Conditional => {
                nested_expr(p);
                p.expect(COLON);
                expr(p);
                CONDITIONAL_EXPR
            }
            Op::Assign => {
                if p.at(L_BRACE) {
                    initializer(p);
                } else {
                    expr_bp(p, ASSIGN);
                }
                ASSIGN_EXPR
            }
            Op::Coalesce => {
                expr_bp(p, COALESCE);
                BINARY_EXPR
            }
            Op::Binary => {
                expr_bp(p, prec + 1);
                BINARY_EXPR
            }
        };
        lhs = m.complete(p, kind);
    }
    Some(lhs)
}

/// The binary operator at the current token: its binding strength, its number of tokens
/// and its kind.
fn binary_op(p: &P<'_, '_>) -> Option<(u8, usize, Op)> {
    let binary = |prec| Some((prec, 1, Op::Binary));
    match p.current() {
        EQ | PLUS_EQ | MINUS_EQ | STAR_EQ | SLASH_EQ | PERCENT_EQ | AMP_EQ | PIPE_EQ | CARET_EQ | LT2_EQ
        | QUESTION2_EQ => Some((ASSIGN, 1, Op::Assign)),
        GT => Some(greater(p)),
        QUESTION => Some((CONDITIONAL, 1, Op::Conditional)),
        QUESTION2 => Some((COALESCE, 1, Op::Coalesce)),
        PIPE2 => binary(OR),
        AMP2 => binary(AND),
        PIPE => binary(BIT_OR),
        CARET => binary(XOR),
        AMP => binary(BIT_AND),
        EQ2 | NEQ => binary(EQUALITY),
        LT | LT_EQ => binary(RELATIONAL),
        IS_KW => Some((RELATIONAL, 1, Op::Is)),
        AS_KW => Some((RELATIONAL, 1, Op::As)),
        LT2 => binary(SHIFT),
        PLUS | MINUS => binary(ADDITIVE),
        STAR | SLASH | PERCENT => binary(MULTIPLICATIVE),
        _ => None,
    }
}

/// The operators made of adjacent `>` and `=` tokens: `>`, `>=`, `>>`, `>>=`, `>>>` and
/// `>>>=`.
fn greater(p: &P<'_, '_>) -> (u8, usize, Op) {
    let next = |n: usize, kind| p.nth_at(n, kind) && p.joined(n);
    if next(1, GT) {
        if next(2, GT) {
            if next(3, EQ) { (ASSIGN, 4, Op::Assign) } else { (SHIFT, 3, Op::Binary) }
        } else if next(2, EQ) {
            (ASSIGN, 3, Op::Assign)
        } else {
            (SHIFT, 2, Op::Binary)
        }
    } else if next(1, EQ) {
        (RELATIONAL, 2, Op::Binary)
    } else {
        (RELATIONAL, 1, Op::Binary)
    }
}

/// Whether an operand follows `..`.
fn range_operand_follows(p: &P<'_, '_>) -> bool {
    p.at_set(EXPR_START) && !p.at(DOT2)
}

/// A unary expression: prefix operators, casts, lambdas and primary expressions with their
/// postfix operators.
fn unary(p: &mut P<'_, '_>) -> Option<Done> {
    match p.current() {
        PLUS | MINUS | BANG | TILDE | PLUS2 | MINUS2 | AMP | STAR | CARET => {
            let m = p.start();
            p.bump();
            nested_unary(p);
            Some(m.complete(p, PREFIX_EXPR))
        }
        DOT2 => {
            let m = p.start();
            p.bump();
            if range_operand_follows(p) {
                nested_unary(p);
            }
            Some(m.complete(p, RANGE_EXPR))
        }
        IDENT if p.at_contextual(AWAIT) && p.at_await() => {
            let m = p.start();
            p.bump();
            nested_unary(p);
            Some(m.complete(p, AWAIT_EXPR))
        }
        THROW_KW => {
            let m = p.start();
            p.bump();
            expr_bp(p, COALESCE);
            Some(m.complete(p, THROW_EXPR))
        }
        REF_KW => {
            let m = p.start();
            p.bump();
            p.eat(READONLY_KW);
            nested_unary(p);
            Some(m.complete(p, REF_EXPR))
        }
        _ if !p.no_lambda && p.at_lambda() => Some(lambda(p)),
        L_PAREN if p.at_cast() => {
            let m = p.start();
            p.bump();
            types::ty(p, Mode::Expr);
            p.expect(R_PAREN);
            nested_unary(p);
            Some(m.complete(p, CAST_EXPR))
        }
        _ => {
            let primary = primary(p)?;
            Some(postfix(p, primary))
        }
    }
}

fn nested_unary(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let done = unary(p);
    if done.is_none() {
        p.error("expression expected");
    }
    p.leave();
    done
}

/// `async`, `static`, an optional return type, the parameters, `=>` and the body.
fn lambda(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    let modifiers = p.start();
    let mut any = false;
    while p.at(L_BRACK) || p.at(STATIC_KW) || (p.at_contextual(ASYNC) && !p.nth_at(1, FAT_ARROW)) {
        if p.at(L_BRACK) {
            super::decls::attribute_list(p);
        } else {
            p.bump();
        }
        any = true;
    }
    if any {
        modifiers.complete(p, MODIFIERS);
    } else {
        modifiers.abandon(p);
    }
    if !p.at(L_PAREN) && (!p.at(IDENT) || !p.nth_at(1, FAT_ARROW)) {
        types::ty(p, Mode::Decl);
    }
    if p.at(IDENT) {
        let param = p.start();
        p.bump_node(NAME);
        param.complete(p, PARAM);
    } else {
        super::decls::param_list(p);
    }
    p.expect(FAT_ARROW);
    lambda_body(p);
    m.complete(p, LAMBDA_EXPR)
}

fn lambda_body(p: &mut P<'_, '_>) {
    if p.at(L_BRACE) {
        stmts::block(p);
    } else {
        let saved = std::mem::replace(&mut p.no_lambda, false);
        if expr(p).is_none() {
            p.error("expression expected");
        }
        p.no_lambda = saved;
    }
}

/// A primary expression, without its postfix operators.
fn primary(p: &mut P<'_, '_>) -> Option<Done> {
    let done = match p.current() {
        kind if LITERALS.contains(kind) => p.bump_node(LITERAL),
        DEFAULT_KW if p.nth_at(1, L_PAREN) => type_operator(p, DEFAULT_EXPR),
        DEFAULT_KW => p.bump_node(LITERAL),
        INTERP_START => interpolated_string(p),
        THIS_KW => p.bump_node(THIS_EXPR),
        BASE_KW => p.bump_node(BASE_EXPR),
        IDENT if p.at_contextual(FROM) && p.at_query() => query(p),
        IDENT if p.at_var_designation() => declaration_expr(p),
        IDENT if p.at_contextual(ASYNC) && p.nth_at(1, DELEGATE_KW) => anonymous_method(p),
        STATIC_KW if p.nth_at(1, DELEGATE_KW) || p.nth_contextual(1) == ASYNC => anonymous_method(p),
        IDENT => name_ref(p),
        kind if PREDEFINED_TYPES.contains(kind) => p.bump_node(PREDEFINED_TYPE),
        L_PAREN => paren_or_tuple(p),
        L_BRACK => collection(p),
        NEW_KW => creation(p),
        TYPEOF_KW => type_operator(p, TYPEOF_EXPR),
        SIZEOF_KW => type_operator(p, SIZEOF_EXPR),
        CHECKED_KW | UNCHECKED_KW => {
            let m = p.start();
            p.bump();
            p.expect(L_PAREN);
            nested_expr(p);
            p.expect(R_PAREN);
            m.complete(p, CHECKED_EXPR)
        }
        DELEGATE_KW => anonymous_method(p),
        STACKALLOC_KW => stackalloc(p),
        _ => {
            p.error("expression expected");
            return None;
        }
    };
    Some(done)
}

/// `typeof(T)`, `sizeof(T)` and `default(T)`.
fn type_operator(p: &mut P<'_, '_>, kind: tx0_syntax::SyntaxKind) -> Done {
    let m = p.start();
    p.bump();
    p.expect(L_PAREN);
    types::ty(p, Mode::Decl);
    p.expect(R_PAREN);
    m.complete(p, kind)
}

/// `(IDENT '::')? IDENT TYPE_ARGS?`.
pub(super) fn name_ref(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    if p.at(COLON2) && p.nth_at(1, IDENT) {
        p.bump_n(2);
    }
    if p.at(LT) && p.type_args_at(p.pos()) {
        types::type_args(p);
    }
    m.complete(p, NAME_REF)
}

/// Member accesses, invocations, element accesses and postfix operators after `lhs`.
fn postfix(p: &mut P<'_, '_>, mut lhs: Done) -> Done {
    loop {
        let kind = match p.current() {
            DOT | ARROW => {
                let m = lhs.precede(p);
                p.bump();
                member_name(p);
                m.complete(p, MEMBER_ACCESS)
            }
            QUESTION if p.nth_at(1, DOT) && p.nth_at(2, IDENT) => {
                let m = lhs.precede(p);
                p.bump_n(2);
                member_name(p);
                m.complete(p, CONDITIONAL_ACCESS)
            }
            QUESTION if p.nth_at(1, L_BRACK) && p.joined(1) => {
                let m = lhs.precede(p);
                p.bump();
                bracketed_args(p);
                m.complete(p, ELEMENT_ACCESS)
            }
            L_PAREN => {
                let m = lhs.precede(p);
                arg_list(p);
                m.complete(p, INVOCATION_EXPR)
            }
            L_BRACK => {
                let m = lhs.precede(p);
                bracketed_args(p);
                m.complete(p, ELEMENT_ACCESS)
            }
            PLUS2 | MINUS2 | BANG => {
                let m = lhs.precede(p);
                p.bump();
                m.complete(p, POSTFIX_EXPR)
            }
            _ => break,
        };
        lhs = kind;
    }
    lhs
}

/// The name after `.`, `?.` or `->`, with its type arguments.
fn member_name(p: &mut P<'_, '_>) {
    if p.expect(IDENT) && p.at(LT) && p.type_args_at(p.pos()) {
        types::type_args(p);
    }
}

/// `'(' (ARG (',' ARG)*)? ')'`.
pub(super) fn arg_list(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.comma_list(L_PAREN, R_PAREN, false, arg);
    m.complete(p, ARG_LIST)
}

/// `'[' (ARG (',' ARG)*)? ']'`.
pub(super) fn bracketed_args(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.comma_list(L_BRACK, R_BRACK, false, arg);
    m.complete(p, BRACKETED_ARG_LIST)
}

const ARG_END: TokenSet = TokenSet::new(&[COMMA, R_PAREN, R_BRACK]);

fn arg(p: &mut P<'_, '_>) -> bool {
    let before = p.pos();
    let m = p.start();
    if p.at(IDENT) && p.nth_at(1, COLON) {
        p.bump_n(2);
    }
    if matches!(p.current(), REF_KW | OUT_KW | IN_KW) {
        p.bump();
        p.eat(READONLY_KW);
    }
    if p.at_declaration_expr(ARG_END) {
        declaration_expr(p);
    } else {
        nested_expr(p);
    }
    if p.pos() == before {
        m.abandon(p);
        return false;
    }
    m.complete(p, ARG);
    true
}

/// `Type (NAME | PAREN_DESIGNATION)`, or `var (a, b)`.
pub(super) fn declaration_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    if p.at_var_designation() {
        let ty = p.start();
        p.bump();
        ty.complete(p, NAMED_TYPE);
    } else {
        types::ty(p, Mode::Decl);
    }
    designation(p);
    m.complete(p, DECLARATION_EXPR)
}

/// `NAME` or `PAREN_DESIGNATION`.
pub(super) fn designation(p: &mut P<'_, '_>) {
    if p.at(L_PAREN) {
        paren_designation(p);
    } else if p.at(IDENT) {
        p.bump_node(NAME);
    } else {
        p.error("name expected");
    }
}

fn paren_designation(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    p.comma_list(L_PAREN, R_PAREN, false, |p| {
        if p.at(L_PAREN) || p.at(IDENT) {
            designation(p);
            true
        } else {
            false
        }
    });
    m.complete(p, PAREN_DESIGNATION);
    p.leave();
}

const ELEMENT_END: TokenSet = TokenSet::new(&[COMMA, R_PAREN]);

/// A declaration can only be the first element of a tuple, so it needs a comma after it:
/// `(a * b)` alone is a product, not a declaration of a pointer `b`.
const FIRST_ELEMENT_END: TokenSet = TokenSet::new(&[COMMA]);

/// `(a)`, `(a, b)`, `(x: 1, y: 2)` or `(int a, var b)`.
fn paren_or_tuple(p: &mut P<'_, '_>) -> Done {
    let saved = std::mem::replace(&mut p.no_lambda, false);
    let m = p.start();
    p.bump();
    let first = p.start();
    let named = tuple_element(p, FIRST_ELEMENT_END);
    let done = if named || p.at(COMMA) {
        first.complete(p, ARG);
        while p.eat(COMMA) {
            if p.at(R_PAREN) || p.at_list_stop() {
                p.error("element expected");
                break;
            }
            let element = p.start();
            tuple_element(p, ELEMENT_END);
            element.complete(p, ARG);
        }
        p.expect(R_PAREN);
        m.complete(p, TUPLE_EXPR)
    } else {
        first.abandon(p);
        p.expect(R_PAREN);
        m.complete(p, PAREN_EXPR)
    };
    p.no_lambda = saved;
    done
}

/// One element of a tuple; returns whether it has a name.
fn tuple_element(p: &mut P<'_, '_>, follow: TokenSet) -> bool {
    let named = p.at(IDENT) && p.nth_at(1, COLON);
    if named {
        p.bump_n(2);
    }
    let follow = if named { ELEMENT_END } else { follow };
    if p.at_declaration_expr(follow) {
        declaration_expr(p);
    } else {
        expr(p);
    }
    named
}

/// `'[' (Expr | '..' Expr) (',' ...)* ','? ']'`.
fn collection(p: &mut P<'_, '_>) -> Done {
    let saved = std::mem::replace(&mut p.no_lambda, false);
    let m = p.start();
    p.comma_list(L_BRACK, R_BRACK, true, |p| {
        if p.at(DOT2) {
            let spread = p.start();
            p.bump();
            expr(p);
            spread.complete(p, SPREAD_ELEMENT);
            true
        } else {
            expr(p).is_some()
        }
    });
    p.no_lambda = saved;
    m.complete(p, COLLECTION_EXPR)
}

/// The expressions after `new`.
fn creation(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    match p.current() {
        L_BRACE => {
            p.comma_list(L_BRACE, R_BRACE, true, |p| nested_expr(p).is_some());
            m.complete(p, ANONYMOUS_OBJECT_CREATION)
        }
        L_BRACK if matches!(p.nth(1), COMMA | R_BRACK) => {
            p.bump();
            while p.eat(COMMA) {}
            p.expect(R_BRACK);
            if p.at(L_BRACE) {
                initializer(p);
            } else {
                p.error("array initializer expected");
            }
            m.complete(p, IMPLICIT_ARRAY_CREATION)
        }
        L_PAREN if !tuple_array(p) => {
            arg_list(p);
            if p.at(L_BRACE) {
                initializer(p);
            }
            m.complete(p, IMPLICIT_OBJECT_CREATION)
        }
        _ => {
            let ty = types::creation_type(p);
            if p.at(L_BRACK) {
                bracketed_args(p);
                while p.at(L_BRACK) && matches!(p.nth(1), COMMA | R_BRACK) {
                    types::rank_spec(p);
                }
                if p.at(L_BRACE) {
                    initializer(p);
                }
                m.complete(p, ARRAY_CREATION)
            } else if ty.is_some_and(|t| t.kind() == ARRAY_TYPE) {
                if p.at(L_BRACE) {
                    initializer(p);
                } else {
                    p.error("array initializer expected");
                }
                m.complete(p, ARRAY_CREATION)
            } else {
                if p.at(L_PAREN) {
                    arg_list(p);
                }
                if p.at(L_BRACE) {
                    initializer(p);
                }
                m.complete(p, OBJECT_CREATION)
            }
        }
    }
}

/// Whether `new (` starts the creation of an array of tuples, as `new (int, int)[3]`.
fn tuple_array(p: &P<'_, '_>) -> bool {
    p.closer(p.pos()).is_some_and(|close| p.kind_at(close + 1) == L_BRACK)
        && p.scan_type(p.pos(), Mode::Decl).is_some()
}

/// `'{' (Element (',' Element)*)? ','? '}'`, for objects, collections and arrays.
pub(super) fn initializer(p: &mut P<'_, '_>) -> Done {
    if !p.enter() {
        let m = p.start();
        return m.complete(p, INITIALIZER_EXPR);
    }
    let saved = std::mem::replace(&mut p.no_lambda, false);
    let m = p.start();
    p.comma_list(L_BRACE, R_BRACE, true, |p| {
        match p.current() {
            L_BRACE => {
                initializer(p);
            }
            L_BRACK if p.closer(p.pos()).is_some_and(|c| p.kind_at(c + 1) == EQ) => {
                let target = p.start();
                bracketed_args(p);
                let target = target.complete(p, IMPLICIT_ELEMENT_ACCESS);
                let assign = target.precede(p);
                p.bump();
                if p.at(L_BRACE) {
                    initializer(p);
                } else {
                    expr(p);
                }
                assign.complete(p, ASSIGN_EXPR);
            }
            _ => return expr(p).is_some(),
        }
        true
    });
    p.no_lambda = saved;
    let done = m.complete(p, INITIALIZER_EXPR);
    p.leave();
    done
}

/// `stackalloc T[n] { ... }` or `stackalloc[] { ... }`.
fn stackalloc(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    if p.at(L_BRACK) {
        p.bump();
        p.expect(R_BRACK);
    } else {
        types::creation_type(p);
        if p.at(L_BRACK) {
            bracketed_args(p);
        }
    }
    if p.at(L_BRACE) {
        initializer(p);
    }
    m.complete(p, STACKALLOC_EXPR)
}

/// `delegate (params) { ... }`, possibly `async`.
fn anonymous_method(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    if !p.at(DELEGATE_KW) {
        let modifiers = p.start();
        while p.at(STATIC_KW) || p.at(IDENT) {
            p.bump();
        }
        modifiers.complete(p, MODIFIERS);
    }
    p.expect(DELEGATE_KW);
    if p.at(L_PAREN) {
        super::decls::param_list(p);
    }
    stmts::block(p);
    m.complete(p, ANONYMOUS_METHOD)
}

/// An interpolated string: its start, text and holes, and its end.
pub(super) fn interpolated_string(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    loop {
        match p.current() {
            INTERP_TEXT => p.bump(),
            INTERP_OPEN => interpolation(p),
            INTERP_END => {
                p.bump();
                break;
            }
            _ => break,
        }
    }
    m.complete(p, INTERPOLATED_STRING)
}

/// A hole: `{`, the expression, alignment and format, and `}`.
fn interpolation(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    nested_expr(p);
    if p.eat(COMMA) {
        nested_expr(p);
    }
    if p.eat(COLON) {
        p.eat(INTERP_FORMAT);
    }
    if !p.at(INTERP_CLOSE) {
        p.error("`}` expected");
        let error = p.start();
        let mut any = false;
        while !matches!(p.current(), INTERP_CLOSE | INTERP_END | INTERP_TEXT | INTERP_OPEN) && !p.at_eof() {
            p.skip_balanced();
            any = true;
        }
        if any {
            error.complete(p, tx0_syntax::SyntaxKind::ERROR);
        } else {
            error.abandon(p);
        }
    }
    p.eat(INTERP_CLOSE);
    m.complete(p, INTERPOLATION);
}

/// `expr switch { arms }`.
fn switch_expr(p: &mut P<'_, '_>, lhs: Done) -> Done {
    let m = lhs.precede(p);
    p.bump();
    let saved = std::mem::replace(&mut p.no_lambda, false);
    p.comma_list(L_BRACE, R_BRACE, true, |p| {
        let arm = p.start();
        let before = p.pos();
        patterns::pattern(p);
        if p.pos() == before {
            arm.abandon(p);
            return false;
        }
        if p.at_contextual(WHEN) {
            p.no_lambda = true;
            when_clause(p);
            p.no_lambda = false;
        }
        p.expect(FAT_ARROW);
        expr(p);
        arm.complete(p, SWITCH_ARM);
        true
    });
    p.no_lambda = saved;
    m.complete(p, SWITCH_EXPR)
}

/// `when Expr`.
pub(super) fn when_clause(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    expr(p);
    m.complete(p, WHEN_CLAUSE);
}

/// A query expression, from its first `from` clause.
fn query(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    let saved = std::mem::replace(&mut p.no_lambda, false);
    from_clause(p, FROM_CLAUSE);
    query_body(p);
    p.no_lambda = saved;
    m.complete(p, QUERY_EXPR)
}

/// Clauses up to `select` or `group`, and a continuation after them.
fn query_body(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    loop {
        match p.nth_contextual(0) {
            FROM => from_clause(p, FROM_CLAUSE),
            JOIN => from_clause(p, JOIN_CLAUSE),
            LET => {
                let m = p.start();
                p.bump();
                name(p);
                p.expect(EQ);
                expr(p);
                m.complete(p, LET_CLAUSE);
            }
            WHERE => keyword_clause(p, WHERE_CLAUSE),
            ORDERBY => {
                let m = p.start();
                p.bump();
                loop {
                    let ordering = p.start();
                    expr(p);
                    if matches!(p.nth_contextual(0), ASCENDING | DESCENDING) {
                        p.bump();
                    }
                    ordering.complete(p, ORDERING);
                    if !p.eat(COMMA) {
                        break;
                    }
                }
                m.complete(p, ORDERBY_CLAUSE);
            }
            SELECT => {
                keyword_clause(p, SELECT_CLAUSE);
                break;
            }
            GROUP => {
                let m = p.start();
                p.bump();
                expr(p);
                expect_contextual(p, BY, "`by` expected");
                expr(p);
                m.complete(p, GROUP_CLAUSE);
                break;
            }
            _ => {
                p.error("`select` or `group` expected");
                break;
            }
        }
    }
    if p.at_contextual(INTO) && p.nth_at(1, IDENT) {
        let m = p.start();
        p.bump();
        name(p);
        query_body(p);
        m.complete(p, QUERY_CONTINUATION);
    }
    p.leave();
}

/// `from Type? NAME in Expr`, and `join` with its `on`, `equals` and `into`.
fn from_clause(p: &mut P<'_, '_>, kind: tx0_syntax::SyntaxKind) {
    let m = p.start();
    p.bump();
    if !(p.at(IDENT) && p.nth_at(1, IN_KW)) {
        types::ty(p, Mode::Decl);
    }
    name(p);
    p.expect(IN_KW);
    expr(p);
    if kind == JOIN_CLAUSE {
        expect_contextual(p, ON, "`on` expected");
        expr(p);
        expect_contextual(p, EQUALS, "`equals` expected");
        expr(p);
        if p.at_contextual(INTO) {
            p.bump();
            name(p);
        }
    }
    m.complete(p, kind);
}

fn keyword_clause(p: &mut P<'_, '_>, kind: tx0_syntax::SyntaxKind) {
    let m = p.start();
    p.bump();
    expr(p);
    m.complete(p, kind);
}

fn expect_contextual(p: &mut P<'_, '_>, word: u8, message: &str) {
    if p.at_contextual(word) {
        p.bump();
    } else {
        p.error(message);
    }
}

/// A declared name.
pub(super) fn name(p: &mut P<'_, '_>) -> Option<Done> {
    if p.at(IDENT) {
        Some(p.bump_node(NAME))
    } else {
        p.error("name expected");
        None
    }
}
