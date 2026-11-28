//! Expressions, from disjunctions down to primary expressions, strings and lambdas.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::decls::{self, Place};
use super::{Done, P, stmts, types};
use crate::kind::*;

/// Binding power of binary operators, loosest first.
mod precedence {
    pub(super) const DISJUNCTION: u8 = 1;
    pub(super) const CONJUNCTION: u8 = 2;
    pub(super) const EQUALITY: u8 = 3;
    pub(super) const COMPARISON: u8 = 4;
    pub(super) const NAMED_CHECK: u8 = 5;
    pub(super) const ELVIS: u8 = 6;
    pub(super) const INFIX: u8 = 7;
    pub(super) const RANGE: u8 = 8;
    pub(super) const ADDITIVE: u8 = 9;
    pub(super) const MULTIPLICATIVE: u8 = 10;
}

/// The binary operator at the current token, with its binding power, unless a line break
/// before it ends the expression instead.
fn operator(p: &P<'_, '_>) -> Option<u8> {
    use precedence as power;
    let (power, after_newline) = match p.current() {
        PIPE2 => (power::DISJUNCTION, true),
        AMP2 => (power::CONJUNCTION, true),
        EQ2 | NEQ | EQ3 | NEQ2 => (power::EQUALITY, false),
        LT | GT | LT_EQ | GT_EQ => (power::COMPARISON, false),
        IN_KW | NOT_IN | IS_KW | NOT_IS => (power::NAMED_CHECK, false),
        ELVIS => (power::ELVIS, true),
        RANGE | RANGE_UNTIL => (power::RANGE, false),
        PLUS | MINUS => (power::ADDITIVE, false),
        STAR | SLASH | PERCENT => (power::MULTIPLICATIVE, false),
        kind if NAME_TOKENS.contains(kind) => (power::INFIX, false),
        _ => return None,
    };
    (after_newline || !p.newline_before(0)).then_some(power)
}

/// Tokens that can start an expression.
const EXPRESSION_START: TokenSet = LITERALS.union(NAME_TOKENS).union(TokenSet::new(&[
    STRING_LITERAL,
    STRING_START,
    THIS_KW,
    SUPER_KW,
    L_PAREN,
    L_BRACE,
    L_BRACK,
    IF_KW,
    WHEN_KW,
    TRY_KW,
    OBJECT_KW,
    FUN_KW,
    RETURN_KW,
    THROW_KW,
    BREAK_KW,
    CONTINUE_KW,
    COLON2,
    MINUS,
    PLUS,
    BANG,
    PLUS2,
    MINUS2,
    AT,
]));

pub(super) fn at_expression_start(p: &P<'_, '_>) -> bool {
    p.at_set(EXPRESSION_START)
}

/// An expression.
pub(super) fn expr(p: &mut P<'_, '_>) -> Option<Done> {
    if !at_expression_start(p) {
        p.error("expression expected");
        return None;
    }
    if !p.enter() {
        return None;
    }
    let result = binary(p, precedence::DISJUNCTION);
    p.leave();
    result
}

fn binary(p: &mut P<'_, '_>, min: u8) -> Option<Done> {
    let lhs = unary(p)?;
    Some(binary_rest(p, lhs, min))
}

fn binary_rest(p: &mut P<'_, '_>, mut lhs: Done, min: u8) -> Done {
    while let Some(power) = operator(p) {
        if power < min {
            break;
        }
        if power == precedence::INFIX && !at_infix_operand(p) {
            break;
        }
        let m = lhs.precede(p);
        if p.at(IS_KW) || p.at(NOT_IS) {
            p.bump();
            types::type_ref(p);
            lhs = m.complete(p, IS_EXPR);
            continue;
        }
        p.bump();
        if binary(p, power + 1).is_none() {
            lhs = m.complete(p, BINARY_EXPR);
            break;
        }
        lhs = m.complete(p, BINARY_EXPR);
    }
    lhs
}

/// Whether a name after an operand is an infix function, as `to` in `a to b`: an operand
/// must follow it on the same line.
fn at_infix_operand(p: &P<'_, '_>) -> bool {
    p.nth_at_set(1, EXPRESSION_START) && !p.nth_at(1, AT)
}

/// Prefix operators, labels and annotations, over a postfix expression and its casts.
fn unary(p: &mut P<'_, '_>) -> Option<Done> {
    match p.current() {
        MINUS | PLUS | BANG | PLUS2 | MINUS2 => {
            if !p.enter() {
                return None;
            }
            let m = p.start();
            p.bump();
            unary(p);
            p.leave();
            Some(m.complete(p, PREFIX_EXPR))
        }
        AT => {
            if !p.enter() {
                return None;
            }
            let m = p.start();
            while p.at(AT) {
                decls::annotation(p);
            }
            unary(p);
            p.leave();
            Some(m.complete(p, ANNOTATED_EXPR))
        }
        _ if at_label(p) => {
            if !p.enter() {
                return None;
            }
            let m = p.start();
            label(p);
            unary(p);
            p.leave();
            Some(m.complete(p, LABELED_EXPR))
        }
        _ => {
            let lhs = postfix(p)?;
            Some(casts(p, lhs))
        }
    }
}

/// `as` and `as?` after an operand.
fn casts(p: &mut P<'_, '_>, mut lhs: Done) -> Done {
    while p.at(AS_KW) || p.at(AS_SAFE) {
        let m = lhs.precede(p);
        p.bump();
        types::type_ref(p);
        lhs = m.complete(p, AS_EXPR);
    }
    lhs
}

/// `name@` before an expression.
fn at_label(p: &P<'_, '_>) -> bool {
    p.at_name() && p.nth_at(1, AT) && p.joined(1)
}

fn label(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump_n(2);
    m.complete(p, LABEL);
}

/// `@name` after `return`, `break`, `continue`, `this` and `super`.
fn label_ref(p: &mut P<'_, '_>) {
    if p.at(AT) && p.joined(0) && p.nth_at_set(1, NAME_TOKENS) && p.joined(1) {
        p.bump_n(2);
    }
}

fn postfix(p: &mut P<'_, '_>) -> Option<Done> {
    let lhs = primary(p)?;
    Some(postfix_rest(p, lhs))
}

fn postfix_rest(p: &mut P<'_, '_>, mut lhs: Done) -> Done {
    loop {
        let newline = p.newline_before(0);
        lhs = match p.current() {
            DOT | SAFE_DOT => {
                let kind = if p.at(DOT) { DOT_EXPR } else { SAFE_EXPR };
                let m = lhs.precede(p);
                p.bump();
                if p.at_name() {
                    p.bump();
                } else {
                    p.error("name expected");
                }
                m.complete(p, kind)
            }
            COLON2 if !newline => {
                let m = lhs.precede(p);
                p.bump();
                member_after_colons(p);
                m.complete(p, CALLABLE_REF)
            }
            QUESTION if !newline && p.nth_at(1, COLON2) => {
                // A reference on a nullable type: `String?::plus`.
                let m = lhs.precede(p);
                p.bump_n(2);
                member_after_colons(p);
                m.complete(p, CALLABLE_REF)
            }
            L_PAREN if !newline => {
                let m = lhs.precede(p);
                arg_list(p);
                trailing_lambdas(p);
                m.complete(p, CALL_EXPR)
            }
            LT if !newline && at_type_args(p) => {
                let m = lhs.precede(p);
                types::type_args(p);
                if p.at(L_PAREN) && !p.newline_before(0) {
                    arg_list(p);
                }
                trailing_lambdas(p);
                m.complete(p, CALL_EXPR)
            }
            _ if !newline && !p.no_lambda && at_trailing_lambda(p) => {
                let m = lhs.precede(p);
                trailing_lambdas(p);
                m.complete(p, CALL_EXPR)
            }
            L_BRACK if !newline => {
                let m = lhs.precede(p);
                p.with_newlines(false, |p| p.comma_list(L_BRACK, R_BRACK, |p| expr(p).is_some()));
                m.complete(p, INDEX_EXPR)
            }
            PLUS2 | MINUS2 | BANG2 if !newline => {
                let m = lhs.precede(p);
                p.bump();
                m.complete(p, POSTFIX_EXPR)
            }
            _ => return lhs,
        };
    }
}

/// The name or `class` after `::`.
fn member_after_colons(p: &mut P<'_, '_>) {
    if p.at_name() || p.at(CLASS_KW) {
        p.bump();
    } else {
        p.error("name expected");
    }
}

/// Whether the `<` at the current token opens type arguments of a call or a reference,
/// as in `listOf<Int>()` or `Array<String>::class`, rather than comparing.
fn at_type_args(p: &P<'_, '_>) -> bool {
    let Some(closer) = p.closer(p.pos()) else { return false };
    match p.kind_at(closer + 1) {
        L_PAREN | L_BRACE => !p.newline_at(closer + 1),
        COLON2 | DOT | SAFE_DOT => true,
        // A labeled lambda: `run<Unit> outer@{ ... }`.
        kind => {
            NAME_TOKENS.contains(kind)
                && p.kind_at(closer + 2) == AT
                && p.joined_at(closer + 2)
                && p.kind_at(closer + 3) == L_BRACE
        }
    }
}

/// Whether a lambda passed after a call starts here: `{`, or a labeled or annotated `{`.
fn at_trailing_lambda(p: &P<'_, '_>) -> bool {
    match p.current() {
        L_BRACE => true,
        AT => {
            let after = p.skip_annotation(p.pos());
            p.kind_at(after) == L_BRACE
        }
        _ => at_label(p) && p.nth_at(2, L_BRACE),
    }
}

fn trailing_lambdas(p: &mut P<'_, '_>) {
    while !p.newline_before(0) && !p.no_lambda && at_trailing_lambda(p) {
        if p.at(L_BRACE) {
            lambda(p);
        } else {
            // A labeled or annotated lambda.
            unary(p);
        }
    }
}

/// `(a, name = b, *c)`.
pub(super) fn arg_list(p: &mut P<'_, '_>) {
    let m = p.start();
    let saved = p.no_lambda;
    p.no_lambda = false;
    let saved_newlines = std::mem::replace(&mut p.newlines, false);
    p.comma_list(L_PAREN, R_PAREN, |p| {
        let arg = p.start();
        if p.at_name() && p.nth_at(1, EQ) {
            p.bump_n(2);
        }
        p.eat(STAR);
        if expr(p).is_none() {
            arg.abandon(p);
            return false;
        }
        arg.complete(p, ARG);
        true
    });
    p.newlines = saved_newlines;
    p.no_lambda = saved;
    m.complete(p, ARG_LIST);
}

fn primary(p: &mut P<'_, '_>) -> Option<Done> {
    let kind = p.current();
    let done = match kind {
        _ if LITERALS.contains(kind) => p.bump_node(LITERAL),
        STRING_LITERAL => p.bump_node(STRING_TEMPLATE),
        STRING_START => string_template(p),
        _ if NAME_TOKENS.contains(kind) => p.bump_node(NAME_REF),
        THIS_KW => {
            let m = p.start();
            p.bump();
            label_ref(p);
            m.complete(p, THIS_EXPR)
        }
        SUPER_KW => {
            let m = p.start();
            p.bump();
            if p.at(LT) && p.joined(0) {
                p.bump();
                types::type_ref(p);
                p.expect(GT);
            }
            label_ref(p);
            m.complete(p, SUPER_EXPR)
        }
        L_PAREN => {
            let m = p.start();
            p.bump();
            let saved = p.no_lambda;
            p.no_lambda = false;
            p.with_newlines(false, expr);
            p.no_lambda = saved;
            p.expect(R_PAREN);
            m.complete(p, PAREN_EXPR)
        }
        L_BRACE => lambda(p),
        L_BRACK => {
            let m = p.start();
            p.with_newlines(false, |p| p.comma_list(L_BRACK, R_BRACK, |p| expr(p).is_some()));
            m.complete(p, COLLECTION_LITERAL)
        }
        IF_KW => if_expr(p),
        WHEN_KW => when_expr(p),
        TRY_KW => try_expr(p),
        OBJECT_KW => {
            let m = p.start();
            p.bump();
            if p.at(COLON) {
                p.bump();
                decls::supertype_list(p);
            }
            if p.at(L_BRACE) {
                decls::class_body(p, false);
            } else {
                p.error("`{` expected");
            }
            m.complete(p, OBJECT_LITERAL)
        }
        FUN_KW => decls::anonymous_function(p),
        RETURN_KW => {
            let m = p.start();
            p.bump();
            label_ref(p);
            if !p.newline_before(0) && at_expression_start(p) {
                expr(p);
            }
            m.complete(p, RETURN_EXPR)
        }
        THROW_KW => {
            let m = p.start();
            p.bump();
            expr(p);
            m.complete(p, THROW_EXPR)
        }
        BREAK_KW | CONTINUE_KW => {
            let m = p.start();
            p.bump();
            label_ref(p);
            m.complete(p, if kind == BREAK_KW { BREAK_EXPR } else { CONTINUE_EXPR })
        }
        COLON2 => {
            let m = p.start();
            p.bump();
            member_after_colons(p);
            m.complete(p, CALLABLE_REF)
        }
        _ => {
            p.error("expression expected");
            return None;
        }
    };
    Some(done)
}

/// A string with templates.
fn string_template(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    loop {
        match p.current() {
            STRING_CONTENT => p.bump(),
            DOLLAR => {
                let entry = p.start();
                p.bump();
                if p.at(THIS_KW) {
                    p.bump_node(THIS_EXPR);
                } else {
                    p.bump_node(NAME_REF);
                }
                entry.complete(p, SHORT_TEMPLATE);
            }
            TEMPLATE_START => {
                let entry = p.start();
                let closer = p.closer(p.pos());
                p.bump();
                let saved = p.no_lambda;
                p.no_lambda = false;
                if !p.at(TEMPLATE_END) {
                    expr(p);
                }
                p.no_lambda = saved;
                if !p.at(TEMPLATE_END) {
                    p.error("`}` expected");
                    if let Some(closer) = closer {
                        let error = p.start();
                        while p.pos() < closer && !p.at_eof() {
                            p.bump();
                        }
                        error.complete(p, SyntaxKind::ERROR);
                    }
                }
                p.eat(TEMPLATE_END);
                entry.complete(p, LONG_TEMPLATE);
            }
            STRING_END => {
                p.bump();
                break;
            }
            _ => break,
        }
    }
    m.complete(p, STRING_TEMPLATE)
}

/// `{ params -> statements }`.
fn lambda(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    if !p.enter() {
        return m.complete(p, LAMBDA_EXPR);
    }
    let saved = p.no_lambda;
    p.no_lambda = false;
    let saved_newlines = std::mem::replace(&mut p.newlines, true);
    p.bump();
    if lambda_has_params(p) {
        let params = p.start();
        loop {
            if !decls::loop_param(p) || !p.eat(COMMA) || p.at(ARROW) {
                break;
            }
        }
        params.complete(p, LAMBDA_PARAMS);
        p.expect(ARROW);
    } else if p.at(ARROW) {
        p.bump();
    }
    stmts::statements(p, R_BRACE, Place::Block);
    p.expect(R_BRACE);
    p.newlines = saved_newlines;
    p.no_lambda = saved;
    p.leave();
    m.complete(p, LAMBDA_EXPR)
}

/// Whether the lambda whose `{` was just consumed starts with parameters and `->`: the
/// tokens before the first `->` at its top level can only be names, types, commas,
/// colons and parenthesized destructurings. An `->` after `(...)` in a type, as in
/// `f: (Int) -> Unit ->`, belongs to the type.
fn lambda_has_params(p: &P<'_, '_>) -> bool {
    const ALLOWED: TokenSet = NAME_TOKENS.union(TokenSet::new(&[COMMA, COLON, DOT, QUESTION, STAR, AT, AMP]));
    let end = p.closer(p.pos() - 1).unwrap_or(usize::MAX);
    let mut i = p.pos();
    if p.kind_at(i) == ARROW {
        return false;
    }
    let mut type_paren = false;
    while i < end {
        let kind = p.kind_at(i);
        match kind {
            ARROW if type_paren => type_paren = false,
            ARROW => return true,
            L_PAREN | LT => {
                type_paren = kind == L_PAREN && matches!(p.kind_at(i - 1), COLON | DOT | ARROW | SUSPEND_KW);
                let Some(closer) = p.closer(i) else { return false };
                i = closer;
            }
            _ if ALLOWED.contains(kind) => {}
            _ => return false,
        }
        i += 1;
    }
    false
}

/// An `if` expression. A chain of `else if` is parsed in a loop rather than by recursion,
/// so that long chains do not count as nesting; the tree is the same.
fn if_expr(p: &mut P<'_, '_>) -> Done {
    let mut outer = Vec::new();
    loop {
        let m = p.start();
        p.bump();
        stmts::condition(p);
        if stmts::at_body(p) {
            stmts::control_body(p);
        }
        if p.at(SEMICOLON) && p.nth_at(1, ELSE_KW) {
            p.bump();
        }
        // An `else` followed by `->` belongs to an enclosing `when`.
        if p.at(ELSE_KW) && !p.nth_at(1, ARROW) {
            p.bump();
            if p.at(IF_KW) {
                outer.push(m);
                continue;
            }
            if stmts::at_body(p) {
                stmts::control_body(p);
            }
        }
        let mut done = m.complete(p, IF_EXPR);
        if !outer.is_empty() {
            // The innermost `if` is the expression statement of its `else`, which may go on.
            done = continue_expression(p, done);
        }
        while let Some(m) = outer.pop() {
            done = m.complete(p, IF_EXPR);
        }
        return done;
    }
}

/// The rest of an expression whose first primary expression is `lhs`.
fn continue_expression(p: &mut P<'_, '_>, lhs: Done) -> Done {
    let lhs = postfix_rest(p, lhs);
    let lhs = casts(p, lhs);
    binary_rest(p, lhs, precedence::DISJUNCTION)
}

fn when_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    if p.at(L_PAREN) {
        let subject = p.start();
        p.bump();
        p.with_newlines(false, |p| {
            if decls::at_declaration(p) {
                decls::declaration(p, Place::Block);
            } else {
                expr(p);
            }
        });
        p.expect(R_PAREN);
        subject.complete(p, WHEN_SUBJECT);
    }
    let saved_newlines = std::mem::replace(&mut p.newlines, true);
    if p.expect(L_BRACE) {
        let indent = p.line_indent();
        let mut indented = false;
        loop {
            while p.eat(SEMICOLON) {}
            if p.at(R_BRACE) || p.at_eof() || p.at(TEMPLATE_END) || p.at_block_end(indent, &mut indented) {
                break;
            }
            let before = p.pos();
            when_entry(p);
            if p.pos() == before {
                p.error_and_skip("`when` entry expected", TokenSet::new(&[R_BRACE]));
            }
        }
        p.expect(R_BRACE);
    }
    p.newlines = saved_newlines;
    m.complete(p, WHEN_EXPR)
}

fn when_entry(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.eat(ELSE_KW) {
        if p.at(IF_KW) {
            guard(p);
        }
    } else {
        loop {
            let condition = p.start();
            if p.at(IN_KW) || p.at(NOT_IN) {
                p.bump();
                expr(p);
            } else if p.at(IS_KW) || p.at(NOT_IS) {
                p.bump();
                types::type_ref(p);
            } else if expr(p).is_none() {
                condition.abandon(p);
                if !p.at(ARROW) {
                    p.skip_into_error();
                }
                break;
            }
            condition.complete(p, WHEN_CONDITION);
            if !p.eat(COMMA) || p.at(ARROW) {
                break;
            }
        }
        if p.at(IF_KW) {
            guard(p);
        }
    }
    if p.expect(ARROW) {
        stmts::control_body(p);
    }
    m.complete(p, WHEN_ENTRY);
}

fn guard(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    expr(p);
    m.complete(p, WHEN_GUARD);
}

fn try_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    if p.at(L_BRACE) {
        stmts::block(p);
    } else {
        p.error("`{` expected");
    }
    while p.at(CATCH_KW) && p.nth_at(1, L_PAREN) {
        let clause = p.start();
        p.bump();
        p.comma_list(L_PAREN, R_PAREN, decls::loop_param);
        if p.at(L_BRACE) {
            stmts::block(p);
        } else {
            p.error("`{` expected");
        }
        clause.complete(p, CATCH_CLAUSE);
    }
    if p.at(FINALLY_KW) && p.nth_at(1, L_BRACE) {
        let clause = p.start();
        p.bump();
        stmts::block(p);
        clause.complete(p, FINALLY_CLAUSE);
    }
    m.complete(p, TRY_EXPR)
}
