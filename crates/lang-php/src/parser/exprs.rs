//! Expressions, with precedence climbing for the binary operators.
//!
//! Binding powers follow PHP's operator precedence. Two places differ from plain
//! precedence climbing, as in PHP's own grammar: an assignment binds to the variable
//! before it whatever operator precedes the variable, so that `!$a = f()` assigns before
//! negating; and the prefix operators `print`, `yield`, `throw`, `include` and the arrow
//! function body take operands of low precedence.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::{Done, P, decls, stmts};
use crate::kind::*;

/// Tokens that can start an expression.
const EXPR_START: TokenSet = TokenSet::new(&[
    VAR_NAME,
    DOLLAR,
    INT,
    FLOAT,
    STRING,
    DQUOTE,
    HEREDOC_START,
    BACKTICK,
    IDENT,
    QUALIFIED_NAME,
    STATIC_KW,
    L_PAREN,
    L_BRACK,
    ARRAY_KW,
    LIST_KW,
    ISSET_KW,
    EMPTY_KW,
    EVAL_KW,
    EXIT_KW,
    DIE_KW,
    NEW_KW,
    CLONE_KW,
    MATCH_KW,
    FUNCTION_KW,
    FN_KW,
    ATTR_OPEN,
    PRINT_KW,
    YIELD_KW,
    THROW_KW,
    INCLUDE_KW,
    INCLUDE_ONCE_KW,
    REQUIRE_KW,
    REQUIRE_ONCE_KW,
    BANG,
    MINUS,
    PLUS,
    TILDE,
    AT,
    CAST,
    PLUS2,
    MINUS2,
    TRUE_KW,
    FALSE_KW,
    NULL_KW,
    AMP,
]);

/// Expressions an assignment can assign to.
const ASSIGNABLE: [SyntaxKind; 7] =
    [VARIABLE, VARIABLE_VARIABLE, INDEX_EXPR, PROPERTY_FETCH, STATIC_PROPERTY, LIST_EXPR, ARRAY_EXPR];

/// What `++` and `--` may follow.
const INCREMENTABLE: [SyntaxKind; 8] = [
    VARIABLE,
    VARIABLE_VARIABLE,
    INDEX_EXPR,
    PROPERTY_FETCH,
    STATIC_PROPERTY,
    CALL_EXPR,
    METHOD_CALL,
    STATIC_CALL,
];

/// Binding powers. A left-associative operator at power `n` takes its right operand at
/// `n + 1`; a right-associative one at `n`.
const ASSIGNMENT: u8 = 10;
const TERNARY: u8 = 12;
const NOT: u8 = 38;
const INSTANCEOF: u8 = 40;
const UNARY: u8 = 42;
const CLONE: u8 = 46;
/// The operand of `print` and `yield`: everything but `and`, `or` and `xor`.
const LOW_PREFIX: u8 = 8;

pub(super) fn at_expr_start(p: &P<'_, '_>) -> bool {
    p.at_set(EXPR_START)
}

/// An expression, or an error if none starts here.
pub(super) fn expr(p: &mut P<'_, '_>) -> Option<Done> {
    expr_bp(p, 0)
}

fn infix(kind: SyntaxKind) -> Option<(u8, u8)> {
    Some(match kind {
        OR_KW => (2, 3),
        XOR_KW => (4, 5),
        AND_KW => (6, 7),
        QUESTION2 => (14, 14),
        PIPE2 => (16, 17),
        AMP2 => (18, 19),
        PIPE => (20, 21),
        CARET => (22, 23),
        AMP => (24, 25),
        EQ2 | NEQ | EQ3 | NEQ2 | SPACESHIP => (26, 27),
        LT | LT_EQ | GT | GT_EQ => (28, 29),
        PIPE_GT => (29, 30),
        DOT => (30, 31),
        LT2 | GT2 => (32, 33),
        PLUS | MINUS => (34, 35),
        STAR | SLASH | PERCENT => (36, 37),
        STAR2 => (44, 44),
        _ => return None,
    })
}

fn expr_bp(p: &mut P<'_, '_>, min: u8) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let result = expr_bp_inner(p, min);
    p.leave();
    result
}

fn expr_bp_inner(p: &mut P<'_, '_>, min: u8) -> Option<Done> {
    let mut lhs = unary(p)?;
    loop {
        let op = p.current();
        if op == QUESTION && TERNARY >= min {
            let m = lhs.precede(p);
            p.bump();
            if !p.eat(COLON) {
                expr(p);
                p.expect(COLON);
            }
            expr_bp(p, TERNARY + 1);
            lhs = m.complete(p, CONDITIONAL_EXPR);
            continue;
        }
        if op == INSTANCEOF_KW && INSTANCEOF >= min {
            let m = lhs.precede(p);
            p.bump();
            // `static` names a class here without `::` after it.
            if p.at(STATIC_KW) && !p.nth_at(1, COLON2) {
                p.bump_node(NAME_EXPR);
            } else {
                expr_bp(p, INSTANCEOF + 1);
            }
            lhs = m.complete(p, INSTANCEOF_EXPR);
            continue;
        }
        let Some((left, right)) = infix(op) else { break };
        if left < min {
            break;
        }
        let m = lhs.precede(p);
        p.bump();
        if expr_bp(p, right).is_none() {
            p.error("expected an operand");
        }
        lhs = m.complete(p, BINARY_EXPR);
    }
    Some(lhs)
}

/// Prefix operators and the operators of low precedence that start an expression.
fn unary(p: &mut P<'_, '_>) -> Option<Done> {
    if p.at(CLONE_KW) && p.nth_at(1, L_PAREN) {
        // `clone($object, $properties)`, a call since PHP 8.5.
        let m = p.start();
        p.bump();
        arg_list(p);
        let clone = m.complete(p, CLONE_EXPR);
        return Some(postfix(p, clone));
    }
    let operand = match p.current() {
        BANG => Some((NOT, PREFIX_EXPR)),
        MINUS | PLUS | TILDE | AT | PLUS2 | MINUS2 => Some((UNARY, PREFIX_EXPR)),
        CAST => Some((UNARY, CAST_EXPR)),
        CLONE_KW => Some((CLONE, CLONE_EXPR)),
        PRINT_KW => Some((LOW_PREFIX, PRINT_EXPR)),
        THROW_KW => Some((0, THROW_EXPR)),
        INCLUDE_KW | INCLUDE_ONCE_KW | REQUIRE_KW | REQUIRE_ONCE_KW => Some((0, INCLUDE_EXPR)),
        _ => None,
    };
    if let Some((power, kind)) = operand {
        let m = p.start();
        p.bump();
        if expr_bp(p, power).is_none() {
            p.error("expected an operand");
        }
        return Some(m.complete(p, kind));
    }
    if p.at(YIELD_KW) {
        return Some(yield_expr(p));
    }
    if p.at(AMP) {
        // A reference outside the places that allow one, kept for recovery.
        p.error("unexpected `&`");
        let m = p.start();
        p.bump();
        expr_bp(p, UNARY);
        return Some(m.complete(p, PREFIX_EXPR));
    }
    let primary = primary(p)?;
    let lhs = postfix(p, primary);
    Some(assignment(p, lhs))
}

fn yield_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    if p.at_contextual("from") && EXPR_START.contains(p.nth(1)) {
        p.bump();
        expr_bp(p, LOW_PREFIX);
        return m.complete(p, YIELD_FROM_EXPR);
    }
    if at_expr_start(p) {
        expr_bp(p, LOW_PREFIX);
        if p.eat(FAT_ARROW) {
            expr_bp(p, LOW_PREFIX);
        }
    }
    m.complete(p, YIELD_EXPR)
}

/// An assignment to `lhs` if an assignment operator follows it.
fn assignment(p: &mut P<'_, '_>, lhs: Done) -> Done {
    if !p.at_set(ASSIGN_OPS) || !ASSIGNABLE.contains(&lhs.kind()) {
        return lhs;
    }
    let by_reference = p.at(EQ);
    let m = lhs.precede(p);
    p.bump();
    if by_reference {
        p.eat(AMP);
    }
    if expr_bp(p, ASSIGNMENT).is_none() {
        p.error("expected a value");
    }
    m.complete(p, ASSIGN_EXPR)
}

#[allow(clippy::too_many_lines)]
fn primary(p: &mut P<'_, '_>) -> Option<Done> {
    let done = match p.current() {
        VAR_NAME => p.bump_node(VARIABLE),
        DOLLAR => variable_variable(p),
        INT | FLOAT | STRING | TRUE_KW | FALSE_KW | NULL_KW => p.bump_node(LITERAL),
        DQUOTE => quoted(p, DQUOTE, INTERPOLATED_STRING),
        BACKTICK => quoted(p, BACKTICK, SHELL_EXEC),
        HEREDOC_START => quoted(p, HEREDOC_END, HEREDOC),
        STATIC_KW if matches!(p.nth(1), FN_KW | FUNCTION_KW) => closure(p),
        STATIC_KW if !p.nth_at(1, COLON2) => {
            let done = p.bump_node(NAME_EXPR);
            p.error("expected `::` after `static`");
            done
        }
        IDENT | QUALIFIED_NAME | STATIC_KW => p.bump_node(NAME_EXPR),
        L_PAREN => {
            let m = p.start();
            p.bump();
            expr(p);
            p.expect(R_PAREN);
            m.complete(p, PAREN_EXPR)
        }
        L_BRACK => {
            let m = p.start();
            p.comma_list(L_BRACK, R_BRACK, array_element);
            m.complete(p, ARRAY_EXPR)
        }
        ARRAY_KW if p.nth_at(1, L_PAREN) => {
            let m = p.start();
            p.bump();
            p.comma_list(L_PAREN, R_PAREN, array_element);
            m.complete(p, ARRAY_EXPR)
        }
        LIST_KW => {
            let m = p.start();
            p.bump();
            p.comma_list(L_PAREN, R_PAREN, array_element);
            m.complete(p, LIST_EXPR)
        }
        ISSET_KW => {
            let m = p.start();
            p.bump();
            p.nonempty_comma_list(L_PAREN, R_PAREN, "expected a variable", |p| expr(p).is_some());
            m.complete(p, ISSET_EXPR)
        }
        EMPTY_KW | EVAL_KW => {
            let kind = if p.at(EMPTY_KW) { EMPTY_EXPR } else { EVAL_EXPR };
            let m = p.start();
            p.bump();
            p.expect(L_PAREN);
            expr(p);
            p.expect(R_PAREN);
            m.complete(p, kind)
        }
        EXIT_KW | DIE_KW => {
            let m = p.start();
            p.bump();
            if p.eat(L_PAREN) {
                if !p.at(R_PAREN) {
                    expr(p);
                }
                p.expect(R_PAREN);
            }
            m.complete(p, EXIT_EXPR)
        }
        NEW_KW => new_expr(p),
        MATCH_KW => match_expr(p),
        FUNCTION_KW | FN_KW | ATTR_OPEN => closure(p),
        _ => {
            p.error("expected an expression");
            return None;
        }
    };
    Some(done)
}

/// `$$name`, `$$$name`, `${expr}`.
fn variable_variable(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    match p.current() {
        VAR_NAME => {
            p.bump_node(VARIABLE);
        }
        DOLLAR => {
            if p.enter() {
                variable_variable(p);
                p.leave();
            }
        }
        L_BRACE => {
            p.bump();
            expr(p);
            p.expect(R_BRACE);
        }
        _ => p.error("expected a variable"),
    }
    m.complete(p, VARIABLE_VARIABLE)
}

/// A variable without anything after it, as after `global`.
pub(super) fn simple_variable(p: &mut P<'_, '_>) {
    match p.current() {
        VAR_NAME => {
            p.bump_node(VARIABLE);
        }
        DOLLAR => {
            variable_variable(p);
        }
        _ => p.error("expected a variable"),
    }
}

/// Member accesses, calls, indexing and `++`/`--` after an expression. Nothing follows the
/// language constructs that are not values to index or call, such as `isset(...)`.
fn postfix(p: &mut P<'_, '_>, mut lhs: Done) -> Done {
    if matches!(lhs.kind(), ISSET_EXPR | EMPTY_EXPR | EVAL_EXPR | EXIT_EXPR) {
        return lhs;
    }
    loop {
        lhs = match p.current() {
            L_BRACK => {
                let m = lhs.precede(p);
                p.bump();
                if !p.at(R_BRACK) {
                    expr(p);
                }
                p.expect(R_BRACK);
                m.complete(p, INDEX_EXPR)
            }
            ARROW | NULLSAFE_ARROW => {
                let m = lhs.precede(p);
                p.bump();
                member_name(p, false);
                if p.at(L_PAREN) {
                    arg_list(p);
                    m.complete(p, METHOD_CALL)
                } else {
                    m.complete(p, PROPERTY_FETCH)
                }
            }
            COLON2 => {
                let m = lhs.precede(p);
                p.bump();
                let variable = matches!(p.current(), VAR_NAME | DOLLAR);
                let class = p.at(CLASS_KW);
                member_name(p, true);
                if p.at(L_PAREN) && !class {
                    arg_list(p);
                    m.complete(p, STATIC_CALL)
                } else if variable {
                    m.complete(p, STATIC_PROPERTY)
                } else {
                    m.complete(p, CLASS_CONST)
                }
            }
            L_PAREN => {
                let m = lhs.precede(p);
                arg_list(p);
                m.complete(p, CALL_EXPR)
            }
            // Only a variable, an element, a property or the result of a call counts up or
            // down; `(expr)++` is not PHP.
            PLUS2 | MINUS2 if INCREMENTABLE.contains(&lhs.kind()) => {
                let m = lhs.precede(p);
                p.bump();
                m.complete(p, POSTFIX_EXPR)
            }
            _ => return lhs,
        };
    }
}

/// The member after `->`, `?->` or `::`.
fn member_name(p: &mut P<'_, '_>, after_colons: bool) {
    match p.current() {
        VAR_NAME => {
            p.bump_node(VARIABLE);
        }
        DOLLAR => {
            variable_variable(p);
        }
        L_BRACE => {
            let m = p.start();
            p.bump();
            expr(p);
            p.expect(R_BRACE);
            m.complete(p, MEMBER_EXPR);
        }
        IDENT => p.bump(),
        kind if after_colons && NAME_LIKE.contains(kind) => p.bump(),
        _ => p.error("expected a member name"),
    }
}

pub(super) fn arg_list(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(L_PAREN, R_PAREN, |p| {
        if p.at(DOT3) {
            if p.nth_at(1, R_PAREN) {
                p.bump();
                return true;
            }
            let s = p.start();
            p.bump();
            expr(p);
            s.complete(p, SPREAD_ARG);
            return true;
        }
        if p.at_set(NAME_LIKE) && p.nth_at(1, COLON) {
            let n = p.start();
            p.bump_node(NAME);
            p.bump();
            expr(p);
            n.complete(p, NAMED_ARG);
            return true;
        }
        expr(p).is_some()
    });
    m.complete(p, ARG_LIST);
}

fn array_element(p: &mut P<'_, '_>) -> bool {
    if p.at(COMMA) {
        return false;
    }
    let m = p.start();
    if p.eat(DOT3) || p.eat(AMP) {
        expr(p);
    } else {
        expr(p);
        if p.eat(FAT_ARROW) {
            p.eat(AMP);
            expr(p);
        }
    }
    m.complete(p, ARRAY_ELEMENT);
    true
}

/// A string with interpolation, a heredoc or a shell command, up to `close`.
fn quoted(p: &mut P<'_, '_>, close: SyntaxKind, kind: SyntaxKind) -> Done {
    let m = p.start();
    p.bump();
    loop {
        match p.current() {
            STRING_FRAGMENT => p.bump(),
            VAR_NAME => interpolated_variable(p),
            CURLY_OPEN | DOLLAR_BRACE => {
                let i = p.start();
                p.bump();
                expr(p);
                p.expect(R_BRACE);
                i.complete(p, INTERPOLATION);
            }
            _ => break,
        }
    }
    p.expect(close);
    m.complete(p, kind)
}

/// `$name`, `$name[key]` or `$name->property` in a string.
fn interpolated_variable(p: &mut P<'_, '_>) {
    let variable = p.bump_node(VARIABLE);
    match p.current() {
        L_BRACK => {
            let m = variable.precede(p);
            p.bump();
            match p.current() {
                MINUS => {
                    let n = p.start();
                    p.bump();
                    if p.at(INT) {
                        p.bump_node(LITERAL);
                    }
                    n.complete(p, PREFIX_EXPR);
                }
                INT | IDENT => {
                    p.bump_node(LITERAL);
                }
                VAR_NAME => {
                    p.bump_node(VARIABLE);
                }
                _ => p.error("expected a key"),
            }
            p.expect(R_BRACK);
            m.complete(p, INDEX_EXPR);
        }
        ARROW | NULLSAFE_ARROW => {
            let m = variable.precede(p);
            p.bump();
            p.expect(IDENT);
            m.complete(p, PROPERTY_FETCH);
        }
        _ => {}
    }
}

fn new_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    match p.current() {
        CLASS_KW | ATTR_OPEN | READONLY_KW | FINAL_KW | ABSTRACT_KW => decls::anonymous_class(p),
        IDENT | QUALIFIED_NAME | STATIC_KW => {
            let mut class = p.bump_node(NAME_EXPR);
            while p.at(COLON2) && matches!(p.nth(1), VAR_NAME | DOLLAR) {
                let s = class.precede(p);
                p.bump();
                simple_variable(p);
                class = s.complete(p, STATIC_PROPERTY);
            }
        }
        VAR_NAME | DOLLAR => new_class_variable(p),
        L_PAREN => {
            let e = p.start();
            p.bump();
            expr(p);
            p.expect(R_PAREN);
            e.complete(p, PAREN_EXPR);
        }
        _ => p.error("expected a class name"),
    }
    if p.at(L_PAREN) {
        arg_list(p);
    }
    m.complete(p, NEW_EXPR)
}

/// The class of `new` given by a variable: `new $class`, `new $this->types[$k]`, with no
/// calls in it, so that the arguments after it belong to `new`.
fn new_class_variable(p: &mut P<'_, '_>) {
    let mut lhs = if p.at(VAR_NAME) { p.bump_node(VARIABLE) } else { variable_variable(p) };
    loop {
        lhs = match p.current() {
            L_BRACK => {
                let m = lhs.precede(p);
                p.bump();
                if !p.at(R_BRACK) {
                    expr(p);
                }
                p.expect(R_BRACK);
                m.complete(p, INDEX_EXPR)
            }
            ARROW | NULLSAFE_ARROW => {
                let m = lhs.precede(p);
                p.bump();
                member_name(p, false);
                m.complete(p, PROPERTY_FETCH)
            }
            COLON2 if matches!(p.nth(1), VAR_NAME | DOLLAR) => {
                let m = lhs.precede(p);
                p.bump();
                simple_variable(p);
                m.complete(p, STATIC_PROPERTY)
            }
            _ => return,
        };
    }
}

fn match_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    p.expect(L_PAREN);
    expr(p);
    p.expect(R_PAREN);
    p.comma_list(L_BRACE, R_BRACE, |p| {
        let arm = p.start();
        if p.at(DEFAULT_KW) && matches!(p.nth(1), FAT_ARROW | COMMA) {
            p.bump();
            p.eat(COMMA);
        } else {
            loop {
                if expr(p).is_none() {
                    break;
                }
                if !p.eat(COMMA) || p.at(FAT_ARROW) {
                    break;
                }
            }
        }
        p.expect(FAT_ARROW);
        expr(p);
        arm.complete(p, MATCH_ARM);
        true
    });
    m.complete(p, MATCH_EXPR)
}

/// A closure or an arrow function, with attributes and `static` before it.
fn closure(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    decls::attributes(p);
    p.eat(STATIC_KW);
    if p.eat(FN_KW) {
        p.eat(AMP);
        decls::param_list(p);
        decls::return_type(p);
        p.expect(FAT_ARROW);
        expr(p);
        return m.complete(p, ARROW_FN);
    }
    p.expect(FUNCTION_KW);
    p.eat(AMP);
    decls::param_list(p);
    if p.at(USE_KW) {
        let u = p.start();
        p.bump();
        p.comma_list(L_PAREN, R_PAREN, |p| {
            let v = p.start();
            p.eat(AMP);
            if p.at(VAR_NAME) {
                p.bump_node(VARIABLE);
            } else {
                p.error("expected a variable");
            }
            v.complete(p, CLOSURE_VAR);
            true
        });
        u.complete(p, CLOSURE_USE);
    }
    decls::return_type(p);
    stmts::block(p);
    m.complete(p, CLOSURE)
}
