//! Expressions, from the comma operator down to primary expressions.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::{Context, Done, P, classes, decls, jsx, lookahead, stmts, types};
use crate::kind::*;
use crate::lexer::{BAD_ESCAPE, Reading};

/// Binding power of binary operators, as in the TypeScript compiler. `??` binds like the
/// conditional operator, below `||`.
mod precedence {
    pub(super) const LOWEST: u8 = 0;
    pub(super) const COALESCE: u8 = 4;
    pub(super) const LOGICAL_OR: u8 = 5;
    pub(super) const LOGICAL_AND: u8 = 6;
    pub(super) const BITWISE_OR: u8 = 7;
    pub(super) const BITWISE_XOR: u8 = 8;
    pub(super) const BITWISE_AND: u8 = 9;
    pub(super) const EQUALITY: u8 = 10;
    pub(super) const RELATIONAL: u8 = 11;
    pub(super) const SHIFT: u8 = 12;
    pub(super) const ADDITIVE: u8 = 13;
    pub(super) const MULTIPLICATIVE: u8 = 14;
    pub(super) const EXPONENTIATION: u8 = 15;
}

/// A binary or assignment operator at the current position: its binding power (zero for
/// assignments), the number of tokens it spans, and whether it assigns.
#[derive(Clone, Copy)]
pub(super) struct Operator {
    precedence: u8,
    tokens: usize,
    assigns: bool,
}

/// The operator starting at the current token, composing `<`, `>` and `=` that touch into
/// shifts, comparisons and compound assignments.
pub(super) fn operator(p: &mut P<'_, '_>) -> Option<Operator> {
    use precedence::*;
    let binary = |precedence, tokens| Some(Operator { precedence, tokens, assigns: false });
    let assign = |tokens| Some(Operator { precedence: 0, tokens, assigns: true });
    match p.current() {
        GT => {
            let mut count = 1;
            while count < 3 && p.nth_at(count, GT) && p.joined(count) {
                count += 1;
            }
            if p.nth_at(count, EQ) && p.joined(count) {
                if count == 1 { binary(RELATIONAL, 2) } else { assign(count + 1) }
            } else if count == 1 {
                binary(RELATIONAL, 1)
            } else {
                binary(SHIFT, count)
            }
        }
        LT => {
            if p.nth_at(1, LT) && p.joined(1) {
                if p.nth_at(2, EQ) && p.joined(2) { assign(3) } else { binary(SHIFT, 2) }
            } else if p.nth_at(1, EQ) && p.joined(1) {
                binary(RELATIONAL, 2)
            } else {
                binary(RELATIONAL, 1)
            }
        }
        QUESTION2 => binary(COALESCE, 1),
        PIPE2 => binary(LOGICAL_OR, 1),
        AMP2 => binary(LOGICAL_AND, 1),
        PIPE => binary(BITWISE_OR, 1),
        CARET => binary(BITWISE_XOR, 1),
        AMP => binary(BITWISE_AND, 1),
        EQ2 | EQ3 | NEQ | NEQ2 => binary(EQUALITY, 1),
        INSTANCEOF_KW | AS_KW | SATISFIES_KW => binary(RELATIONAL, 1),
        IN_KW if !p.has(Context::NO_IN) => binary(RELATIONAL, 1),
        PLUS | MINUS => binary(ADDITIVE, 1),
        STAR | SLASH | PERCENT => binary(MULTIPLICATIVE, 1),
        STAR2 => binary(EXPONENTIATION, 1),
        EQ | PLUS_EQ | MINUS_EQ | STAR_EQ | STAR2_EQ | SLASH_EQ | PERCENT_EQ | AMP_EQ | PIPE_EQ
        | CARET_EQ | AMP2_EQ | PIPE2_EQ | QUESTION2_EQ => assign(1),
        _ => None,
    }
}

/// Whether the current token starts a binary operator, assignments excluded.
pub(super) fn at_binary_operator(p: &mut P<'_, '_>) -> bool {
    operator(p).is_some_and(|op| !op.assigns)
}

/// An expression with the comma operator: `a, b, c` is one `SEQUENCE_EXPR`.
pub(super) fn expr(p: &mut P<'_, '_>) -> Option<Done> {
    let context = p.context.with(Context::DECORATOR, false);
    p.with_context(context, |p| {
        let first = assign(p)?;
        if !p.at(COMMA) {
            return Some(first);
        }
        let m = first.precede(p);
        while p.eat(COMMA) {
            assign(p);
        }
        Some(m.complete(p, SEQUENCE_EXPR))
    })
}

/// An expression where `in` is an operator, whatever the context.
pub(super) fn expr_allow_in(p: &mut P<'_, '_>) -> Option<Done> {
    let context = p.context.with(Context::NO_IN, false);
    p.with_context(context, expr)
}

pub(super) fn assign_allow_in(p: &mut P<'_, '_>) -> Option<Done> {
    let context = p.context.with(Context::NO_IN, false);
    p.with_context(context, assign)
}

/// An assignment expression: the operand of a comma, an argument, an initializer.
pub(super) fn assign(p: &mut P<'_, '_>) -> Option<Done> {
    assign_with(p, true)
}

/// An assignment expression. With `return_type` false, as in the first branch of a
/// conditional, `a ? (b): c => d` is not read as an arrow function with return type `c`
/// unless another `:` follows it.
fn assign_with(p: &mut P<'_, '_>, return_type: bool) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let result = assign_inner(p, return_type);
    p.leave();
    result
}

fn assign_inner(p: &mut P<'_, '_>, return_type: bool) -> Option<Done> {
    if at_yield_expression(p) {
        return Some(yield_expr(p));
    }
    if lookahead::paren_arrow_ahead(p, return_type) {
        return Some(paren_arrow(p, return_type));
    }
    if p.at(ASYNC_KW)
        && p.nth_is_identifier(1)
        && p.nth_at(2, ARROW)
        && !p.newline_before(1)
        && !p.newline_before(2)
    {
        let m = p.start();
        p.bump();
        p.bump_node(NAME);
        return Some(arrow_rest(p, m, true, return_type));
    }
    if p.at_identifier() && p.nth_at(1, ARROW) {
        let m = p.start();
        p.bump_node(NAME);
        return Some(arrow_rest(p, m, false, return_type));
    }
    let lhs = binary(p, precedence::LOWEST)?;
    if is_assignment_target(lhs.kind())
        && let Some(op) = operator(p).filter(|op| op.assigns)
    {
        let m = lhs.precede(p);
        for _ in 0..op.tokens {
            p.bump();
        }
        assign_with(p, return_type);
        return Some(m.complete(p, ASSIGN_EXPR));
    }
    Some(conditional_rest(p, lhs, return_type))
}

/// Expressions that may stand left of an assignment operator as far as the grammar is
/// concerned; whether the target is valid is checked later.
fn is_assignment_target(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        NAME_REF
            | MEMBER_EXPR
            | INDEX_EXPR
            | CALL_EXPR
            | NEW_EXPR
            | PAREN_EXPR
            | ARRAY_EXPR
            | OBJECT_EXPR
            | THIS_EXPR
            | SUPER_EXPR
            | LITERAL
            | TEMPLATE_EXPR
            | TAGGED_TEMPLATE_EXPR
            | FUNCTION_EXPR
            | CLASS_EXPR
            | NON_NULL_EXPR
            | META_PROPERTY
            | IMPORT_CALL
            | INSTANTIATION_EXPR
            | JSX_ELEMENT
            | JSX_SELF_CLOSING_ELEMENT
            | JSX_FRAGMENT
    )
}

fn conditional_rest(p: &mut P<'_, '_>, test: Done, return_type: bool) -> Done {
    if !p.at(QUESTION) {
        return test;
    }
    let m = test.precede(p);
    p.bump();
    let context = p.context.with(Context::NO_IN, false).with(Context::DECORATOR, false);
    p.with_context(context, |p| assign_with(p, false));
    if p.expect(COLON) {
        assign_with(p, return_type);
    }
    m.complete(p, CONDITIONAL_EXPR)
}

fn at_yield_expression(p: &mut P<'_, '_>) -> bool {
    p.at(YIELD_KW) && (p.has(Context::YIELD) || next_is_word_or_literal_on_same_line(p))
}

/// `yield` and `await` outside generators and async functions are still read as operators
/// when a word or literal follows on the same line, as the TypeScript compiler does; the
/// misuse is reported later.
pub(super) fn next_is_word_or_literal_on_same_line(p: &mut P<'_, '_>) -> bool {
    !p.newline_before(1) && (p.nth_at_set(1, KEYWORDS.union(TokenSet::new(&[IDENT, NUMBER, BIGINT, STRING]))))
}

fn yield_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    if !p.newline_before(0) && (p.at(STAR) || at_expression_start(p)) {
        p.eat(STAR);
        assign(p);
    }
    m.complete(p, YIELD_EXPR)
}

/// An arrow function with parameters in parentheses, after `paren_arrow_ahead` said so.
fn paren_arrow(p: &mut P<'_, '_>, return_type: bool) -> Done {
    let m = p.start();
    let is_async = p.eat(ASYNC_KW);
    let context = p.context.with(Context::AWAIT, is_async).with(Context::YIELD, false);
    p.with_context(context, |p| {
        types::type_params_opt(p);
        decls::param_list(p);
        if p.at(COLON) {
            let context = p.context.with(Context::NO_BARE_ARROW, true);
            p.with_context(context, types::return_type);
        }
    });
    arrow_rest(p, m, is_async, return_type)
}

/// The arrow and body of an arrow function whose parameters are parsed.
fn arrow_rest(p: &mut P<'_, '_>, m: super::Marker, is_async: bool, return_type: bool) -> Done {
    let has_arrow = p.expect(ARROW);
    if has_arrow || p.at(L_BRACE) {
        let context = p.context.with(Context::AWAIT, is_async);
        p.with_context(context, |p| {
            if p.at(L_BRACE) {
                let context = p.context.with(Context::YIELD, false).with(Context::DECORATOR, false);
                p.with_context(context, stmts::function_body);
            } else if !p.at(SEMICOLON)
                && !p.at(FUNCTION_KW)
                && !p.at(CLASS_KW)
                && stmts::at_statement_start(p)
                && !at_expression_statement_start(p)
            {
                // A statement where an expression should be: most likely a missing `{`.
                p.error("`{` expected");
                stmts::function_body(p);
            } else {
                assign_with(p, return_type);
            }
        });
    }
    m.complete(p, ARROW_FUNCTION)
}

/// Binary operators of more than `min` precedence, with `as` and `satisfies` followed by
/// types. `**` is right-associative, all others left-associative.
fn binary(p: &mut P<'_, '_>, min: u8) -> Option<Done> {
    let mut lhs = unary(p)?;
    loop {
        let kind = p.current();
        if kind == REGEX {
            p.relex(Reading::Divide);
        }
        if p.at_jsx_start() {
            p.relex(Reading::Angle);
        }
        let Some(op) = operator(p).filter(|op| !op.assigns) else { break };
        let takes = if kind == STAR2 { op.precedence >= min } else { op.precedence > min };
        if !takes || op.precedence == 0 {
            break;
        }
        if kind == AS_KW || kind == SATISFIES_KW {
            // `x\nas (T)` is two statements: a line break ends the expression first.
            if p.newline_before(0) {
                break;
            }
            let kind = if kind == AS_KW { AS_EXPR } else { SATISFIES_EXPR };
            let m = lhs.precede(p);
            p.bump();
            types::type_(p);
            lhs = m.complete(p, kind);
            continue;
        }
        let m = lhs.precede(p);
        for _ in 0..op.tokens {
            p.bump();
        }
        if p.enter() {
            binary(p, op.precedence);
            p.leave();
        }
        lhs = m.complete(p, BINARY_EXPR);
    }
    Some(lhs)
}

/// A unary expression. An exponentiation cannot have a unary expression on its left.
fn unary(p: &mut P<'_, '_>) -> Option<Done> {
    if let Some(kind) = plain_operand(p) {
        return Some(p.bump_node(kind));
    }
    let operator = p.current();
    let simple = matches!(operator, PLUS | MINUS | TILDE | BANG | DELETE_KW | TYPEOF_KW | VOID_KW | AWAIT_KW)
        || operator == LT && !p.dialect.jsx;
    let done = simple_unary(p)?;
    if simple && p.at(STAR2) && matches!(done.kind(), PREFIX_EXPR | AWAIT_EXPR | TYPE_ASSERTION) {
        p.error("a unary expression is not allowed on the left of `**`; consider parentheses");
    }
    Some(done)
}

/// The kind of node of the current token if it is an operand by itself, an identifier, a
/// literal or `this`, and the next token neither continues it, as `.`, `(` or `++` would,
/// nor could: the commonest operands, which then skip the levels of the grammar between
/// here and [`primary`], with the same result.
fn plain_operand(p: &mut P<'_, '_>) -> Option<SyntaxKind> {
    /// Tokens after which nothing in [`update`] and below adds to an operand.
    const ENDS_OPERAND: TokenSet = TokenSet::new(&[
        COMMA,
        R_PAREN,
        R_BRACK,
        R_BRACE,
        SEMICOLON,
        COLON,
        QUESTION,
        EQ,
        EQ2,
        EQ3,
        NEQ,
        NEQ2,
        PLUS,
        MINUS,
        STAR,
        SLASH,
        PERCENT,
        STAR2,
        GT,
        AMP,
        PIPE,
        CARET,
        AMP2,
        PIPE2,
        QUESTION2,
        PLUS_EQ,
        MINUS_EQ,
        STAR_EQ,
        IN_KW,
        INSTANCEOF_KW,
        AS_KW,
        SATISFIES_KW,
    ]);
    let kind = match p.current() {
        IDENT => NAME_REF,
        NUMBER | BIGINT | STRING | TRUE_KW | FALSE_KW | NULL_KW => LITERAL,
        THIS_KW => THIS_EXPR,
        _ => return None,
    };
    p.nth_at_set(1, ENDS_OPERAND).then_some(kind)
}

fn simple_unary(p: &mut P<'_, '_>) -> Option<Done> {
    match p.current() {
        PLUS | MINUS | TILDE | BANG | DELETE_KW | TYPEOF_KW | VOID_KW => {
            if !p.enter() {
                return None;
            }
            let m = p.start();
            p.bump();
            simple_unary(p);
            p.leave();
            Some(m.complete(p, PREFIX_EXPR))
        }
        LT if !p.dialect.jsx => type_assertion(p),
        AWAIT_KW if p.has(Context::AWAIT) || next_is_word_or_literal_on_same_line(p) => {
            if !p.enter() {
                return None;
            }
            let m = p.start();
            p.bump();
            simple_unary(p);
            p.leave();
            Some(m.complete(p, AWAIT_EXPR))
        }
        _ => update(p),
    }
}

/// `<T>expr`, in TypeScript files without JSX.
fn type_assertion(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let m = p.start();
    if p.nth_at(1, LT) && p.joined(1) {
        // `<<` is an operator, even where an operand is expected.
        p.error("expression expected");
    }
    p.bump();
    types::type_(p);
    p.expect(GT);
    simple_unary(p);
    p.leave();
    Some(m.complete(p, TYPE_ASSERTION))
}

fn update(p: &mut P<'_, '_>) -> Option<Done> {
    if p.at(PLUS2) || p.at(MINUS2) {
        if !p.enter() {
            return None;
        }
        let m = p.start();
        p.bump();
        lhs(p);
        p.leave();
        return Some(m.complete(p, PREFIX_EXPR));
    }
    if p.dialect.jsx && p.at(LT) && (p.nth_at(1, GT) || p.nth_at_set(1, NAME_TOKENS.union(RESERVED_WORDS))) {
        if !p.at_jsx_start() {
            p.relex(Reading::Jsx);
            return None;
        }
        return jsx::element(p);
    }
    let expression = lhs(p)?;
    if (p.at(PLUS2) || p.at(MINUS2)) && !p.newline_before(0) {
        let m = expression.precede(p);
        p.bump();
        return Some(m.complete(p, POSTFIX_EXPR));
    }
    Some(expression)
}

/// A left-hand-side expression: member accesses and calls on a primary expression, or on
/// `super` or `import`.
pub(super) fn lhs(p: &mut P<'_, '_>) -> Option<Done> {
    let expression = match p.current() {
        IMPORT_KW if p.nth_at(1, L_PAREN) || p.nth_at(1, LT) => {
            let m = p.start();
            p.bump();
            // Type arguments are not valid here; they are parsed as for any callee, and
            // reported later.
            let type_args = p.at(LT) && lookahead::at_type_args_in_expression(p);
            if type_args {
                types::type_args(p);
            }
            if p.at(L_PAREN) || !type_args {
                arguments(p);
            }
            m.complete(p, IMPORT_CALL)
        }
        IMPORT_KW if p.nth_at(1, DOT) => {
            let m = p.start();
            p.bump();
            p.bump();
            member_name(p, false);
            m.complete(p, META_PROPERTY)
        }
        SUPER_KW => super_expr(p),
        _ => primary(p)?,
    };
    Some(call_rest(p, expression))
}

fn super_expr(p: &mut P<'_, '_>) -> Done {
    let mut done = p.bump_node(SUPER_EXPR);
    if p.at(LT) && lookahead::at_type_args_in_expression(p) {
        p.error("`super` may not use type arguments");
        let m = done.precede(p);
        types::type_args(p);
        done = m.complete(p, INSTANTIATION_EXPR);
    }
    if p.at(L_PAREN) || p.at(DOT) || p.at(L_BRACK) {
        return done;
    }
    p.error("`super` must be followed by an argument list or member access");
    if p.at(QUESTION_DOT) {
        let m = done.precede(p);
        p.bump();
        member_name(p, false);
        return m.complete(p, MEMBER_EXPR);
    }
    done
}

/// Member accesses, element accesses, tagged templates, non-null assertions and type
/// arguments after `expression`. `chain` is set once an optional chain has begun.
fn member_rest(p: &mut P<'_, '_>, mut expression: Done, optional_chain: bool, chain: &mut bool) -> Done {
    loop {
        let kind = p.current();
        let question_dot = optional_chain && kind == QUESTION_DOT && {
            let next = p.nth(1);
            p.nth_at_set(1, NAME_TOKENS.union(RESERVED_WORDS))
                || matches!(next, L_BRACK | PRIVATE_NAME | NO_SUBST_TEMPLATE | TEMPLATE_HEAD)
        };
        if question_dot || kind == DOT {
            *chain |= question_dot;
            let m = expression.precede(p);
            p.bump();
            if !question_dot || !(p.at(L_BRACK) || p.at(NO_SUBST_TEMPLATE) || p.at(TEMPLATE_HEAD)) {
                if expression.kind() == INSTANTIATION_EXPR {
                    p.error("an instantiation expression cannot be followed by a property access");
                }
                member_name(p, *chain);
                expression = m.complete(p, MEMBER_EXPR);
                continue;
            }
            if p.at(L_BRACK) {
                element_access(p);
                expression = m.complete(p, INDEX_EXPR);
            } else {
                // Not valid in an optional chain; reported later.
                template(p, true);
                expression = m.complete(p, TAGGED_TEMPLATE_EXPR);
            }
            continue;
        }
        expression = match kind {
            L_BRACK if !p.has(Context::DECORATOR) => {
                let m = expression.precede(p);
                element_access(p);
                m.complete(p, INDEX_EXPR)
            }
            NO_SUBST_TEMPLATE | TEMPLATE_HEAD => {
                let m = expression.precede(p);
                if expression.kind() == INSTANTIATION_EXPR {
                    expression.dissolve(p);
                }
                template(p, true);
                m.complete(p, TAGGED_TEMPLATE_EXPR)
            }
            BANG if !p.newline_before(0) => {
                let m = expression.precede(p);
                p.bump();
                m.complete(p, NON_NULL_EXPR)
            }
            LT if lookahead::at_type_args_in_expression(p) => {
                let m = expression.precede(p);
                types::type_args(p);
                m.complete(p, INSTANTIATION_EXPR)
            }
            _ => return expression,
        };
    }
}

/// The name after `.` or `?.`: any identifier or keyword, or a private name, except in an
/// optional chain.
fn member_name(p: &mut P<'_, '_>, chain: bool) {
    // `a.\nb c` is `a.` with a missing name followed by `b c`, not `a.b` and `c`.
    if p.newline_before(0)
        && p.at_identifier_or_keyword()
        && p.nth_at_set(1, NAME_TOKENS.union(RESERVED_WORDS))
        && !p.newline_before(1)
    {
        p.error("identifier expected");
        return;
    }
    if p.at(PRIVATE_NAME) && chain {
        p.error("an optional chain cannot contain private names");
    }
    if p.at_identifier_or_keyword() || p.at(PRIVATE_NAME) {
        p.bump();
    } else {
        p.error("identifier expected");
    }
}

fn element_access(p: &mut P<'_, '_>) {
    p.bump();
    if p.at(R_BRACK) {
        p.error("an element access expression should take an argument");
    } else {
        expr_allow_in(p);
    }
    p.expect(R_BRACK);
}

/// Calls after `expression`, with member accesses between them.
fn call_rest(p: &mut P<'_, '_>, mut expression: Done) -> Done {
    let mut chain = false;
    loop {
        expression = member_rest(p, expression, true, &mut chain);
        let question_dot = p.at(QUESTION_DOT);
        if question_dot {
            chain = true;
            let m = expression.precede(p);
            p.bump();
            let has_type_args = p.at(LT) && lookahead::at_type_args_in_expression(p);
            if has_type_args {
                types::type_args(p);
            }
            if p.at(NO_SUBST_TEMPLATE) || p.at(TEMPLATE_HEAD) {
                template(p, true);
                expression = m.complete(p, TAGGED_TEMPLATE_EXPR);
                continue;
            }
            if has_type_args || p.at(L_PAREN) {
                arguments(p);
                expression = m.complete(p, CALL_EXPR);
                continue;
            }
            p.error("identifier expected");
            expression = m.complete(p, MEMBER_EXPR);
            break;
        }
        if p.at(L_PAREN) {
            let m = expression.precede(p);
            if expression.kind() == INSTANTIATION_EXPR {
                expression.dissolve(p);
            }
            arguments(p);
            expression = m.complete(p, CALL_EXPR);
            continue;
        }
        break;
    }
    expression
}

pub(super) fn arguments(p: &mut P<'_, '_>) {
    let m = p.start();
    let context = p.context.with(Context::NO_IN, false).with(Context::DECORATOR, false);
    p.with_context(context, |p| {
        p.comma_list(L_PAREN, R_PAREN, |p| {
            if p.at(DOT3) {
                spread(p);
                true
            } else {
                assign(p).is_some()
            }
        });
    });
    m.complete(p, ARG_LIST);
}

fn spread(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    assign(p);
    m.complete(p, SPREAD_ELEMENT)
}

/// A primary expression, without the member accesses and calls after it.
fn primary(p: &mut P<'_, '_>) -> Option<Done> {
    Some(match p.current() {
        NUMBER | BIGINT | STRING | REGEX | TRUE_KW | FALSE_KW | NULL_KW => p.bump_node(LITERAL),
        THIS_KW => p.bump_node(THIS_EXPR),
        SUPER_KW => p.bump_node(SUPER_EXPR),
        NO_SUBST_TEMPLATE | TEMPLATE_HEAD => template(p, false),
        L_PAREN => paren(p)?,
        L_BRACK => array(p)?,
        L_BRACE => object(p)?,
        ASYNC_KW if p.nth_at(1, FUNCTION_KW) && !p.newline_before(1) => function_expr(p),
        FUNCTION_KW => function_expr(p),
        CLASS_KW => {
            let m = p.start();
            classes::class(p, m, CLASS_EXPR)
        }
        AT => decorated(p),
        NEW_KW => new_expr(p)?,
        PRIVATE_NAME => p.bump_node(NAME_REF),
        SLASH | SLASH_EQ => {
            p.relex(Reading::Regex);
            return None;
        }
        // An invalid character, reported by the lexer, stands in for an operand.
        SyntaxKind::UNKNOWN => p.bump_node(SyntaxKind::ERROR),
        _ if p.at_identifier() => p.bump_node(NAME_REF),
        _ => {
            p.error_identifier_or_expression();
            return None;
        }
    })
}

impl P<'_, '_> {
    fn error_identifier_or_expression(&mut self) {
        if self.at_set(RESERVED_WORDS) {
            self.error("expression expected; this is a reserved word");
        } else {
            self.error("expression expected");
        }
    }
}

fn paren(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let m = p.start();
    p.bump();
    expr_allow_in(p);
    // A Flow type cast, `(x: T)`.
    if p.dialect.flow {
        types::type_annotation_opt(p);
    }
    p.expect(R_PAREN);
    p.leave();
    Some(m.complete(p, PAREN_EXPR))
}

fn array(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let m = p.start();
    let context = p.context.with(Context::NO_IN, false).with(Context::DECORATOR, false);
    p.with_context(context, |p| {
        p.bump();
        while !p.at(R_BRACK) && !p.at_eof() && !p.at_item_start() {
            if p.eat(COMMA) {
                continue;
            }
            let before = p.pos();
            if p.at(DOT3) {
                spread(p);
            } else {
                assign(p);
            }
            if p.eat(COMMA) {
                continue;
            }
            if p.at(R_BRACK) || p.at_list_stop() {
                break;
            }
            if p.pos() != before {
                p.error("`,` expected");
            }
            p.error_and_skip("unexpected token", TokenSet::EMPTY);
        }
        p.expect(R_BRACK);
    });
    p.leave();
    Some(m.complete(p, ARRAY_EXPR))
}

fn object(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let m = p.start();
    let context = p.context.with(Context::NO_IN, false).with(Context::DECORATOR, false);
    p.with_context(context, |p| p.comma_list(L_BRACE, R_BRACE, object_member));
    p.leave();
    Some(m.complete(p, OBJECT_EXPR))
}

fn object_member(p: &mut P<'_, '_>) -> bool {
    if p.at(DOT3) {
        spread(p);
        return true;
    }
    let m = p.start();
    let modifiers = decls::modifiers(p, decls::Modifiers::OBJECT_MEMBER);
    if let Some(kind) = classes::at_accessor(p) {
        classes::accessor(p, m, kind, false);
        return true;
    }
    let star = p.eat(STAR);
    let shorthand = p.at_identifier();
    let before = p.pos();
    if !decls::property_name(p) && !star && !modifiers.any() {
        m.abandon(p);
        return p.pos() != before;
    }
    p.eat(QUESTION);
    p.eat(BANG);
    if star || p.at(L_PAREN) || p.at(LT) {
        classes::method_rest(p, m, star, modifiers.is_async());
        return true;
    }
    if shorthand && !p.at(COLON) {
        if p.eat(EQ) {
            assign_allow_in(p);
        }
        m.complete(p, SHORTHAND_PROPERTY);
    } else {
        p.expect(COLON);
        assign_allow_in(p);
        m.complete(p, PROPERTY);
    }
    true
}

/// `@decorator class {}` as an expression.
fn decorated(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    decls::modifiers(p, decls::Modifiers::DECLARATION);
    if p.at(CLASS_KW) {
        return classes::class(p, m, CLASS_EXPR);
    }
    p.error("expression expected");
    m.complete(p, SyntaxKind::ERROR)
}

fn function_expr(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    let is_async = p.eat(ASYNC_KW);
    let context = p.context.with(Context::DECORATOR, false);
    p.with_context(context, |p| {
        p.bump();
        let generator = p.eat(STAR);
        let inner = p.context.with(Context::YIELD, generator).with(Context::AWAIT, is_async);
        p.with_context(inner, |p| {
            if p.nth_is_binding_identifier(0) {
                p.bump_node(NAME);
            }
        });
        decls::signature_and_body(p, generator, is_async, true);
    });
    m.complete(p, FUNCTION_EXPR)
}

fn new_expr(p: &mut P<'_, '_>) -> Option<Done> {
    let m = p.start();
    p.bump();
    if p.eat(DOT) {
        member_name(p, false);
        return Some(m.complete(p, META_PROPERTY));
    }
    if !p.enter() {
        m.abandon(p);
        return None;
    }
    let callee = primary(p);
    p.leave();
    if let Some(callee) = callee {
        let callee = member_rest(p, callee, false, &mut false);
        if callee.kind() == INSTANTIATION_EXPR {
            callee.dissolve(p);
        }
    }
    if p.at(QUESTION_DOT) {
        p.error("invalid optional chain from new expression; did you mean to call it?");
    }
    if p.at(L_PAREN) {
        arguments(p);
    }
    Some(m.complete(p, NEW_EXPR))
}

/// A template literal. Escape sequences that are invalid in strings are allowed only in
/// tagged templates.
pub(super) fn template(p: &mut P<'_, '_>, tagged: bool) -> Done {
    let m = p.start();
    let check = |p: &mut P<'_, '_>| {
        if !tagged && p.flags(0) & BAD_ESCAPE != 0 {
            p.error("invalid escape sequence in template literal");
        }
    };
    check(p);
    if p.eat(NO_SUBST_TEMPLATE) {
        return m.complete(p, TEMPLATE_EXPR);
    }
    p.bump();
    if p.enter() {
        loop {
            expr_allow_in(p);
            check(p);
            if p.eat(TEMPLATE_MIDDLE) {
                continue;
            }
            p.expect(TEMPLATE_TAIL);
            break;
        }
        p.leave();
    }
    m.complete(p, TEMPLATE_EXPR)
}

/// Whether the current token can start an expression, as the TypeScript compiler judges
/// it, including binary operators for better recovery.
pub(super) fn at_expression_start(p: &mut P<'_, '_>) -> bool {
    at_lhs_start(p)
        || matches!(
            p.current(),
            PLUS | MINUS
                | TILDE
                | BANG
                | DELETE_KW
                | TYPEOF_KW
                | VOID_KW
                | PLUS2
                | MINUS2
                | LT
                | AWAIT_KW
                | YIELD_KW
                | PRIVATE_NAME
                | AT
        )
        || at_binary_operator(p)
}

pub(super) fn at_lhs_start(p: &mut P<'_, '_>) -> bool {
    match p.current() {
        THIS_KW | SUPER_KW | NULL_KW | TRUE_KW | FALSE_KW | NUMBER | BIGINT | STRING | REGEX
        | NO_SUBST_TEMPLATE | TEMPLATE_HEAD | L_PAREN | L_BRACK | L_BRACE | FUNCTION_KW | CLASS_KW
        | NEW_KW | SLASH | SLASH_EQ => true,
        IMPORT_KW => matches!(p.nth(1), L_PAREN | LT | DOT),
        _ => p.at_identifier(),
    }
}

/// Whether the current token starts an expression statement rather than another kind of
/// statement.
pub(super) fn at_expression_statement_start(p: &mut P<'_, '_>) -> bool {
    !matches!(p.current(), L_BRACE | FUNCTION_KW | CLASS_KW | AT) && at_expression_start(p)
}
