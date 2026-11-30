//! Decisions that one token cannot settle: whether `(` or `<` starts an arrow function, and
//! whether `<` after an expression opens type arguments.
//!
//! The rules are the TypeScript compiler's. Where it parses speculatively, these functions
//! look at the tokens instead: brackets are matched by the lexer, so the end of a
//! parenthesized list is one lookup away, and types are skipped with the type grammar in
//! speculation. Each decision is made once per token in the real parse, and each look
//! ahead is bounded, so the work stays linear.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::{P, decls, exprs, types};
use crate::kind::*;

/// How far the end of an arrow function's body is searched for when that decides the
/// meaning of the code before it.
const BODY_SCAN_LIMIT: usize = 4096;

impl P<'_, '_> {
    /// The kind of the token at an absolute index; EOF past the end.
    pub(super) fn kind_at(&mut self, index: usize) -> SyntaxKind {
        #[cfg(debug_assertions)]
        {
            self.spec_steps += 1;
        }
        self.stream.get(index).map_or(SyntaxKind::EOF, |token| token.kind)
    }

    /// The index of the bracket that closes the one at `index`, if the lexer matched it.
    pub(super) fn closer_of(&self, index: usize) -> Option<usize> {
        let closer = self.tokens.closers.get(index).copied().unwrap_or(u32::MAX);
        (closer != u32::MAX).then_some(closer as usize)
    }

    /// Where the type arguments opened by the `<` at `start` end, if they parse as type
    /// arguments and are closed by `>`.
    fn type_args_end(&mut self, start: usize) -> Option<usize> {
        let (closed, end) = self.speculate_at(start, types::type_args);
        end.filter(|_| closed)
    }
}

/// Key of the remembered result of type arguments at a token: the result also depends on
/// whether conditional types are allowed.
#[allow(clippy::cast_possible_truncation)]
pub(super) fn memo_key(index: usize, no_conditional: bool) -> u32 {
    (index as u32) << 1 | u32::from(no_conditional)
}

/// Whether the current `<` opens type arguments of the expression before it, as in
/// `f<T>(x)`, rather than being a comparison. Only in TypeScript files: the type arguments
/// must close, and what follows them must make sense after type arguments.
pub(super) fn at_type_args_in_expression(p: &mut P<'_, '_>) -> bool {
    if !p.dialect.typescript && !p.dialect.flow {
        return false;
    }
    // `<=` and `<<=` are operators; `<<` may still open type arguments of a function type.
    let operator =
        p.nth_at(1, EQ) && p.joined(1) || p.nth_at(1, LT) && p.joined(1) && p.nth_at(2, EQ) && p.joined(2);
    if operator {
        return false;
    }
    let Some(end) = p.type_args_end(p.pos()) else { return false };
    match p.kind_at(end) {
        L_PAREN | NO_SUBST_TEMPLATE | TEMPLATE_HEAD => true,
        // `>` after type arguments would read as a shift, and `+` and `-` as unary.
        LT | GT | PLUS | MINUS => false,
        _ => {
            p.speculate_at(end, |p| {
                p.newline_before(0) || exprs::at_binary_operator(p) || !exprs::at_expression_start(p)
            })
            .0
        }
    }
}

/// What the tokens after `(` say about an arrow function.
enum Shape {
    Arrow,
    NotArrow,
    /// Could be either, such as `(a)` or `({ a })`: the tokens after the `)` decide.
    Unsure,
}

/// Whether an arrow function with a parenthesized parameter list or type parameters starts
/// at the current token, possibly after `async`. `return_type` is false in the first branch
/// of a conditional, see [`exprs::assign`].
pub(super) fn paren_arrow_ahead(p: &mut P<'_, '_>, return_type: bool) -> bool {
    let mut n = 0;
    if p.at(ASYNC_KW) {
        if p.newline_before(1) || !(p.nth_at(1, L_PAREN) || p.nth_at(1, LT)) {
            return false;
        }
        n = 1;
    }
    match p.nth(n) {
        L_PAREN => match paren_shape(p, n) {
            Shape::Arrow => true,
            Shape::NotArrow => false,
            Shape::Unsure => arrow_after_params(p, p.pos() + n, return_type),
        },
        LT => {
            if !p.nth_is_identifier(n + 1) && !p.nth_at(n + 1, CONST_KW) {
                return false;
            }
            if p.dialect.jsx {
                return type_params_in_jsx(p, n);
            }
            let start = p.pos() + n;
            let ((), end) = p.speculate_at(start, types::type_params_opt);
            end.is_some_and(|end| p.kind_at(end) == L_PAREN && arrow_after_params(p, end, return_type))
        }
        _ => false,
    }
}

/// The TypeScript compiler's first look at `(`, at `n` tokens ahead.
fn paren_shape(p: &mut P<'_, '_>, n: usize) -> Shape {
    let second = p.nth(n + 1);
    match second {
        // `() =>`, `():` and, for recovery, `() {`.
        R_PAREN => {
            return if matches!(p.nth(n + 2), ARROW | COLON | L_BRACE) {
                Shape::Arrow
            } else {
                Shape::NotArrow
            };
        }
        // Destructuring patterns, or array and object literals.
        L_BRACK | L_BRACE => return Shape::Unsure,
        DOT3 => return Shape::Arrow,
        _ => {}
    }
    // `(public x` is not valid, but clearly meant as parameters.
    if decls::is_modifier_kind(second) && second != ASYNC_KW && p.nth_is_identifier(n + 2) {
        return if p.nth_at(n + 2, AS_KW) { Shape::NotArrow } else { Shape::Arrow };
    }
    if !p.nth_is_identifier(n + 1) && second != THIS_KW {
        return Shape::NotArrow;
    }
    match p.nth(n + 2) {
        // In Flow, `(x: T)` not followed by an arrow or a return type is a type cast.
        COLON if p.dialect.flow => {
            let after = p.closer_of(p.pos() + n).map(|close| p.kind_at(close + 1));
            if matches!(after, Some(ARROW | COLON | L_BRACE)) { Shape::Arrow } else { Shape::NotArrow }
        }
        COLON => Shape::Arrow,
        QUESTION => {
            if matches!(p.nth(n + 3), COLON | COMMA | EQ | R_PAREN) {
                Shape::Arrow
            } else {
                Shape::NotArrow
            }
        }
        COMMA | EQ | R_PAREN => Shape::Unsure,
        _ => Shape::NotArrow,
    }
}

/// Decides an unsure parameter list by what follows its `)`: an arrow, a return type and
/// an arrow, or, as the TypeScript compiler reads it, a `{` with the arrow missing.
fn arrow_after_params(p: &mut P<'_, '_>, open: usize, return_type: bool) -> bool {
    let Some(close) = p.closer_of(open) else { return false };
    let after = close + 1;
    match p.kind_at(after) {
        ARROW | L_BRACE => true,
        COLON => {
            // The `=>` after the return type is the arrow's (see `types::type_inner`).
            let (_, end) = p.speculate_at(after + 1, |p| {
                let context = p.context.with(super::Context::NO_BARE_ARROW, true);
                p.with_context(context, types::type_or_predicate)
            });
            let Some(end) = end else { return false };
            match p.kind_at(end) {
                // In the first branch of a conditional, `a ? (b): c => d : e` is an arrow
                // function only if a `:` follows its body.
                ARROW => return_type || colon_after_body(p, end + 1),
                L_BRACE => return_type || p.closer_of(end).is_some_and(|close| p.kind_at(close + 1) == COLON),
                _ => false,
            }
        }
        _ => false,
    }
}

/// Whether the arrow function body starting at `start` is followed by a `:`. The body is
/// skipped as tokens: brackets are jumped over, `?` and `:` of nested conditionals pair
/// up, and two operands in a row, as across a line break, end the expression.
fn colon_after_body(p: &mut P<'_, '_>, start: usize) -> bool {
    if p.kind_at(start) == L_BRACE {
        return p.closer_of(start).is_some_and(|close| p.kind_at(close + 1) == COLON);
    }
    let mut pending = 0;
    let mut at = start;
    // Whether the token before ended an operand, and whether it was a `.`.
    let (mut operand, mut dot) = (false, false);
    while at < start + BODY_SCAN_LIMIT {
        let kind = p.kind_at(at);
        match kind {
            L_PAREN | L_BRACK | L_BRACE => match p.closer_of(at) {
                Some(close) => {
                    at = close;
                    operand = true;
                }
                None => return false,
            },
            QUESTION => {
                pending += 1;
                operand = false;
            }
            COLON if pending == 0 => return true,
            COLON => {
                pending -= 1;
                operand = false;
            }
            COMMA | SEMICOLON | R_PAREN | R_BRACK | R_BRACE | SyntaxKind::EOF => return false,
            IN_KW | INSTANCEOF_KW | AS_KW | SATISFIES_KW | EXTENDS_KW if operand => operand = false,
            TYPEOF_KW | VOID_KW | DELETE_KW | NEW_KW | AWAIT_KW | YIELD_KW | FUNCTION_KW | CLASS_KW
            | ASYNC_KW => {
                operand = false;
            }
            BANG | PLUS2 | MINUS2 | TEMPLATE_MIDDLE => {}
            NO_SUBST_TEMPLATE | TEMPLATE_TAIL => operand = true,
            _ if !dot && (KEYWORDS.contains(kind) || LITERALS.contains(kind)) => {
                if operand {
                    return false;
                }
                operand = true;
            }
            _ => operand = dot,
        }
        dot = matches!(kind, DOT | QUESTION_DOT);
        at += 1;
    }
    false
}

/// Tokens that are operands by themselves.
const LITERALS: TokenSet = TokenSet::new(&[IDENT, PRIVATE_NAME, NUMBER, BIGINT, STRING, REGEX]);

/// In JSX dialects, `<T,`, `<T =` and `<T extends U` start type parameters, and any other
/// `<` an element. `n` is the position of the `<`.
fn type_params_in_jsx(p: &mut P<'_, '_>, n: usize) -> bool {
    let mut name = n + 1;
    if p.nth_at(name, CONST_KW) {
        name += 1;
    }
    match p.nth(name + 1) {
        EXTENDS_KW => !matches!(p.nth(name + 2), EQ | GT | SLASH),
        COMMA | EQ => true,
        // Flow: a bound, `<T: Bound>`, and `<T>(x) =>` where an arrow or a return type
        // follows the parameters, as the lexer decides too.
        COLON => p.dialect.flow,
        GT if p.dialect.flow && p.nth_at(name + 2, L_PAREN) => {
            let open = p.pos() + name + 2;
            p.closer_of(open).is_some_and(|close| matches!(p.kind_at(close + 1), ARROW | COLON))
        }
        _ => false,
    }
}
