//! Expressions, by precedence climbing for the binary operators.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::names::{self, Ctx, Last};
use super::{Done, P, decls, lookahead, stmts, types};
use crate::kind::*;

/// The binary operator at the current token: its binding strength, higher binds tighter,
/// and its number of tokens. A shift `>>` is two `>` tokens without space between them;
/// in template arguments, `>` is no operator at all.
fn binary_op(p: &P<'_, '_>) -> Option<(u8, usize)> {
    let op = match p.current() {
        PIPE2 => (1, 1),
        AMP2 => (2, 1),
        PIPE => (3, 1),
        CARET => (4, 1),
        AMP => (5, 1),
        EQ2 | NEQ => (6, 1),
        GT if p.no_gt => return None,
        GT if p.joined(p.pos() + 1) => match p.nth(1) {
            GT => (9, 2),
            GT_EQ => return None,
            _ => (7, 1),
        },
        LT | LT_EQ | GT_EQ | GT => (7, 1),
        SPACESHIP => (8, 1),
        LT2 => (9, 1),
        PLUS | MINUS => (10, 1),
        STAR | SLASH | PERCENT => (11, 1),
        DOT_STAR | ARROW_STAR => (12, 1),
        _ => return None,
    };
    Some(op)
}

const ASSIGN_OPERATORS: TokenSet =
    TokenSet::new(&[EQ, STAR_EQ, SLASH_EQ, PERCENT_EQ, PLUS_EQ, MINUS_EQ, LT2_EQ, AMP_EQ, CARET_EQ, PIPE_EQ]);

/// The assignment operator at the current token and its number of tokens, `>>=` being
/// `>` and `>=`.
fn assign_op(p: &P<'_, '_>) -> Option<usize> {
    if p.at_set(ASSIGN_OPERATORS) {
        return Some(1);
    }
    (p.at(GT) && !p.no_gt && p.nth_at(1, GT_EQ) && p.joined(p.pos() + 1)).then_some(2)
}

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
    CO_AWAIT_KW,
]);

/// An expression, the comma operator included.
pub(super) fn expr(p: &mut P<'_, '_>) -> Option<Done> {
    let mut lhs = assign_expr(p)?;
    while p.at(COMMA) && !p.nth_at(1, DOT3) {
        let m = lhs.precede(p);
        p.bump();
        if assign_expr(p).is_none() {
            p.error("expression expected");
        }
        lhs = m.complete(p, BINARY_EXPR);
    }
    Some(lhs)
}

/// An assignment expression: an expression without the comma operator, which includes
/// `throw` and `co_yield`.
pub(super) fn assign_expr(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let result = assign_inner(p);
    p.leave();
    result
}

fn assign_inner(p: &mut P<'_, '_>) -> Option<Done> {
    match p.current() {
        THROW_KW => {
            let m = p.start();
            p.bump();
            if !matches!(p.current(), SEMICOLON | R_PAREN | COMMA | COLON | R_BRACE | R_BRACK) {
                assign_expr(p);
            }
            return Some(m.complete(p, THROW_EXPR));
        }
        CO_YIELD_KW => {
            let m = p.start();
            p.bump();
            if p.at(L_BRACE) {
                decls::initializer_list(p);
            } else if assign_expr(p).is_none() {
                p.error("expression expected");
            }
            return Some(m.complete(p, CO_YIELD_EXPR));
        }
        _ => {}
    }
    let lhs = conditional_expr(p)?;
    let Some(len) = assign_op(p) else { return Some(lhs) };
    let m = lhs.precede(p);
    p.bump_n(len);
    if p.at(L_BRACE) {
        decls::initializer_list(p);
    } else if assign_expr(p).is_none() {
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
    if !p.at(COLON) {
        let middle = p.with_gt(expr);
        if middle.is_none() {
            p.error("expression expected");
        }
    }
    p.expect(COLON);
    if assign_expr(p).is_none() {
        p.error("expression expected");
    }
    p.leave();
    Some(m.complete(p, CONDITIONAL_EXPR))
}

/// A constraint after `requires`: primary expressions joined by `&&` and `||`, so that in
/// `requires (C<T>) T& f();` the parentheses are no cast and `&` no operator.
pub(super) fn constraint(p: &mut P<'_, '_>) -> Option<Done> {
    let mut lhs = constraint_operand(p)?;
    while matches!(p.current(), AMP2 | PIPE2) {
        let m = lhs.precede(p);
        p.bump();
        if constraint_operand(p).is_none() {
            p.error("constraint expected");
        }
        lhs = m.complete(p, BINARY_EXPR);
    }
    Some(lhs)
}

/// An operand of a constraint: a primary expression with its postfix operators, or one
/// negated with `!`, which compilers accept.
fn constraint_operand(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let result = if p.at(BANG) {
        let m = p.start();
        p.bump();
        if constraint_operand(p).is_none() {
            p.error("constraint expected");
        }
        Some(m.complete(p, PREFIX_EXPR))
    } else {
        primary(p).map(|done| postfix(p, done))
    };
    p.leave();
    result
}

fn binary(p: &mut P<'_, '_>, min: u8) -> Option<Done> {
    let mut lhs = unary(p)?;
    while let Some((precedence, len)) = binary_op(p) {
        // An operator before `...` belongs to a fold expression.
        if precedence < min || p.nth_at(len, DOT3) {
            break;
        }
        let m = lhs.precede(p);
        p.bump_n(len);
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
        if kind == AMP2 && p.at(IDENT) && !p.nth_at(1, COLON2) && !p.nth_at(1, L_PAREN) {
            // The address of a label, or an rvalue reference.
            p.bump_node(NAME_REF);
        } else if unary(p).is_none() {
            p.error("expression expected");
        }
        return Some(m.complete(p, PREFIX_EXPR));
    }
    match kind {
        SIZEOF_KW | ALIGNOF_KW => Some(sizeof_expr(p)),
        NEW_KW => Some(new_expr(p)),
        COLON2 if p.nth_at(1, NEW_KW) => Some(new_expr(p)),
        DELETE_KW => Some(delete_expr(p)),
        COLON2 if p.nth_at(1, DELETE_KW) => Some(delete_expr(p)),
        L_PAREN
            if !p.nth_at(1, L_BRACE)
                && !p.nth_at(1, DOT3)
                && lookahead::type_in_parens(p, p.pos(), true)
                && !fold_ahead(p) =>
        {
            let m = p.start();
            p.with_gt(|p| {
                p.bump();
                types::type_name(p);
                p.expect(R_PAREN);
            });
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

/// Whether the parenthesis at the current token holds a fold expression, which a cast
/// test could mistake for a type: `(... op x)` or `(x op ...)`.
fn fold_ahead(p: &P<'_, '_>) -> bool {
    p.closer(p.pos()).is_some_and(|closer| closer >= 2 && p.kind_at(closer - 1) == DOT3)
}

/// `sizeof` and `alignof`, with a type in parentheses or an expression, and
/// `sizeof...(pack)`.
fn sizeof_expr(p: &mut P<'_, '_>) -> Done {
    let kind = if p.at(SIZEOF_KW) { SIZEOF_EXPR } else { ALIGNOF_EXPR };
    let m = p.start();
    p.bump();
    if p.eat(DOT3) {
        p.with_gt(|p| {
            if p.expect(L_PAREN) {
                if p.at(IDENT) {
                    p.bump_node(NAME_REF);
                } else {
                    p.error("name expected");
                }
                p.expect(R_PAREN);
            }
        });
        return m.complete(p, kind);
    }
    let open = p.pos();
    if p.at(L_PAREN)
        && lookahead::type_in_parens(p, open, false)
        && p.closer(open).is_none_or(|closer| p.kind_at(closer + 1) != L_BRACE)
    {
        p.with_gt(|p| {
            p.bump();
            types::type_name(p);
            p.expect(R_PAREN);
        });
    } else if unary(p).is_none() {
        p.error("expression expected");
    }
    m.complete(p, kind)
}

/// `new`, with placement arguments, the type and an initializer.
fn new_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.eat(COLON2);
    p.bump();
    if p.at(L_PAREN) {
        let closer = p.closer(p.pos());
        let placement = closer.is_none_or(|closer| {
            let after = p.kind_at(closer + 1);
            matches!(after, IDENT | COLON2 | L_PAREN) || lookahead::TYPE_START.contains(after)
        });
        if placement {
            arg_list(p, false);
        }
    }
    if p.at(L_PAREN) {
        p.with_gt(|p| {
            p.bump();
            types::type_name(p);
            p.expect(R_PAREN);
        });
    } else {
        new_type(p);
    }
    match p.current() {
        L_PAREN => arg_list(p, false),
        L_BRACE => {
            decls::initializer_list(p);
        }
        _ => {}
    }
    m.complete(p, NEW_EXPR)
}

/// The type of a `new` expression: specifiers, pointers and array sizes, but no
/// parentheses, which hold the initializer.
fn new_type(p: &mut P<'_, '_>) {
    let m = p.start();
    let specs = types::specifiers(p, lookahead::Spec::Abstract);
    if !specs.any {
        p.error("type expected");
    }
    loop {
        match p.current() {
            STAR | AMP | AMP2 => {
                p.bump();
                while p.at_set(QUALIFIERS) {
                    p.bump();
                }
            }
            L_BRACK if !p.nth_at(1, L_BRACK) => {
                p.with_gt(|p| {
                    p.bump();
                    if !p.at(R_BRACK) && expr(p).is_none() {
                        p.error("size expected");
                    }
                    p.expect(R_BRACK);
                });
            }
            _ => break,
        }
    }
    m.complete(p, TYPE_NAME);
}

/// `delete`, with `[]` or without, and its operand.
fn delete_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.eat(COLON2);
    p.bump();
    if p.at(L_BRACK) && p.nth_at(1, R_BRACK) {
        p.bump_n(2);
    }
    if unary(p).is_none() {
        p.error("expression expected");
    }
    m.complete(p, DELETE_EXPR)
}

fn primary(p: &mut P<'_, '_>) -> Option<Done> {
    let done = match p.current() {
        IDENT if starts_concatenation(p) => string(p),
        STRING_LITERAL => string(p),
        IDENT if trait_builtin(p) => builtin(p),
        IDENT | COLON2 | OPERATOR_KW | DECLTYPE_KW => {
            let name = names::name(p, Ctx::Expr, Last::Ref)?;
            if p.at(L_BRACE) && !p.no_brace && !p.braces_hold_statements(p.pos()) {
                let m = name.precede(p);
                decls::initializer_list(p);
                m.complete(p, FUNCTIONAL_CAST)
            } else {
                name
            }
        }
        TYPENAME_KW => {
            let m = p.start();
            let t = p.start();
            let specs = p.start();
            types::type_path_after_typename(p);
            specs.complete(p, SPECIFIERS);
            t.complete(p, TYPE_NAME);
            cast_operand(p);
            m.complete(p, FUNCTIONAL_CAST)
        }
        kind if TYPE_KEYWORDS.contains(kind) => {
            let m = p.start();
            let t = p.start();
            let specs = p.start();
            while p.at_set(TYPE_KEYWORDS) {
                p.bump();
            }
            specs.complete(p, SPECIFIERS);
            t.complete(p, TYPE_NAME);
            cast_operand(p);
            m.complete(p, FUNCTIONAL_CAST)
        }
        INT_LITERAL | FLOAT_LITERAL | CHAR_LITERAL | TRUE_KW | FALSE_KW | NULLPTR_KW => p.bump_node(LITERAL),
        THIS_KW => p.bump_node(THIS_EXPR),
        L_PAREN if p.nth_at(1, L_BRACE) => {
            let m = p.start();
            p.with_gt(|p| {
                p.bump();
                stmts::compound_stmt(p);
                p.expect(R_PAREN);
            });
            m.complete(p, STMT_EXPR)
        }
        L_PAREN => paren_expr(p),
        L_BRACK => lambda(p),
        L_BRACE => decls::initializer_list(p)?,
        CAST_KW => cxx_cast(p),
        TYPEID_KW => typeid_expr(p),
        NOEXCEPT_KW if p.nth_at(1, L_PAREN) => {
            let m = p.start();
            p.bump();
            p.with_gt(|p| {
                p.bump();
                if expr(p).is_none() {
                    p.error("expression expected");
                }
                p.expect(R_PAREN);
            });
            m.complete(p, NOEXCEPT_EXPR)
        }
        REQUIRES_KW => requires_expr(p),
        BUILTIN_KW => builtin(p),
        _ => return None,
    };
    Some(done)
}

/// The arguments or braced initializer after the type of a functional cast.
fn cast_operand(p: &mut P<'_, '_>) {
    match p.current() {
        L_PAREN => arg_list(p, false),
        L_BRACE => {
            decls::initializer_list(p);
        }
        _ => p.error("`(` or `{` expected"),
    }
}

/// A parenthesized expression or a fold expression.
fn paren_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    let fold = p.with_gt(|p| {
        p.bump();
        let mut fold = false;
        if p.at(DOT3) {
            // `(... op x)`.
            fold = true;
            p.bump();
            fold_operator(p);
            if binary(p, 1).is_none() {
                p.error("expression expected");
            }
        } else if expr(p).is_none() {
            p.error("expression expected");
        } else if let Some(len) = fold_op_len(p)
            && p.nth_at(len, DOT3)
        {
            // `(x op ...)` and `(x op ... op y)`.
            fold = true;
            p.bump_n(len + 1);
            if fold_op_len(p).is_some() {
                fold_operator(p);
                if binary(p, 1).is_none() {
                    p.error("expression expected");
                }
            }
        }
        p.expect(R_PAREN);
        fold
    });
    m.complete(p, if fold { FOLD_EXPR } else { PAREN_EXPR })
}

/// The number of tokens of the operator at the current token that a fold expression can
/// use, if it is one.
fn fold_op_len(p: &P<'_, '_>) -> Option<usize> {
    if p.at(COMMA) {
        return Some(1);
    }
    binary_op(p).map(|(_, len)| len).or_else(|| assign_op(p))
}

fn fold_operator(p: &mut P<'_, '_>) {
    match fold_op_len(p) {
        Some(len) => p.bump_n(len),
        None => p.error("operator expected"),
    }
}

/// Whether the name at the current token is a builtin type trait that takes types, such
/// as `__is_same(T, U)` or `__has_trivial_destructor(T)`.
fn trait_builtin(p: &P<'_, '_>) -> bool {
    let name = p.current_text();
    (name.starts_with(b"__is_") || name.starts_with(b"__has_") || name.starts_with(b"__reference_"))
        && p.nth_at(1, L_PAREN)
}

/// Whether the name at the current token starts a concatenation with a string, as in
/// `PRIX64 "\n"`: names, possibly with arguments, follow up to a string literal.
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
            IDENT if !matches!(p.nth(1), L_BRACK | DOT | ARROW | PLUS2 | MINUS2 | COLON2 | LT | L_BRACE) => {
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
            L_BRACK if !p.nth_at(1, L_BRACK) => {
                let m = lhs.precede(p);
                p.with_gt(|p| {
                    p.bump();
                    if p.at(L_BRACE) {
                        decls::initializer_list(p);
                    } else if expr(p).is_none() {
                        p.error("index expected");
                    }
                    p.expect(R_BRACK);
                });
                m.complete(p, INDEX_EXPR)
            }
            L_PAREN => {
                let macro_like = lhs.kind() == NAME_REF
                    && p.pos() > 0
                    && (lookahead::looks_like_attribute(p, p.pos() - 1)
                        || p.text_at(p.pos() - 1) == b"offsetof");
                let m = lhs.precede(p);
                arg_list(p, macro_like);
                m.complete(p, CALL_EXPR)
            }
            DOT | ARROW => {
                let m = lhs.precede(p);
                p.bump();
                p.eat(TEMPLATE_KW);
                member_name(p);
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

/// The member after `.` or `->`: a name, possibly qualified or with template arguments,
/// a destructor name or an operator name.
fn member_name(p: &mut P<'_, '_>) {
    match p.current() {
        IDENT | COLON2 | TILDE | OPERATOR_KW => {
            if p.at(IDENT) && !p.nth_at(1, COLON2) && !p.nth_at(1, LT) {
                p.bump_node(NAME);
            } else if names::name(p, Ctx::Expr, Last::Ref).is_none() {
                p.error("member name expected");
            }
        }
        _ => p.error("member name expected"),
    }
}

/// The arguments of a call. A call to a name that looks like a macro may take types or
/// other tokens as arguments.
pub(super) fn arg_list(p: &mut P<'_, '_>, macro_like: bool) {
    let m = p.start();
    p.bump();
    let saved = (std::mem::replace(&mut p.no_gt, false), std::mem::replace(&mut p.no_brace, false));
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
    (p.no_gt, p.no_brace) = saved;
    p.expect(R_PAREN);
    m.complete(p, ARG_LIST);
}

fn argument(p: &mut P<'_, '_>, macro_like: bool) {
    let shape = if macro_like { lookahead::argument_ahead(p) } else { lookahead::Argument::Plain };
    let declaration =
        macro_like && lookahead::TYPE_START.contains(p.current()) && lookahead::declaration_argument(p);
    // A functional cast, as in `EXPECT_DEATH(void(f()), "")`, is no type.
    let cast =
        p.at_set(TYPE_KEYWORDS) && matches!(p.nth(1), L_PAREN | L_BRACE) && !matches!(p.nth(2), STAR | AMP);
    if macro_like
        && shape != lookahead::Argument::Raw
        && !declaration
        && !cast
        && lookahead::type_argument_ahead(p, false)
    {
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
    } else if let Some(arg) = assign_expr(p) {
        if p.at(DOT3) {
            let m = arg.precede(p);
            p.bump();
            m.complete(p, PACK_EXPANSION);
        }
    } else {
        p.error("argument expected");
    }
}

/// `static_cast<T>(e)` and the other named casts.
fn cxx_cast(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    let lt = p.pos() + 1;
    p.bump();
    if p.at(LT) {
        let closer = names::template_args_at(p, lt - 1, Ctx::Type);
        p.bump();
        let saved = std::mem::replace(&mut p.no_gt, true);
        types::type_name(p);
        p.no_gt = saved;
        if let Some(closer) = closer
            && p.pos() < closer
        {
            p.error("`>` expected");
            let error = p.start();
            while p.pos() < closer && !p.at_eof() {
                p.bump();
            }
            error.complete(p, SyntaxKind::ERROR);
        }
        p.expect(GT);
    } else {
        p.error("`<` expected");
    }
    p.with_gt(|p| {
        if p.expect(L_PAREN) {
            if expr(p).is_none() {
                p.error("expression expected");
            }
            p.expect(R_PAREN);
        }
    });
    m.complete(p, CXX_CAST_EXPR)
}

/// `typeid` with a type or an expression in parentheses.
fn typeid_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    let open = p.pos();
    p.with_gt(|p| {
        if p.expect(L_PAREN) {
            if lookahead::type_in_parens(p, open, false) {
                types::type_name(p);
            } else if expr(p).is_none() {
                p.error("expression expected");
            }
            p.expect(R_PAREN);
        }
    });
    m.complete(p, TYPEID_EXPR)
}

/// A lambda: captures, template parameters, parameters, specifiers and the body.
fn lambda(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    let no_brace = std::mem::replace(&mut p.no_brace, false);
    let captures = p.start();
    p.bump();
    p.with_gt(|p| {
        while !p.at(R_BRACK) && !p.at_eof() {
            let before = p.pos();
            capture(p);
            if !p.eat(COMMA) {
                if p.pos() == before {
                    p.error_and_skip("capture expected", TokenSet::new(&[R_BRACK, L_BRACE, SEMICOLON]));
                }
                break;
            }
        }
        p.expect(R_BRACK);
    });
    captures.complete(p, LAMBDA_CAPTURE);
    if p.at(LT) {
        types::template_param_list(p);
        if p.at(REQUIRES_KW) {
            decls::requires_clause(p);
        }
    }
    while p.at(L_BRACK) && p.nth_at(1, L_BRACK) || p.at(ATTRIBUTE_KW) {
        types::attribute_spec(p);
    }
    if p.at(L_PAREN) {
        types::param_list(p);
    }
    loop {
        match p.current() {
            MUTABLE_KW | CONSTEXPR_KW | CONSTEVAL_KW | STATIC_KW => p.bump(),
            NOEXCEPT_KW => types::noexcept_spec(p),
            THROW_KW if p.nth_at(1, L_PAREN) => {
                let n = p.start();
                p.bump();
                p.token_tree();
                n.complete(p, THROW_SPEC);
            }
            ATTRIBUTE_KW | DECLSPEC_KW => types::attribute_spec(p),
            L_BRACK if p.nth_at(1, L_BRACK) => types::attribute_spec(p),
            ARROW => types::trailing_return(p),
            REQUIRES_KW => decls::requires_clause(p),
            IDENT if lookahead::looks_like_attribute(p, p.pos()) => types::macro_specifier(p),
            _ => break,
        }
    }
    let in_function = std::mem::replace(&mut p.in_function, 1);
    stmts::compound_stmt(p);
    p.in_function = in_function;
    p.no_brace = no_brace;
    m.complete(p, LAMBDA_EXPR)
}

/// One capture of a lambda.
fn capture(p: &mut P<'_, '_>) {
    let m = p.start();
    match p.current() {
        EQ | THIS_KW => p.bump(),
        AMP if matches!(p.nth(1), COMMA | R_BRACK) => p.bump(),
        STAR if p.nth_at(1, THIS_KW) => p.bump_n(2),
        _ => {
            p.eat(AMP);
            p.eat(DOT3);
            if p.at(IDENT) {
                p.bump();
            } else {
                p.error("capture expected");
            }
            p.eat(DOT3);
            match p.current() {
                EQ => {
                    p.bump();
                    decls::initializer(p);
                }
                L_BRACE => {
                    decls::initializer_list(p);
                }
                L_PAREN => arg_list(p, false),
                _ => {}
            }
        }
    }
    m.complete(p, CAPTURE);
}

/// `requires`, parameters if any, and the requirements in braces.
fn requires_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    if p.at(L_PAREN) {
        types::param_list(p);
    }
    if p.at(L_BRACE) && p.enter() {
        let list = p.start();
        p.bump();
        let saved = (std::mem::replace(&mut p.no_gt, false), std::mem::replace(&mut p.no_brace, false));
        while !p.at(R_BRACE) && !p.at_eof() {
            let before = p.pos();
            requirement(p);
            if p.pos() == before {
                p.error_and_skip("requirement expected", TokenSet::new(&[R_BRACE]));
            }
        }
        (p.no_gt, p.no_brace) = saved;
        p.expect(R_BRACE);
        list.complete(p, REQUIREMENT_LIST);
        p.leave();
    } else {
        p.error("`{` expected");
    }
    m.complete(p, REQUIRES_EXPR)
}

fn requirement(p: &mut P<'_, '_>) {
    let m = p.start();
    match p.current() {
        TYPENAME_KW => {
            types::type_path_after_typename(p);
        }
        REQUIRES_KW => decls::requires_clause(p),
        L_BRACE => {
            p.bump();
            if expr(p).is_none() {
                p.error("expression expected");
            }
            p.expect(R_BRACE);
            p.eat(NOEXCEPT_KW);
            if p.at(ARROW) {
                types::trailing_return(p);
            }
        }
        _ => {
            if expr(p).is_none() {
                p.error("requirement expected");
            }
        }
    }
    if !p.eat(SEMICOLON) {
        p.error("`;` expected");
    }
    m.complete(p, REQUIREMENT);
}

/// The builtins that take types: which of their arguments are types, by name.
fn builtin(p: &mut P<'_, '_>) -> Done {
    let text = p.current_text();
    let types: &[bool] = match text {
        b"__builtin_offsetof" | b"__builtin_bit_cast" => &[true, false],
        b"__builtin_va_arg" | b"__builtin_convertvector" => &[false, true],
        _ if p.at(IDENT) => &[],
        _ => &[true, true],
    };
    let traits = p.at(IDENT);
    let m = p.start();
    p.bump();
    p.with_gt(|p| {
        if p.expect(L_PAREN) {
            let mut index = 0;
            while !p.at(R_PAREN) && !p.at_eof() {
                let is_type = if traits {
                    lookahead::type_argument_ahead(p, true)
                } else {
                    types.get(index).copied().unwrap_or(false)
                };
                if is_type {
                    types::type_name(p);
                    p.eat(DOT3);
                } else if assign_expr(p).is_none() {
                    p.error("expression expected");
                    break;
                }
                index += 1;
                if !p.eat(COMMA) {
                    break;
                }
            }
            p.expect(R_PAREN);
        }
    });
    m.complete(p, BUILTIN_EXPR)
}
