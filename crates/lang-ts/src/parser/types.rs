//! TypeScript types, type parameters and type arguments, and the members of object types.
//!
//! Types are also parsed in speculation, see [`P::speculate_at`]. They contain expressions
//! only in places that are invalid anyway, such as parameter initializers in function
//! types, and in computed property names; while speculating, those are skipped as
//! balanced tokens.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::lookahead::memo_key;
use super::{Context, Done, P, classes, decls};
use crate::kind::*;
use crate::lexer::{BAD_ESCAPE, Reading};

/// A type, possibly a function type or a conditional type.
pub(super) fn type_(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let context = p.context.with(Context::YIELD, false).with(Context::AWAIT, false);
    let result = p.with_context(context, type_inner);
    p.leave();
    result
}

/// In the return type of an arrow function in a Flow file, a `=>` outside brackets is the
/// arrow's, also after a prefix such as the `?` of a maybe type, as in
/// `(x): ?(A | B) => body`; inside brackets it may start a function type again, so the
/// brackets of types clear [`Context::NO_BARE_ARROW`].
fn type_inner(p: &mut P<'_, '_>) -> Option<Done> {
    let bare_arrow = p.dialect.flow && !p.has(Context::NO_BARE_ARROW);
    if bare_arrow && p.at(L_PAREN) && p.closer_of(p.pos()).is_some_and(|close| p.kind_at(close + 1) == ARROW)
    {
        return Some(flow_function_type(p));
    }
    if at_function_type_start(p) {
        return Some(function_type(p));
    }
    let checked = union_or_intersection(p, PIPE)?;
    // A Flow function type with one parameter type and no parentheses, `T => U`.
    if bare_arrow && p.at(ARROW) && !p.newline_before(0) {
        let param = checked.precede(p).complete(p, PARAM);
        let list = param.precede(p).complete(p, PARAM_LIST);
        let m = list.precede(p);
        p.bump();
        type_or_predicate(p);
        return Some(m.complete(p, FUNCTION_TYPE));
    }
    if p.has(Context::NO_CONDITIONAL) || p.newline_before(0) || !p.at(EXTENDS_KW) {
        return Some(checked);
    }
    let m = checked.precede(p);
    p.bump();
    let no_conditional = p.context.with(Context::NO_CONDITIONAL, true);
    p.with_context(no_conditional, type_);
    p.expect(QUESTION);
    let conditional = p.context.with(Context::NO_CONDITIONAL, false);
    p.with_context(conditional, |p| {
        type_(p);
        p.expect(COLON);
        type_(p);
    });
    Some(m.complete(p, CONDITIONAL_TYPE))
}

/// A type with conditional types allowed whatever the context, as inside brackets.
fn type_allowing_conditional(p: &mut P<'_, '_>) -> Option<Done> {
    let context = p.context.with(Context::NO_CONDITIONAL, false);
    p.with_context(context, type_)
}

/// A return type: a type, or a type predicate `x is T`.
pub(super) fn type_or_predicate(p: &mut P<'_, '_>) -> Option<Done> {
    // Flow's one-sided type guard, `implies x is T`: a name before the predicate.
    let implies = p.dialect.flow && p.at_identifier() && p.nth_is_identifier(1) && p.nth_at(2, IS_KW);
    if implies || p.at_identifier() && p.nth_at(1, IS_KW) && !p.newline_before(1) {
        let m = p.start();
        if implies {
            p.bump();
        }
        p.bump();
        p.bump();
        type_allowing_conditional(p);
        return Some(m.complete(p, TYPE_PREDICATE));
    }
    type_allowing_conditional(p)
}

/// `: Type` or `: x is Type` after a parameter list.
pub(super) fn return_type(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    type_or_predicate(p);
    m.complete(p, TYPE_ANNOTATION);
}

/// `: Type`, if there is a colon.
pub(super) fn type_annotation_opt(p: &mut P<'_, '_>) -> bool {
    if !p.at(COLON) {
        return false;
    }
    let m = p.start();
    p.bump();
    type_(p);
    m.complete(p, TYPE_ANNOTATION);
    true
}

fn at_function_type_start(p: &mut P<'_, '_>) -> bool {
    match p.current() {
        LT | NEW_KW => true,
        L_PAREN => function_params_ahead(p),
        ABSTRACT_KW => p.nth_at(1, NEW_KW),
        _ => false,
    }
}

/// Whether the `(` at the current token opens the parameters of a function type rather
/// than a parenthesized type: `()`, `(...`, `(x:`, `(x,`, `(x?`, `(x =` or `(x) =>`.
fn function_params_ahead(p: &mut P<'_, '_>) -> bool {
    if matches!(p.nth(1), R_PAREN | DOT3) {
        return true;
    }
    let mut n = 1;
    while decls::is_modifier_kind(p.nth(n)) && (p.nth_is_identifier(n + 1) || p.nth_at(n + 1, THIS_KW)) {
        n += 1;
    }
    let kind = p.nth(n);
    if p.nth_is_identifier(n) || kind == THIS_KW {
        n += 1;
    } else if kind == L_BRACK || kind == L_BRACE {
        // A binding pattern; the token after its closing bracket decides.
        let Some(close) = p.tokens.closers.get(p.pos() + n).copied().filter(|&c| c != u32::MAX) else {
            return false;
        };
        n = close as usize + 1 - p.pos();
    } else {
        return false;
    }
    match p.nth(n) {
        COLON | COMMA | QUESTION | EQ => true,
        R_PAREN => p.nth_at(n + 1, ARROW),
        _ => false,
    }
}

/// `(params) => T`, `new (params) => T` or `abstract new (params) => T`.
fn function_type(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    let is_abstract = p.eat(ABSTRACT_KW);
    let kind = if p.eat(NEW_KW) || is_abstract { CONSTRUCTOR_TYPE } else { FUNCTION_TYPE };
    type_params_opt(p);
    decls::param_list(p);
    if p.expect(ARROW) {
        type_or_predicate(p);
    }
    m.complete(p, kind)
}

/// A Flow function type, whose parameters may be types without names, as in
/// `(string, ?number) => void` and `(...Array<T>) => void`. A parameter with a name, as in
/// `(x: T) => U`, is a parameter as in TypeScript.
fn flow_function_type(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    flow_params(p);
    if p.expect(ARROW) {
        type_or_predicate(p);
    }
    m.complete(p, FUNCTION_TYPE)
}

/// The parameters of a Flow function or component type: types with or without names, and
/// `...` before one.
fn flow_params(p: &mut P<'_, '_>) {
    let list = p.start();
    p.comma_list(L_PAREN, R_PAREN, |p| {
        let named = |p: &mut P<'_, '_>, n: usize| {
            (p.nth_is_identifier(n) || p.nth_at(n, STRING))
                && (p.nth_at(n + 1, COLON) || p.nth_at(n + 1, QUESTION) && p.nth_at(n + 2, COLON))
        };
        let rest = usize::from(p.at(DOT3));
        if named(p, rest) && !p.nth_at(rest, STRING) {
            decls::param(p);
            return true;
        }
        if !p.at(DOT3) && !at_type_start(p, 0, false) && !named(p, 0) {
            return false;
        }
        let param = p.start();
        p.eat(DOT3);
        if named(p, 0) {
            // A quoted name of a component's property, as in `'aria-label': string`.
            p.bump();
            p.eat(QUESTION);
            type_annotation_opt(p);
        } else {
            type_allowing_conditional(p);
        }
        param.complete(p, PARAM);
        true
    });
    list.complete(p, PARAM_LIST);
}

/// A Flow component type, `component(x: T, ...Rest) renders R`, with optional type
/// parameters after `component`.
fn flow_component_type(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    type_params_opt(p);
    flow_params(p);
    if p.at_identifier() && p.nth_text(0) == b"renders" {
        p.bump();
        type_(p);
    }
    m.complete(p, FUNCTION_TYPE)
}

/// A union (`op` is `|`) or intersection (`&`), with an optional leading operator.
fn union_or_intersection(p: &mut P<'_, '_>, op: SyntaxKind) -> Option<Done> {
    let (kind, constituent): (_, fn(&mut P<'_, '_>) -> Option<Done>) = if op == PIPE {
        (UNION_TYPE, |p| union_or_intersection(p, AMP))
    } else {
        (INTERSECTION_TYPE, type_operator)
    };
    let m = p.start();
    let leading = p.eat(op);
    let operand = |p: &mut P<'_, '_>| {
        if at_function_type_start(p) {
            p.error("function type notation must be parenthesized when used in a union or intersection type");
            Some(function_type(p))
        } else {
            constituent(p)
        }
    };
    let first = if leading { operand(p) } else { constituent(p) };
    if !leading && (!p.at(op) || p.dialect.flow && op == PIPE && p.nth_at(1, R_BRACE)) {
        m.abandon(p);
        return first;
    }
    // In Flow, `|}` closes an exact object type.
    while !(p.dialect.flow && op == PIPE && p.nth_at(1, R_BRACE)) && p.eat(op) {
        operand(p);
    }
    Some(m.complete(p, kind))
}

/// `keyof T`, `unique symbol`, `readonly T[]`, `infer X`, or a postfix type.
fn type_operator(p: &mut P<'_, '_>) -> Option<Done> {
    match p.current() {
        KEYOF_KW | UNIQUE_KW | READONLY_KW => {
            if !p.enter() {
                return None;
            }
            let m = p.start();
            p.bump();
            type_operator(p);
            p.leave();
            Some(m.complete(p, TYPE_OPERATOR))
        }
        INFER_KW => Some(infer_type(p)),
        _ => {
            let context = p.context.with(Context::NO_CONDITIONAL, false);
            p.with_context(context, postfix_type)
        }
    }
}

/// `infer X` with an optional constraint. In `infer X extends C ? A : B`, where conditional
/// types are allowed, the `extends` belongs to the conditional type instead.
fn infer_type(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    let param = p.start();
    p.name();
    if p.at(EXTENDS_KW) {
        let no_conditional = p.has(Context::NO_CONDITIONAL);
        let start = p.pos();
        let ((), end) = p.speculate_at(start, |p| {
            p.bump();
            let context = p.context.with(Context::NO_CONDITIONAL, true);
            p.with_context(context, type_);
        });
        let is_constraint =
            no_conditional || end.is_none_or(|end| p.speculate_at(end, |p| !p.at(QUESTION)).0);
        if is_constraint {
            p.bump();
            let context = p.context.with(Context::NO_CONDITIONAL, true);
            p.with_context(context, type_);
        }
    }
    param.complete(p, TYPE_PARAM);
    m.complete(p, INFER_TYPE)
}

/// A type followed by `[]`, `[K]`, and the postfixes `!` and `?` of `JSDoc`.
fn postfix_type(p: &mut P<'_, '_>) -> Option<Done> {
    let mut ty = non_array_type(p)?;
    while !p.newline_before(0) {
        ty = match p.current() {
            BANG => {
                let m = ty.precede(p);
                p.bump();
                m.complete(p, JSDOC_TYPE)
            }
            // In `A extends B ? C : D`, the `?` belongs to the conditional type.
            QUESTION if !at_type_start(p, 1, false) => {
                let m = ty.precede(p);
                p.bump();
                m.complete(p, OPTIONAL_TYPE)
            }
            L_BRACK => {
                let m = ty.precede(p);
                p.bump();
                if at_type_start(p, 0, false) {
                    let context = p.context.with(Context::NO_BARE_ARROW, false);
                    p.with_context(context, type_allowing_conditional);
                    p.expect(R_BRACK);
                    m.complete(p, INDEXED_ACCESS_TYPE)
                } else {
                    p.expect(R_BRACK);
                    m.complete(p, ARRAY_TYPE)
                }
            }
            _ => break,
        };
    }
    Some(ty)
}

fn non_array_type(p: &mut P<'_, '_>) -> Option<Done> {
    // Inside brackets, `=>` may start a function type again (see `type_inner`).
    if matches!(p.current(), L_PAREN | L_BRACK | L_BRACE) && p.has(Context::NO_BARE_ARROW) {
        let context = p.context.with(Context::NO_BARE_ARROW, false);
        return p.with_context(context, non_array_type_inner);
    }
    non_array_type_inner(p)
}

fn non_array_type_inner(p: &mut P<'_, '_>) -> Option<Done> {
    Some(match p.current() {
        STRING | NUMBER | BIGINT | TRUE_KW | FALSE_KW | NULL_KW => p.bump_node(LITERAL_TYPE),
        NO_SUBST_TEMPLATE => {
            if p.flags(0) & BAD_ESCAPE != 0 {
                p.error("invalid escape sequence in template literal");
            }
            p.bump_node(LITERAL_TYPE)
        }
        MINUS if matches!(p.nth(1), NUMBER | BIGINT) => {
            let m = p.start();
            p.bump();
            p.bump();
            m.complete(p, LITERAL_TYPE)
        }
        VOID_KW => p.bump_node(KEYWORD_TYPE),
        THIS_KW => {
            let this = p.bump_node(THIS_TYPE);
            if p.at(IS_KW) && !p.newline_before(0) {
                let m = this.precede(p);
                p.bump();
                type_allowing_conditional(p);
                return Some(m.complete(p, TYPE_PREDICATE));
            }
            this
        }
        TYPEOF_KW if p.nth_at(1, IMPORT_KW) => import_type(p),
        TYPEOF_KW => type_query(p),
        IMPORT_KW => import_type(p),
        L_BRACE if mapped_type_ahead(p) => mapped_type(p)?,
        L_BRACE => object_type(p)?,
        L_BRACK => tuple_type(p)?,
        L_PAREN => {
            if !p.enter() {
                return None;
            }
            let m = p.start();
            p.bump();
            type_allowing_conditional(p);
            p.expect(R_PAREN);
            p.leave();
            m.complete(p, PAREN_TYPE)
        }
        TEMPLATE_HEAD => template_literal_type(p),
        ASSERTS_KW if p.nth_at_set(1, NAME_TOKENS.union(RESERVED_WORDS)) && !p.newline_before(1) => {
            let m = p.start();
            p.bump();
            p.bump();
            if p.eat(IS_KW) {
                type_allowing_conditional(p);
            }
            m.complete(p, TYPE_PREDICATE)
        }
        STAR | QUESTION | QUESTION2 | BANG => jsdoc_type(p)?,
        // Flow's inline interface type, `interface { m(): void }`.
        INTERFACE_KW if p.dialect.flow && p.nth_at(1, L_BRACE) => {
            let m = p.start();
            p.bump();
            object_type(p);
            m.complete(p, TYPE_OPERATOR)
        }
        IDENT if p.dialect.flow && matches!(p.nth(1), L_PAREN | LT) && p.nth_text(0) == b"component" => {
            flow_component_type(p)
        }
        FUNCTION_KW if p.nth_at(1, L_PAREN) => jsdoc_type(p)?,
        SyntaxKind::UNKNOWN => {
            p.bump_node(SyntaxKind::ERROR);
            return None;
        }
        _ if p.at_identifier_or_keyword() => type_ref(p),
        _ => {
            p.error("type expected");
            return None;
        }
    })
}

/// The `JSDoc` types `*`, `?`, `?T`, `!T` and `function(T): U`. The TypeScript compiler
/// parses them in any file and rejects them outside comments only later.
fn jsdoc_type(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let m = p.start();
    match p.current() {
        STAR => p.bump(),
        QUESTION | QUESTION2 => {
            p.bump();
            if !matches!(p.current(), COMMA | R_BRACE | R_PAREN | GT | EQ | PIPE) {
                type_(p);
            }
        }
        BANG => {
            p.bump();
            type_(p);
        }
        _ => {
            p.bump();
            p.comma_list(L_PAREN, R_PAREN, |p| {
                if (p.at(THIS_KW) || p.at(NEW_KW)) && p.nth_at(1, COLON) {
                    p.bump();
                    p.bump();
                }
                type_(p).is_some()
            });
            if p.at(COLON) {
                return_type(p);
            }
        }
    }
    p.leave();
    Some(m.complete(p, JSDOC_TYPE))
}

/// `A`, `a.b.C` or `C<T>`. Any keyword is a name here, which makes `as const` a type
/// reference to `const`.
fn type_ref(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    entity_name(p);
    if p.at(LT) && !p.newline_before(0) {
        type_args(p);
    }
    m.complete(p, TYPE_REF)
}

/// A dotted name of identifiers or keywords, as bare tokens.
fn entity_name(p: &mut P<'_, '_>) {
    if p.at_identifier_or_keyword() {
        p.bump();
    } else {
        p.error("type expected");
        return;
    }
    while p.at(DOT) {
        p.bump();
        if p.at(LT) {
            break;
        }
        if p.at_identifier_or_keyword() || p.at(PRIVATE_NAME) {
            p.bump();
        } else {
            p.error("identifier expected");
            break;
        }
    }
}

/// `typeof a.b` with optional type arguments on the same line.
fn type_query(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    entity_name(p);
    if p.at(LT) && !p.newline_before(0) {
        type_args(p);
    }
    m.complete(p, TYPE_QUERY)
}

/// `import("m")`, `typeof import("m")`, with attributes, a qualifier and type arguments.
fn import_type(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.eat(TYPEOF_KW);
    p.bump();
    p.expect(L_PAREN);
    type_(p);
    if p.eat(COMMA) && p.at(L_BRACE) {
        if p.spec.is_some() {
            p.skip_balanced();
        } else {
            let attributes = p.start();
            p.bump();
            if p.at(WITH_KW) || p.at(ASSERT_KW) {
                p.bump();
            } else {
                p.error("`with` expected");
            }
            p.expect(COLON);
            decls::import_attributes_body(p);
            p.eat(COMMA);
            p.expect(R_BRACE);
            attributes.complete(p, IMPORT_ATTRIBUTES);
        }
    }
    p.expect(R_PAREN);
    if p.eat(DOT) {
        entity_name(p);
    }
    if p.at(LT) && !p.newline_before(0) {
        type_args(p);
    }
    m.complete(p, IMPORT_TYPE)
}

/// `` `a${T}b` ``.
fn template_literal_type(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    loop {
        if p.flags(0) & BAD_ESCAPE != 0 {
            p.error("invalid escape sequence in template literal");
        }
        p.bump();
        if p.at_eof() {
            break;
        }
        type_allowing_conditional(p);
        if !p.at(TEMPLATE_MIDDLE) {
            break;
        }
    }
    if !p.eat(TEMPLATE_TAIL) {
        p.error("`}` expected");
    }
    m.complete(p, TEMPLATE_LITERAL_TYPE)
}

/// Whether `{` starts a mapped type: `{ [K in`, after an optional `readonly`, `+readonly`
/// or `-readonly`.
fn mapped_type_ahead(p: &mut P<'_, '_>) -> bool {
    let mut n = 1;
    if p.nth_at(n, PLUS) || p.nth_at(n, MINUS) {
        if !p.nth_at(n + 1, READONLY_KW) {
            return false;
        }
        n += 1;
    }
    if p.nth_at(n, READONLY_KW) {
        n += 1;
    }
    p.nth_at(n, L_BRACK) && p.nth_is_identifier(n + 1) && p.nth_at(n + 2, IN_KW)
}

fn mapped_type(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let m = p.start();
    p.bump();
    if p.eat(PLUS) || p.eat(MINUS) {
        p.expect(READONLY_KW);
    } else {
        p.eat(READONLY_KW);
    }
    p.expect(L_BRACK);
    let param = p.start();
    if p.at_identifier_or_keyword() {
        p.bump_node(NAME);
    } else {
        p.error("identifier expected");
    }
    p.expect(IN_KW);
    type_allowing_conditional(p);
    param.complete(p, TYPE_PARAM);
    if p.eat(AS_KW) {
        type_allowing_conditional(p);
    }
    p.expect(R_BRACK);
    if p.eat(PLUS) || p.eat(MINUS) {
        p.expect(QUESTION);
    } else {
        p.eat(QUESTION);
    }
    type_annotation_opt(p);
    p.semicolon();
    // Members after the mapping are not valid; they are parsed for recovery.
    type_members(p);
    p.expect(R_BRACE);
    p.leave();
    Some(m.complete(p, MAPPED_TYPE))
}

/// `{ members }`, the body of a type literal or an interface.
pub(super) fn object_type(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let m = p.start();
    if p.expect(L_BRACE) {
        // A Flow exact object type, `{| |}`.
        let exact = p.dialect.flow && p.eat(PIPE);
        type_members(p);
        if exact {
            p.eat(PIPE);
        }
        p.expect(R_BRACE);
    }
    p.leave();
    Some(m.complete(p, OBJECT_TYPE))
}

fn type_members(p: &mut P<'_, '_>) {
    let mut indented = false;
    while !p.at(R_BRACE) && !p.at_eof() && !p.at_outdented_item(&mut indented) {
        let before = p.pos();
        if p.dialect.flow && p.at(PIPE) && p.nth_at(1, R_BRACE) {
            break;
        }
        if p.dialect.flow && p.at(DOT3) {
            // A spread of another object type, `...T`, or `...` alone, which makes the
            // object type inexact.
            let m = p.start();
            p.bump();
            if !matches!(p.current(), COMMA | SEMICOLON | R_BRACE | PIPE) {
                type_(p);
            }
            member_separator(p);
            m.complete(p, REST_TYPE);
        } else if at_type_member_start(p) {
            type_member(p);
        }
        if p.pos() == before {
            if p.at_list_stop() {
                break;
            }
            p.error_and_skip("property or signature expected", TokenSet::EMPTY);
        }
    }
}

fn at_type_member_start(p: &mut P<'_, '_>) -> bool {
    if matches!(p.current(), L_PAREN | LT | GET_KW | SET_KW) {
        return true;
    }
    // The variance of a Flow property, `+x` or `-x`.
    let mut n = usize::from(p.dialect.flow && matches!(p.current(), PLUS | MINUS));
    let mut name = false;
    while decls::is_modifier_kind(p.nth(n)) {
        name = true;
        n += 1;
    }
    if p.nth_at(n, L_BRACK) {
        return true;
    }
    if decls::is_literal_property_name(p.nth(n)) {
        name = true;
        n += 1;
    }
    name && (matches!(
        p.nth(n),
        L_PAREN | LT | QUESTION | COLON | COMMA | SEMICOLON | R_BRACE | SyntaxKind::EOF
    ) || p.newline_before(n))
}

/// One member of an object type: a property, method, call, construct or index signature,
/// or an accessor.
fn type_member(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.at(L_PAREN) || p.at(LT) {
        signature(p, true);
        member_separator(p);
        m.complete(p, CALL_SIGNATURE);
        return;
    }
    if p.at(NEW_KW) && (p.nth_at(1, L_PAREN) || p.nth_at(1, LT)) {
        p.bump();
        signature(p, true);
        member_separator(p);
        m.complete(p, CONSTRUCT_SIGNATURE);
        return;
    }
    if p.dialect.flow && matches!(p.current(), PLUS | MINUS) {
        p.bump();
    }
    decls::modifiers(p, decls::Modifiers::TYPE_MEMBER);
    if let Some(kind) = classes::at_accessor(p) {
        classes::accessor(p, m, kind, true);
        return;
    }
    if classes::at_index_signature(p) {
        classes::index_signature(p, m);
        return;
    }
    decls::property_name(p);
    p.eat(QUESTION);
    if p.at(L_PAREN) || p.at(LT) {
        signature(p, true);
        member_separator(p);
        m.complete(p, METHOD_SIGNATURE);
        return;
    }
    type_annotation_opt(p);
    if p.at(EQ) {
        // Initializers are not valid here; they are parsed for recovery.
        p.bump();
        decls::initializer_value(p);
    }
    member_separator(p);
    m.complete(p, PROPERTY_SIGNATURE);
}

/// Type parameters, parameters and return type of a signature. In types, a return type
/// written with `=>` is accepted with an error.
pub(super) fn signature(p: &mut P<'_, '_>, in_type: bool) {
    type_params_opt(p);
    decls::param_list(p);
    if p.at(COLON) {
        return_type(p);
    } else if in_type && p.at(ARROW) {
        p.error("`:` expected");
        let m = p.start();
        p.bump();
        type_or_predicate(p);
        m.complete(p, TYPE_ANNOTATION);
    }
}

/// The `,` or `;` after a type member, or a line break or `}` where a `;` may be left out.
pub(super) fn member_separator(p: &mut P<'_, '_>) {
    if p.dialect.flow && p.at(PIPE) && p.nth_at(1, R_BRACE) {
        return;
    }
    if !p.eat(COMMA) {
        p.semicolon();
    }
}

fn tuple_type(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let m = p.start();
    p.comma_list(L_BRACK, R_BRACK, |p| {
        if tuple_member_name_ahead(p) {
            let member = p.start();
            p.eat(DOT3);
            p.bump();
            p.eat(QUESTION);
            p.expect(COLON);
            tuple_element(p);
            member.complete(p, NAMED_TUPLE_MEMBER);
            true
        } else {
            tuple_element(p).is_some()
        }
    });
    p.leave();
    Some(m.complete(p, TUPLE_TYPE))
}

fn tuple_member_name_ahead(p: &mut P<'_, '_>) -> bool {
    let n = usize::from(p.at(DOT3));
    p.nth_at_set(n, NAME_TOKENS.union(RESERVED_WORDS))
        && (p.nth_at(n + 1, COLON) || p.nth_at(n + 1, QUESTION) && p.nth_at(n + 2, COLON))
}

fn tuple_element(p: &mut P<'_, '_>) -> Option<Done> {
    if p.at(DOT3) {
        let m = p.start();
        p.bump();
        type_allowing_conditional(p);
        return Some(m.complete(p, REST_TYPE));
    }
    type_allowing_conditional(p)
}

/// Whether a type can start `n` tokens ahead. With `in_parameter`, tokens that more
/// likely start a parameter do not count.
pub(super) fn at_type_start(p: &mut P<'_, '_>, n: usize, in_parameter: bool) -> bool {
    match p.nth(n) {
        L_BRACE | L_BRACK | LT | PIPE | AMP | NEW_KW | STRING | NUMBER | BIGINT | TRUE_KW | FALSE_KW
        | NULL_KW | THIS_KW | TYPEOF_KW | VOID_KW | STAR | QUESTION | BANG | DOT3 | INFER_KW | IMPORT_KW
        | ASSERTS_KW | KEYOF_KW | UNIQUE_KW | READONLY_KW | NO_SUBST_TEMPLATE | TEMPLATE_HEAD => true,
        FUNCTION_KW => !in_parameter,
        MINUS => !in_parameter && matches!(p.nth(n + 1), NUMBER | BIGINT),
        L_PAREN => !in_parameter && paren_type_ahead(p, n),
        _ => p.nth_is_identifier(n),
    }
}

/// After a `(` at `n` tokens ahead: whether it starts a parenthesized or function type,
/// that is whether `)`, a parameter or a type follows. Runs of `(` are skipped first.
fn paren_type_ahead(p: &mut P<'_, '_>, mut n: usize) -> bool {
    while p.nth_at(n + 1, L_PAREN) {
        n += 1;
    }
    let next = p.nth(n + 1);
    next == R_PAREN || decls::at_param_start(p, n + 1) || next != L_PAREN && at_type_start(p, n + 1, false)
}

/// `<T, U extends V = W>`, if there is a `<`.
pub(super) fn type_params_opt(p: &mut P<'_, '_>) {
    if !p.at(LT) {
        return;
    }
    // In JSX dialects the lexer takes a `<` in a type for an element when it cannot tell.
    if p.at_jsx_start() {
        p.relex(Reading::Angle);
        return;
    }
    let m = p.start();
    p.bump();
    while !p.at(GT) && !p.at_eof() {
        const END: TokenSet = TokenSet::new(&[GT, L_PAREN, L_BRACE, EXTENDS_KW, IMPLEMENTS_KW]);
        let before = p.pos();
        if p.at(IN_KW) || p.at(CONST_KW) || p.at_identifier() || p.dialect.flow && (p.at(PLUS) || p.at(MINUS))
        {
            type_param(p);
        }
        if p.pos() == before {
            if p.at_set(END) || p.at_list_stop() {
                break;
            }
            p.error_and_skip("type parameter declaration expected", TokenSet::EMPTY);
        }
        if !p.eat(COMMA) && !p.at(GT) {
            if p.at_set(END) || p.at_list_stop() {
                break;
            }
            p.error("`,` expected");
        }
    }
    p.expect(GT);
    m.complete(p, TYPE_PARAMS);
}

fn type_param(p: &mut P<'_, '_>) {
    let m = p.start();
    // The variance of a Flow type parameter, `+T` or `-T`.
    if p.dialect.flow && (p.at(PLUS) || p.at(MINUS)) {
        p.bump();
    }
    decls::modifiers(p, decls::Modifiers::TYPE_PARAM);
    p.name();
    // The bound of a Flow type parameter, `T: Bound`.
    if p.eat(EXTENDS_KW) || p.dialect.flow && p.eat(COLON) {
        type_(p);
    }
    if p.eat(EQ) {
        type_(p);
    }
    m.complete(p, TYPE_PARAM);
}

/// `<A, B>` at a `<`. Returns whether the closing `>` was found. While speculating, the
/// outcome is remembered per token and replayed on the next visit.
pub(super) fn type_args(p: &mut P<'_, '_>) -> bool {
    if p.spec.is_none() {
        return type_args_inner(p);
    }
    let key = memo_key(p.pos(), p.has(Context::NO_CONDITIONAL));
    if let Some(&(end, closed)) = p.type_args.get(&key) {
        p.spec = Some(end as usize);
        return closed;
    }
    let closed = type_args_inner(p);
    #[allow(clippy::cast_possible_truncation)]
    p.type_args.insert(key, (p.pos() as u32, closed));
    closed
}

fn type_args_inner(p: &mut P<'_, '_>) -> bool {
    if !p.enter() {
        return false;
    }
    let m = p.start();
    p.bump();
    let context = p.context.with(Context::NO_CONDITIONAL, false).with(Context::NO_BARE_ARROW, false);
    p.with_context(context, |p| {
        while at_type_start(p, 0, false) || p.at(COMMA) {
            type_(p);
            if !p.eat(COMMA) {
                break;
            }
        }
    });
    let closed = p.expect(GT);
    m.complete(p, TYPE_ARGS);
    p.leave();
    closed
}
