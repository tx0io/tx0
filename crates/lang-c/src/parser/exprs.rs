//! Expressions, by precedence climbing for the binary operators.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::{Done, P, decls, lookahead, stmts, types};
use crate::kind::*;

/// The binding strength of a binary operator; higher binds tighter.
fn precedence(kind: SyntaxKind) -> Option<u8> {
    let precedence = match kind {
        PIPE2 => 1,
        AMP2 => 2,
        PIPE => 3,
        CARET => 4,
        AMP => 5,
        EQ2 | NEQ => 6,
        LT | GT | LT_EQ | GT_EQ => 7,
        LT2 | GT2 => 8,
        PLUS | MINUS => 9,
        STAR | SLASH | PERCENT => 10,
        _ => return None,
    };
    Some(precedence)
}

const ASSIGN_OPERATORS: TokenSet = TokenSet::new(&[
    EQ, STAR_EQ, SLASH_EQ, PERCENT_EQ, PLUS_EQ, MINUS_EQ, LT2_EQ, GT2_EQ, AMP_EQ, CARET_EQ, PIPE_EQ,
]);

const PREFIX_OPERATORS: TokenSet = TokenSet::new(&[
    PLUS2,
    MINUS2,
    AMP,
    STAR,
    PLUS,
    MINUS,
    TILDE,
    BANG,
    AMP2,
    EXTENSION_KW,
    REAL_KW,
    IMAG_KW,
]);

/// An expression, the comma operator included.
pub(super) fn expr(p: &mut P<'_, '_>) -> Option<Done> {
    let mut lhs = assign_expr(p)?;
    while p.at(COMMA) {
        let m = lhs.precede(p);
        p.bump();
        if assign_expr(p).is_none() {
            p.error("expression expected");
        }
        lhs = m.complete(p, BINARY_EXPR);
    }
    Some(lhs)
}

/// An assignment expression: an expression without the comma operator.
pub(super) fn assign_expr(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let result = assign_inner(p);
    p.leave();
    result
}

fn assign_inner(p: &mut P<'_, '_>) -> Option<Done> {
    let lhs = conditional_expr(p)?;
    if !p.at_set(ASSIGN_OPERATORS) {
        return Some(lhs);
    }
    let m = lhs.precede(p);
    p.bump();
    if assign_expr(p).is_none() {
        p.error("expression expected");
    }
    Some(m.complete(p, ASSIGN_EXPR))
}

/// A conditional expression, with GNU's `a ?: b`.
pub(super) fn conditional_expr(p: &mut P<'_, '_>) -> Option<Done> {
    let lhs = binary(p, 1)?;
    if !p.at(QUESTION) {
        return Some(lhs);
    }
    if !p.enter() {
        return Some(lhs);
    }
    let m = lhs.precede(p);
    p.bump();
    if !p.at(COLON) && expr(p).is_none() {
        p.error("expression expected");
    }
    p.expect(COLON);
    if conditional_expr(p).is_none() {
        p.error("expression expected");
    }
    p.leave();
    Some(m.complete(p, CONDITIONAL_EXPR))
}

fn binary(p: &mut P<'_, '_>, min: u8) -> Option<Done> {
    let mut lhs = unary(p)?;
    while let Some(precedence) = precedence(p.current()) {
        if precedence < min {
            break;
        }
        let m = lhs.precede(p);
        p.bump();
        if binary(p, precedence + 1).is_none() {
            p.error("expression expected");
        }
        lhs = m.complete(p, BINARY_EXPR);
    }
    Some(lhs)
}

fn unary(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let result = unary_inner(p);
    p.leave();
    result
}

fn unary_inner(p: &mut P<'_, '_>) -> Option<Done> {
    let kind = p.current();
    if PREFIX_OPERATORS.contains(kind) {
        let m = p.start();
        p.bump();
        if kind == AMP2 && p.at(IDENT) {
            // The address of a label.
            p.bump_node(NAME_REF);
        } else if unary(p).is_none() {
            p.error("expression expected");
        }
        return Some(m.complete(p, PREFIX_EXPR));
    }
    match kind {
        SIZEOF_KW | ALIGNOF_KW => {
            let m = p.start();
            p.bump();
            let open = p.pos();
            if p.at(L_PAREN)
                && lookahead::type_in_parens(p, open, false)
                && p.closer(open).is_none_or(|closer| p.kind_at(closer + 1) != L_BRACE)
            {
                p.bump();
                types::type_name(p);
                p.expect(R_PAREN);
            } else if unary(p).is_none() {
                p.error("expression expected");
            }
            Some(m.complete(p, if kind == SIZEOF_KW { SIZEOF_EXPR } else { ALIGNOF_EXPR }))
        }
        L_PAREN if !p.nth_at(1, L_BRACE) && lookahead::type_in_parens(p, p.pos(), true) => {
            let m = p.start();
            p.bump();
            types::type_name(p);
            p.expect(R_PAREN);
            if p.at(L_BRACE) {
                decls::initializer_list(p);
                let literal = m.complete(p, COMPOUND_LITERAL);
                return Some(postfix(p, literal));
            }
            if unary(p).is_none() {
                p.error("expression expected");
            }
            Some(m.complete(p, CAST_EXPR))
        }
        _ => {
            let primary = primary(p)?;
            Some(postfix(p, primary))
        }
    }
}

fn primary(p: &mut P<'_, '_>) -> Option<Done> {
    let done = match p.current() {
        IDENT if starts_concatenation(p) => string(p),
        STRING_LITERAL => string(p),
        IDENT => p.bump_node(NAME_REF),
        INT_LITERAL | FLOAT_LITERAL | CHAR_LITERAL | TRUE_KW | FALSE_KW | NULLPTR_KW => p.bump_node(LITERAL),
        L_PAREN if p.nth_at(1, L_BRACE) => {
            let m = p.start();
            p.bump();
            stmts::compound_stmt(p);
            p.expect(R_PAREN);
            m.complete(p, STMT_EXPR)
        }
        L_PAREN => {
            let m = p.start();
            p.bump();
            if expr(p).is_none() {
                p.error("expression expected");
            }
            p.expect(R_PAREN);
            m.complete(p, PAREN_EXPR)
        }
        GENERIC_KW => generic_selection(p),
        BUILTIN_KW => builtin(p),
        _ => return None,
    };
    Some(done)
}

/// Whether the name at the current token starts a concatenation with a string, as in
/// `KERN_INFO "text"`, `PRIX64 "\n"` or `__stringify(x) "\n"`: names, possibly with
/// arguments, follow up to a string literal.
fn starts_concatenation(p: &P<'_, '_>) -> bool {
    let mut at = p.pos() + 1;
    if p.kind_at(at) == L_PAREN {
        match p.closer(at) {
            Some(closer) => at = closer + 1,
            None => return false,
        }
    }
    for _ in 0..4 {
        match p.kind_at(at) {
            STRING_LITERAL => return true,
            IDENT => at += 1,
            _ => return false,
        }
    }
    false
}

/// A string literal, or adjacent strings and names, as a `LITERAL` or a
/// `STRING_CONCAT`.
pub(super) fn string(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    let count = string_parts(p);
    m.complete(p, if count == 1 { LITERAL } else { STRING_CONCAT })
}

/// The strings and names of a concatenation. Returns how many there were.
fn string_parts(p: &mut P<'_, '_>) -> usize {
    let mut count = 0;
    loop {
        match p.current() {
            STRING_LITERAL => p.bump(),
            // A name between or after strings is a macro that expands to one, possibly
            // with arguments, unless it is followed by what makes it an operand of its own.
            IDENT if !matches!(p.nth(1), L_BRACK | DOT | ARROW | PLUS2 | MINUS2) => {
                let name = p.bump_node(NAME_REF);
                if p.at(L_PAREN) {
                    let call = name.precede(p);
                    arg_list(p, true);
                    call.complete(p, CALL_EXPR);
                }
            }
            _ => break,
        }
        count += 1;
    }
    count
}

fn postfix(p: &mut P<'_, '_>, mut lhs: Done) -> Done {
    loop {
        // A bracket on the next line after a macro call starts the statement it takes, as
        // in `list_for_each(p, head)\n\t(void) f(p);`.
        if matches!(p.current(), L_PAREN | L_BRACK | PLUS2 | MINUS2)
            && lhs.kind() == CALL_EXPR
            && p.newline_before(p.pos())
        {
            return lhs;
        }
        lhs = match p.current() {
            L_BRACK => {
                let m = lhs.precede(p);
                p.bump();
                if expr(p).is_none() {
                    p.error("index expected");
                }
                p.expect(R_BRACK);
                m.complete(p, INDEX_EXPR)
            }
            L_PAREN => {
                let macro_like = lhs.kind() == NAME_REF;
                let m = lhs.precede(p);
                arg_list(p, macro_like);
                m.complete(p, CALL_EXPR)
            }
            DOT | ARROW => {
                let m = lhs.precede(p);
                p.bump();
                if p.at(IDENT) {
                    p.bump_node(NAME);
                } else {
                    p.error("member name expected");
                }
                m.complete(p, FIELD_EXPR)
            }
            PLUS2 | MINUS2 => {
                let m = lhs.precede(p);
                p.bump();
                m.complete(p, POSTFIX_EXPR)
            }
            // A macro call that makes a string, before a string literal, or in an `asm`
            // template before other such calls.
            STRING_LITERAL if lhs.kind() == CALL_EXPR => {
                let m = lhs.precede(p);
                string_parts(p);
                m.complete(p, STRING_CONCAT)
            }
            IDENT if p.in_asm && lhs.kind() == CALL_EXPR => {
                let m = lhs.precede(p);
                string_parts(p);
                m.complete(p, STRING_CONCAT)
            }
            _ => return lhs,
        };
    }
}

/// The arguments of a call. A call to a name may be a macro, whose arguments can also be
/// types or other tokens.
fn arg_list(p: &mut P<'_, '_>, macro_like: bool) {
    let m = p.start();
    p.bump();
    if !p.at(R_PAREN) {
        loop {
            let before = p.pos();
            argument(p, macro_like);
            if p.eat(COMMA) {
                if p.at(R_PAREN) && macro_like {
                    // An empty last argument.
                    let empty = p.start();
                    empty.complete(p, MACRO_ARG);
                }
                continue;
            }
            if p.at(R_PAREN) || p.at_list_stop() && !p.at_item_start() {
                break;
            }
            if p.pos() == before {
                p.error_and_skip("argument expected", TokenSet::EMPTY);
            } else {
                p.error_and_skip("`,` or `)` expected", TokenSet::EMPTY);
            }
            if p.at_item_start() || p.at_eof() {
                break;
            }
            p.eat(COMMA);
        }
    }
    p.expect(R_PAREN);
    m.complete(p, ARG_LIST);
}

fn argument(p: &mut P<'_, '_>, macro_like: bool) {
    let shape = if macro_like { lookahead::argument_ahead(p) } else { lookahead::Argument::Plain };
    let declaration =
        macro_like && lookahead::TYPE_START.contains(p.current()) && lookahead::declaration_argument(p);
    if shape != lookahead::Argument::Raw && !declaration && lookahead::type_argument_ahead(p) {
        types::type_name(p);
    } else if declaration || shape != lookahead::Argument::Plain {
        let m = p.start();
        while !matches!(p.current(), COMMA | R_PAREN) && !p.at_eof() {
            if p.at(R_BRACE) || p.at(R_BRACK) || p.at(SEMICOLON) && p.at_item_start() {
                break;
            }
            p.skip_balanced();
        }
        m.complete(p, MACRO_ARG);
    } else if assign_expr(p).is_none() {
        p.error("argument expected");
    }
}

fn generic_selection(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    if p.expect(L_PAREN) {
        if assign_expr(p).is_none() {
            p.error("expression expected");
        }
        while p.eat(COMMA) {
            let association = p.start();
            if !p.eat(DEFAULT_KW) {
                types::type_name(p);
            }
            p.expect(COLON);
            if assign_expr(p).is_none() {
                p.error("expression expected");
            }
            association.complete(p, GENERIC_ASSOC);
        }
        p.expect(R_PAREN);
    }
    m.complete(p, GENERIC_SELECTION)
}

/// The builtins that take types: which of their arguments are types, by name.
fn builtin(p: &mut P<'_, '_>) -> Done {
    let types: &[bool] = match p.current_text() {
        b"__builtin_offsetof" | b"__builtin_bit_cast" => &[true, false],
        b"__builtin_va_arg" | b"__builtin_convertvector" => &[false, true],
        _ => &[true, true],
    };
    let m = p.start();
    p.bump();
    if p.expect(L_PAREN) {
        let mut index = 0;
        loop {
            if types.get(index).copied().unwrap_or(false) {
                types::type_name(p);
            } else if assign_expr(p).is_none() {
                p.error("expression expected");
            }
            index += 1;
            if !p.eat(COMMA) {
                break;
            }
        }
        p.expect(R_PAREN);
    }
    m.complete(p, BUILTIN_EXPR)
}
