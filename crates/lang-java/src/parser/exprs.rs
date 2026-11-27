//! Expressions, from assignments down to primary expressions, and patterns.

use tx0_syntax::TokenSet;

use super::lookahead::{self, Parens};
use super::{Done, Marker, P, decls, stmts, types};
use crate::kind::*;

/// Binding power of binary operators.
mod precedence {
    pub(super) const LOWEST: u8 = 0;
    pub(super) const OR: u8 = 1;
    pub(super) const AND: u8 = 2;
    pub(super) const BIT_OR: u8 = 3;
    pub(super) const BIT_XOR: u8 = 4;
    pub(super) const BIT_AND: u8 = 5;
    pub(super) const EQUALITY: u8 = 6;
    pub(super) const RELATIONAL: u8 = 7;
    pub(super) const SHIFT: u8 = 8;
    pub(super) const ADDITIVE: u8 = 9;
    pub(super) const MULTIPLICATIVE: u8 = 10;
}

/// A binary or assignment operator at the current position: its binding power (zero for
/// assignments) and the number of tokens it spans.
#[derive(Clone, Copy)]
struct Operator {
    precedence: u8,
    tokens: usize,
}

impl Operator {
    fn assigns(self) -> bool {
        self.precedence == 0
    }
}

/// The operator starting at the current token, composing `>` and `=` that touch into
/// shifts, comparisons and compound assignments.
fn operator(p: &P<'_, '_>) -> Option<Operator> {
    use precedence::*;
    let binary = |precedence, tokens| Some(Operator { precedence, tokens });
    let assign = |tokens| Some(Operator { precedence: 0, tokens });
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
        PIPE2 => binary(OR, 1),
        AMP2 => binary(AND, 1),
        PIPE => binary(BIT_OR, 1),
        CARET => binary(BIT_XOR, 1),
        AMP => binary(BIT_AND, 1),
        EQ2 | NEQ => binary(EQUALITY, 1),
        LT | LT_EQ | INSTANCEOF_KW => binary(RELATIONAL, 1),
        LT2 => binary(SHIFT, 1),
        PLUS | MINUS => binary(ADDITIVE, 1),
        STAR | SLASH | PERCENT => binary(MULTIPLICATIVE, 1),
        EQ | PLUS_EQ | MINUS_EQ | STAR_EQ | SLASH_EQ | PERCENT_EQ | AMP_EQ | PIPE_EQ | CARET_EQ | LT2_EQ => {
            assign(1)
        }
        _ => None,
    }
}

/// Tokens that can start an expression.
const EXPRESSION_START: TokenSet =
    LITERALS.union(NAME_TOKENS).union(PRIMITIVE_TYPES).union(TokenSet::new(&[
        UNDERSCORE, THIS_KW, SUPER_KW, NEW_KW, SWITCH_KW, L_PAREN, BANG, TILDE, PLUS, MINUS, PLUS2, MINUS2,
        LT, AT,
    ]));

pub(super) fn at_expression_start(p: &P<'_, '_>) -> bool {
    p.at_set(EXPRESSION_START)
}

/// An expression: an assignment, a lambda, or anything below.
pub(super) fn expr(p: &mut P<'_, '_>) -> Option<Done> {
    let saved = p.no_lambda;
    p.no_lambda = false;
    let result = assignment(p);
    p.no_lambda = saved;
    result
}

/// An expression in which `a -> b` is not a lambda, as in `case` labels and guards, where
/// `->` ends the label.
pub(super) fn expr_no_lambda(p: &mut P<'_, '_>) -> Option<Done> {
    let saved = p.no_lambda;
    p.no_lambda = true;
    let result = assignment(p);
    p.no_lambda = saved;
    result
}

/// A conditional expression, without assignment, as for the values of annotations.
pub(super) fn conditional_expr(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let result = conditional(p);
    p.leave();
    result
}

fn assignment(p: &mut P<'_, '_>) -> Option<Done> {
    if !at_expression_start(p) {
        p.error("expression expected");
        return None;
    }
    if !p.enter() {
        return None;
    }
    let result = assignment_inner(p);
    p.leave();
    result
}

fn assignment_inner(p: &mut P<'_, '_>) -> Option<Done> {
    let lhs = conditional(p)?;
    if let Some(op) = operator(p).filter(|op| op.assigns()) {
        let m = lhs.precede(p);
        p.bump_n(op.tokens);
        assignment(p);
        return Some(m.complete(p, ASSIGN_EXPR));
    }
    Some(lhs)
}

fn conditional(p: &mut P<'_, '_>) -> Option<Done> {
    let test = binary(p, precedence::LOWEST)?;
    if !p.at(QUESTION) {
        return Some(test);
    }
    let m = test.precede(p);
    p.bump();
    let saved = p.no_lambda;
    p.no_lambda = false;
    assignment(p);
    p.no_lambda = saved;
    if p.expect(COLON) {
        // The last operand is a conditional expression or a lambda.
        if p.enter() {
            conditional(p);
            p.leave();
        }
    }
    Some(m.complete(p, CONDITIONAL_EXPR))
}

/// Binary expressions by precedence climbing: operators that bind tighter than
/// `min_precedence` are taken here, looser ones are left to the caller.
fn binary(p: &mut P<'_, '_>, min_precedence: u8) -> Option<Done> {
    let mut lhs = unary(p)?;
    while let Some(op) = operator(p) {
        if op.assigns() || op.precedence <= min_precedence {
            break;
        }
        let m = lhs.precede(p);
        if p.at(INSTANCEOF_KW) {
            p.bump();
            instanceof_target(p);
            lhs = m.complete(p, INSTANCEOF_EXPR);
            continue;
        }
        p.bump_n(op.tokens);
        binary(p, op.precedence);
        lhs = m.complete(p, BINARY_EXPR);
    }
    Some(lhs)
}

/// What follows `instanceof`: a type, or a type or record pattern.
fn instanceof_target(p: &mut P<'_, '_>) {
    // Annotations before a type that is not a pattern annotate the type.
    let after_annotations = lookahead::skip_annotations(p, p.pos());
    let pattern = p.kind_at(after_annotations) == FINAL_KW
        || lookahead::scan_type(p, p.pos()).is_some_and(|scan| {
            matches!(p.kind_at(scan.end), L_PAREN | UNDERSCORE) || NAME_TOKENS.contains(p.kind_at(scan.end))
        });
    if !pattern {
        types::ty(p);
        return;
    }
    let m = p.start();
    let modifiers = decls::modifiers(p, decls::Place::Param);
    if types::ty(p).is_none() {
        m.complete(p, TYPE_PATTERN);
        return;
    }
    if p.at(L_PAREN) {
        if modifiers.any {
            p.error("modifiers and annotations are not allowed on record patterns");
        }
        record_pattern_rest(p, m);
    } else if p.at_set(NAME_TOKENS) || p.at(UNDERSCORE) {
        decls::variable_name(p);
        m.complete(p, TYPE_PATTERN);
    } else {
        p.error("a name is expected after the type of a pattern");
        m.complete(p, TYPE_PATTERN);
    }
}

/// A pattern: a type pattern, a record pattern, or in a record pattern also `_`.
pub(super) fn pattern(p: &mut P<'_, '_>, nested: bool) {
    if !p.enter() {
        return;
    }
    if p.at(UNDERSCORE)
        && !p.nth_at_set(1, NAME_TOKENS.union(TokenSet::new(&[DOT, LT, L_BRACK, L_PAREN, UNDERSCORE])))
    {
        p.bump_node(UNNAMED_PATTERN);
        p.leave();
        return;
    }
    let m = p.start();
    let modifiers = decls::modifiers(p, decls::Place::Param);
    if types::type_with(p, nested).is_none() {
        m.complete(p, TYPE_PATTERN);
        p.leave();
        return;
    }
    if p.at(L_PAREN) {
        if modifiers.any {
            p.error("modifiers and annotations are not allowed on record patterns");
        }
        record_pattern_rest(p, m);
    } else {
        decls::variable_name(p);
        m.complete(p, TYPE_PATTERN);
    }
    p.leave();
}

fn record_pattern_rest(p: &mut P<'_, '_>, m: Marker) {
    p.comma_list(L_PAREN, R_PAREN, |p| {
        pattern(p, true);
        true
    });
    m.complete(p, RECORD_PATTERN);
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
    match p.current() {
        PLUS2 | MINUS2 | PLUS | MINUS | BANG | TILDE => {
            let m = p.start();
            let negated_literal = p.at(MINUS) && p.nth_at(1, INT_LITERAL);
            p.bump();
            if negated_literal {
                check_literal(p, true);
                let literal = p.bump_node(LITERAL);
                postfix(p, literal);
            } else {
                unary(p);
            }
            Some(m.complete(p, PREFIX_EXPR))
        }
        L_PAREN => Some(paren_cast_or_lambda(p)),
        _ => {
            let primary = primary(p)?;
            Some(postfix(p, primary))
        }
    }
}

fn postfix(p: &mut P<'_, '_>, mut lhs: Done) -> Done {
    lhs = selectors(p, lhs);
    while p.at(PLUS2) || p.at(MINUS2) {
        let m = lhs.precede(p);
        p.bump();
        lhs = m.complete(p, POSTFIX_EXPR);
    }
    lhs
}

fn paren_cast_or_lambda(p: &mut P<'_, '_>) -> Done {
    match lookahead::parens(p, !p.no_lambda) {
        Parens::Cast => {
            let m = p.start();
            p.bump();
            let ty = p.start();
            types::ty(p);
            if p.at(AMP) {
                while p.eat(AMP) {
                    types::ty(p);
                }
                ty.complete(p, INTERSECTION_TYPE);
            } else {
                ty.abandon(p);
            }
            p.expect(R_PAREN);
            unary(p);
            m.complete(p, CAST_EXPR)
        }
        Parens::ExplicitLambda | Parens::ImplicitLambda => {
            let m = p.start();
            lambda_params(p);
            lambda_rest(p, m)
        }
        Parens::Expression => {
            let m = p.start();
            p.bump();
            expr(p);
            p.expect(R_PAREN);
            let paren = m.complete(p, PAREN_EXPR);
            postfix(p, paren)
        }
    }
}

/// Lambda parameters in parentheses: declared with types, or names alone.
fn lambda_params(p: &mut P<'_, '_>) {
    /// How a lambda parameter is declared; all parameters of a lambda must agree.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Declared {
        Implicit,
        Var,
        Explicit,
    }
    let m = p.start();
    let mut first: Option<Declared> = None;
    let mut mixed = false;
    p.comma_list(L_PAREN, R_PAREN, |p| {
        let param = p.start();
        let name_alone = matches!(p.nth(1), COMMA | R_PAREN)
            || p.nth_at(1, L_BRACK) && p.nth_at(2, R_BRACK) && matches!(p.nth(3), COMMA | R_PAREN);
        let declared = if (p.at_set(NAME_TOKENS) || p.at(UNDERSCORE)) && name_alone {
            decls::variable_name(p);
            if types::at_dims(p) {
                p.error("brackets are not allowed on a lambda parameter without a type");
                types::dims(p);
            }
            Declared::Implicit
        } else {
            decls::modifiers(p, decls::Place::Param);
            let Some(parsed) = types::type_with(p, true) else {
                param.complete(p, PARAM);
                return false;
            };
            if lookahead_varargs(p) {
                decls::annotations(p);
                p.bump();
            }
            decls::variable_name(p);
            if types::at_dims(p) {
                if parsed.var {
                    p.error("`var` is not allowed as the element type of an array");
                }
                types::dims(p);
            }
            if parsed.var { Declared::Var } else { Declared::Explicit }
        };
        match first {
            None => first = Some(declared),
            Some(first) if first != declared && !mixed => {
                p.error("invalid lambda parameters: implicit, `var` and explicit types cannot be mixed");
                mixed = true;
            }
            Some(_) => {}
        }
        param.complete(p, PARAM);
        true
    });
    m.complete(p, PARAM_LIST);
}

fn lookahead_varargs(p: &P<'_, '_>) -> bool {
    p.kind_at(lookahead::skip_annotations(p, p.pos())) == DOT3
}

/// The arrow and body of a lambda whose parameters are parsed.
fn lambda_rest(p: &mut P<'_, '_>, m: Marker) -> Done {
    p.expect(ARROW);
    if p.at(L_BRACE) {
        stmts::block(p);
    } else {
        expr(p);
    }
    m.complete(p, LAMBDA_EXPR)
}

fn primary(p: &mut P<'_, '_>) -> Option<Done> {
    let kind = p.current();
    Some(match kind {
        _ if LITERALS.contains(kind) => {
            check_literal(p, false);
            p.bump_node(LITERAL)
        }
        THIS_KW => {
            if p.nth_at(1, L_PAREN) {
                let m = p.start();
                p.bump();
                arg_list(p);
                m.complete(p, METHOD_CALL)
            } else {
                p.bump_node(THIS_EXPR)
            }
        }
        SUPER_KW => super_rest(p, None),
        NEW_KW => creator(p, None),
        SWITCH_KW => {
            let m = p.start();
            p.bump();
            if p.expect(L_PAREN) {
                expr(p);
                p.expect(R_PAREN);
            }
            stmts::switch_block(p, true);
            m.complete(p, SWITCH_EXPR)
        }
        LT => {
            // Type arguments for a constructor call: `<T>this(...)` or `<T>super(...)`.
            let m = p.start();
            types::type_args(p);
            if p.at(THIS_KW) || p.at(SUPER_KW) {
                p.bump();
                if p.at(L_PAREN) {
                    arg_list(p);
                } else {
                    p.error("`(` expected");
                }
            } else {
                p.error("`this` or `super` expected");
            }
            m.complete(p, METHOD_CALL)
        }
        _ if PRIMITIVE_TYPES.contains(kind) => {
            let ty = p.start();
            p.bump();
            let ty = ty.complete(p, PRIMITIVE_TYPE);
            let ty = types::dims_opt(p, ty);
            if p.at(COLON2) {
                method_ref_rest(p, ty)
            } else if p.at(DOT) && p.nth_at(1, CLASS_KW) {
                let m = ty.precede(p);
                p.bump_n(2);
                m.complete(p, CLASS_LITERAL)
            } else {
                p.error("`.class` expected");
                ty
            }
        }
        AT => {
            // An annotated type before `::`, as in `@A Outer.Inner::new`.
            let ty = types::ty(p)?;
            if !p.at(COLON2) {
                p.error("`::` expected");
                return Some(ty);
            }
            method_ref_rest(p, ty)
        }
        UNDERSCORE if p.nth_at(1, ARROW) => lambda_one(p),
        UNDERSCORE => {
            p.error("`_` is a keyword and cannot be used as an expression");
            p.bump_node(NAME_REF)
        }
        _ if NAME_TOKENS.contains(kind) => name_primary(p)?,
        _ => {
            p.error("expression expected");
            return None;
        }
    })
}

/// A lambda with one parameter without parentheses: `x -> ...`.
fn lambda_one(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    let param = p.start();
    decls::name(p, true);
    param.complete(p, PARAM);
    lambda_rest(p, m)
}

/// A primary expression starting with a name.
fn name_primary(p: &mut P<'_, '_>) -> Option<Done> {
    if p.nth_at(1, ARROW) && !p.no_lambda {
        return Some(lambda_one(p));
    }
    if matches!(p.nth(1), DOT | L_BRACK | AT) && lookahead::type_before_member_ahead(p)
        || p.nth_at(1, LT) && lookahead::type_arguments_ahead(p, p.pos() + 1)
    {
        let ty = types::ty(p)?;
        if p.at(DOT) && p.nth_at(1, CLASS_KW) {
            let m = ty.precede(p);
            p.bump_n(2);
            return Some(m.complete(p, CLASS_LITERAL));
        }
        if !p.at(COLON2) {
            p.error("`::` expected");
            return Some(ty);
        }
        return Some(method_ref_rest(p, ty));
    }
    if p.nth_at(1, L_PAREN) {
        if p.at(YIELD_KW) {
            p.error("invalid use of the restricted identifier `yield`; qualify the method name");
        }
        let m = p.start();
        p.bump();
        arg_list(p);
        return Some(m.complete(p, METHOD_CALL));
    }
    Some(p.bump_node(NAME_REF))
}

/// `super` and what follows it, with the qualifier `m` precedes for `Outer.super`.
fn super_rest(p: &mut P<'_, '_>, qualifier: Option<Marker>) -> Done {
    if p.nth_at(1, L_PAREN) {
        let m = qualifier.unwrap_or_else(|| p.start());
        p.bump();
        arg_list(p);
        return m.complete(p, METHOD_CALL);
    }
    let m = qualifier.unwrap_or_else(|| p.start());
    p.bump();
    if !p.at(DOT) && !p.at(COLON2) {
        p.error("`.` expected");
    }
    m.complete(p, SUPER_EXPR)
}

/// Field accesses, method calls, array accesses, method references and the other
/// selectors after a primary expression.
fn selectors(p: &mut P<'_, '_>, mut lhs: Done) -> Done {
    // Whether everything so far is a qualified name, after which `.class` and `.this` are
    // allowed.
    let mut names = lhs.kind() == NAME_REF;
    loop {
        let was_names = names;
        names = false;
        match p.current() {
            DOT => {
                let m = lhs.precede(p);
                let next = p.nth(1);
                if next == NEW_KW {
                    p.bump();
                    lhs = creator(p, Some(m));
                    continue;
                }
                if next == SUPER_KW {
                    p.bump();
                    if !was_names && !p.nth_at(1, L_PAREN) {
                        p.error("identifier expected");
                    }
                    lhs = super_rest(p, Some(m));
                    continue;
                }
                p.bump();
                match p.current() {
                    THIS_KW | CLASS_KW => {
                        if !was_names {
                            p.error("identifier expected");
                        }
                        let kind = if p.at(THIS_KW) { THIS_EXPR } else { CLASS_LITERAL };
                        p.bump();
                        lhs = m.complete(p, kind);
                    }
                    LT => {
                        types::type_args(p);
                        if p.at(SUPER_KW) {
                            lhs = super_rest(p, Some(m));
                            continue;
                        }
                        decls::name_token(p);
                        if p.at(L_PAREN) {
                            arg_list(p);
                        } else {
                            p.error("`(` expected");
                        }
                        lhs = m.complete(p, METHOD_CALL);
                    }
                    _ => {
                        // Annotations here are type annotations in a qualified type name,
                        // which the compiler's parser accepts and later checks reject
                        // where no type is named.
                        decls::annotations(p);
                        decls::name_token(p);
                        if p.at(L_PAREN) {
                            arg_list(p);
                            lhs = m.complete(p, METHOD_CALL);
                        } else {
                            lhs = m.complete(p, FIELD_ACCESS);
                            names = was_names;
                        }
                    }
                }
            }
            L_BRACK => {
                let m = lhs.precede(p);
                p.bump();
                expr(p);
                p.expect(R_BRACK);
                lhs = m.complete(p, ARRAY_ACCESS);
            }
            COLON2 => lhs = method_ref_rest(p, lhs),
            _ => return lhs,
        }
    }
}

/// A method reference from `::`, after its qualifier.
fn method_ref_rest(p: &mut P<'_, '_>, qualifier: Done) -> Done {
    let m = qualifier.precede(p);
    p.bump();
    if p.at(LT) {
        types::type_args(p);
    }
    if !p.eat(NEW_KW) {
        decls::name_token(p);
    }
    m.complete(p, METHOD_REF)
}

/// An instance or array creation from `new`, or from `.` before `new` with the qualifier
/// `m` precedes.
fn creator(p: &mut P<'_, '_>, qualifier: Option<Marker>) -> Done {
    let inner = qualifier.is_some();
    let m = qualifier.unwrap_or_else(|| p.start());
    p.expect(NEW_KW);
    let type_args = p.at(LT);
    if type_args {
        types::type_args(p);
    }
    let ty = p.start();
    decls::annotations(p);
    let type_start = p.pos();
    let base = if p.at_set(PRIMITIVE_TYPES) && !inner {
        p.bump();
        ty.complete(p, PRIMITIVE_TYPE)
    } else if p.at_set(NAME_TOKENS) && inner {
        // The type created by `outer.new` is a simple name, which names a member of the
        // type of `outer`.
        p.bump();
        if p.at(LT) {
            types::type_args_with(p, true);
        }
        ty.complete(p, CLASS_TYPE)
    } else if p.at_set(NAME_TOKENS) {
        types::class_type_rest(p, ty, true)
    } else {
        p.error("type expected");
        ty.complete(p, CLASS_TYPE)
    };
    let bracket = p.kind_at(lookahead::skip_annotations(p, p.pos()));
    if bracket == L_BRACK && !inner {
        if type_args {
            p.error("cannot create an array with type arguments");
        } else if (type_start..p.pos()).any(|at| p.kind_at(at) == LT && p.kind_at(at + 1) == GT) {
            p.error("cannot create an array with `<>`");
        }
        if types::at_dims(p) {
            let array = base.precede(p);
            types::dims(p);
            array.complete(p, ARRAY_TYPE);
            if p.at(L_BRACE) {
                array_init(p);
            } else {
                p.error("array dimension missing");
            }
        } else {
            while p.kind_at(lookahead::skip_annotations(p, p.pos())) == L_BRACK && !types::at_dims(p) {
                let dim = p.start();
                decls::annotations(p);
                p.bump();
                expr(p);
                p.expect(R_BRACK);
                dim.complete(p, DIM_EXPR);
            }
            if types::at_dims(p) {
                types::dims(p);
            }
            if p.at(L_BRACE) {
                p.error("an array creation cannot have both dimensions and an initializer");
                array_init(p);
            }
        }
        return m.complete(p, NEW_ARRAY_EXPR);
    }
    if p.at(L_PAREN) {
        arg_list(p);
        if p.at(L_BRACE) {
            decls::class_body(p, &decls::Body::Class { name: b"" });
        }
    } else {
        p.error("`(` or `[` expected");
    }
    m.complete(p, NEW_EXPR)
}

/// Arguments in parentheses.
pub(super) fn arg_list(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(L_PAREN, R_PAREN, |p| expr(p).is_some());
    m.complete(p, ARG_LIST);
}

/// An array initializer in braces.
pub(super) fn array_init(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    p.bump();
    if !p.eat(COMMA) {
        while !p.at(R_BRACE) && !p.at_eof() {
            let before = p.pos();
            decls::variable_initializer(p);
            if p.pos() == before || !p.eat(COMMA) {
                break;
            }
        }
    }
    p.expect(R_BRACE);
    m.complete(p, ARRAY_INIT);
    p.leave();
}

/// Checks the range of a numeric literal at the current token, as the compiler's parser
/// does. With `negated`, the literal is the operand of a unary minus, where
/// `2147483648` and `9223372036854775808L` are allowed.
fn check_literal(p: &mut P<'_, '_>, negated: bool) {
    let kind = p.current();
    if kind != INT_LITERAL && kind != FLOAT_LITERAL {
        return;
    }
    let text = p.current_text();
    // Short literals are in range: integers of up to nine characters, and floating-point
    // numbers of fewer than 38 without an exponent. A literal written with unicode escapes
    // is left alone.
    let short = if kind == INT_LITERAL {
        text.len() <= 9
    } else {
        text.len() < 38 && !text.iter().any(|b| matches!(b, b'e' | b'E' | b'p' | b'P'))
    };
    if short || text.contains(&b'\\') {
        return;
    }
    let message =
        if kind == INT_LITERAL { int_literal_error(text, negated) } else { float_literal_error(text) };
    if let Some(message) = message {
        p.error(message);
    }
}

fn int_literal_error(text: &[u8], negated: bool) -> Option<&'static str> {
    let digits: Vec<u8> = text.iter().copied().filter(|&b| b != b'_').collect();
    let (body, long) = match digits.split_last() {
        Some((b'l' | b'L', body)) => (body, true),
        _ => (&digits[..], false),
    };
    let (radix, body) = match body {
        [b'0', b'x' | b'X', rest @ ..] => (16, rest),
        [b'0', b'b' | b'B', rest @ ..] => (2, rest),
        [b'0', rest @ ..] if !rest.is_empty() => (8, rest),
        _ => (10, body),
    };
    let limit = match (radix, long) {
        (10, false) => u128::from(i32::MAX.unsigned_abs()) + u128::from(negated),
        (10, true) => u128::from(i64::MAX.unsigned_abs()) + u128::from(negated),
        (_, false) => u128::from(u32::MAX),
        (_, true) => u128::from(u64::MAX),
    };
    let mut value: u128 = 0;
    for &byte in body {
        // Malformed digits were reported by the lexer.
        let digit = char::from(byte).to_digit(radix)?;
        value = value * u128::from(radix) + u128::from(digit);
        if value > limit {
            return Some("integer number too large");
        }
    }
    None
}

fn float_literal_error(text: &[u8]) -> Option<&'static str> {
    let clean: String = text.iter().filter(|&&b| b != b'_').map(|&b| char::from(b)).collect();
    let (body, single) = match clean.as_bytes().last() {
        Some(b'f' | b'F') => (&clean[..clean.len() - 1], true),
        Some(b'd' | b'D') => (&clean[..clean.len() - 1], false),
        _ => (&clean[..], false),
    };
    let hex = body.starts_with("0x") || body.starts_with("0X");
    let mantissa_end = body.find(if hex { ['p', 'P'] } else { ['e', 'E'] }).unwrap_or(body.len());
    let mantissa = &body[if hex { 2 } else { 0 }..mantissa_end];
    let nonzero = mantissa.bytes().any(|b| b.is_ascii_hexdigit() && b != b'0');
    let value = if hex {
        let exponent: i64 = body.get(mantissa_end + 1..).and_then(|e| e.parse().ok()).unwrap_or(0);
        let mut significand = 0f64;
        let mut fraction_digits = 0i64;
        let mut in_fraction = false;
        for byte in mantissa.bytes() {
            if byte == b'.' {
                in_fraction = true;
                continue;
            }
            significand = significand * 16.0 + f64::from(char::from(byte).to_digit(16)?);
            fraction_digits += i64::from(in_fraction);
        }
        let scale = i32::try_from((exponent - 4 * fraction_digits).clamp(-4000, 4000)).ok()?;
        // Scaling in two steps keeps intermediate results in range.
        significand * 2f64.powi(scale / 2) * 2f64.powi(scale - scale / 2)
    } else if single {
        f64::from(body.parse::<f32>().ok()?)
    } else {
        body.parse::<f64>().ok()?
    };
    #[allow(clippy::cast_possible_truncation)]
    let value = if single { f64::from(value as f32) } else { value };
    if value.is_infinite() {
        Some("floating-point number too large")
    } else if value == 0.0 && nonzero {
        Some("floating-point number too small")
    } else {
        None
    }
}
