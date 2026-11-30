//! Declarations: modifiers and decorators, functions and their parameters, variables and
//! binding patterns, interfaces, type aliases, enums, namespaces, imports and exports.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::{Context, Done, Marker, P, classes, exprs, stmts, types};
use crate::kind::*;

/// Where modifiers are parsed, which decides what is allowed.
#[derive(Clone, Copy)]
pub(super) struct Modifiers {
    decorators: bool,
    /// `const` as a modifier rather than a declaration keyword, if a name follows.
    permit_const: bool,
    /// `static {` starts a static block, not a modifier.
    static_block: bool,
}

impl Modifiers {
    pub(super) const DECLARATION: Self = Self { decorators: true, permit_const: false, static_block: false };
    pub(super) const CLASS_MEMBER: Self = Self { decorators: true, permit_const: true, static_block: true };
    pub(super) const OBJECT_MEMBER: Self = Self::DECLARATION;
    pub(super) const PARAM: Self = Self::DECLARATION;
    pub(super) const TYPE_MEMBER: Self = Self { decorators: false, permit_const: false, static_block: false };
    pub(super) const TYPE_PARAM: Self = Self { decorators: false, permit_const: true, static_block: false };
}

/// Which modifiers were parsed.
#[derive(Clone, Copy, Default)]
pub(super) struct Seen(u8);

impl Seen {
    const ANY: u8 = 1;
    const ASYNC: u8 = 2;
    const DEFAULT: u8 = 4;
    const DECLARE: u8 = 8;

    pub(super) fn any(self) -> bool {
        self.0 & Self::ANY != 0
    }

    pub(super) fn is_async(self) -> bool {
        self.0 & Self::ASYNC != 0
    }

    fn is_default(self) -> bool {
        self.0 & Self::DEFAULT != 0
    }

    fn is_declare(self) -> bool {
        self.0 & Self::DECLARE != 0
    }
}

pub(super) fn is_modifier_kind(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        ABSTRACT_KW
            | ACCESSOR_KW
            | ASYNC_KW
            | CONST_KW
            | DECLARE_KW
            | DEFAULT_KW
            | EXPORT_KW
            | IN_KW
            | PUBLIC_KW
            | PRIVATE_KW
            | PROTECTED_KW
            | READONLY_KW
            | STATIC_KW
            | OUT_KW
            | OVERRIDE_KW
    )
}

/// Tokens that can be a property name without brackets.
pub(super) fn is_literal_property_name(kind: SyntaxKind) -> bool {
    NAME_TOKENS
        .union(RESERVED_WORDS)
        .union(TokenSet::new(&[STRING, NUMBER, BIGINT, PRIVATE_NAME]))
        .contains(kind)
}

/// Decorators and modifiers, in the order the TypeScript compiler allows: decorators, then
/// modifiers, then, after modifiers, decorators and modifiers once more.
pub(super) fn modifiers(p: &mut P<'_, '_>, mode: Modifiers) -> Seen {
    let mut seen = Seen::default();
    let mut has_static = false;
    if mode.decorators {
        while p.at(AT) {
            decorator(p);
            seen.0 |= Seen::ANY;
        }
    }
    let mut leading = false;
    while at_modifier(p, mode, has_static) {
        note(p, &mut seen, &mut has_static);
        leading = true;
    }
    if leading && mode.decorators && p.at(AT) {
        while p.at(AT) {
            decorator(p);
        }
        while at_modifier(p, mode, has_static) {
            note(p, &mut seen, &mut has_static);
        }
    }
    seen
}

fn note(p: &mut P<'_, '_>, seen: &mut Seen, has_static: &mut bool) {
    seen.0 |= Seen::ANY;
    match p.current() {
        ASYNC_KW => seen.0 |= Seen::ASYNC,
        DEFAULT_KW => seen.0 |= Seen::DEFAULT,
        DECLARE_KW => seen.0 |= Seen::DECLARE,
        STATIC_KW => *has_static = true,
        _ => {}
    }
    p.bump();
}

/// Whether the current token is a modifier here rather than a name or keyword: each
/// modifier must be followed by something that can follow a modifier.
fn at_modifier(p: &mut P<'_, '_>, mode: Modifiers, has_static: bool) -> bool {
    let kind = p.current();
    if !is_modifier_kind(kind) {
        return false;
    }
    match kind {
        CONST_KW if mode.permit_const => !p.newline_before(1) && can_follow_modifier(p, 1),
        CONST_KW => p.nth_at(1, ENUM_KW),
        STATIC_KW if mode.static_block && p.nth_at(1, L_BRACE) => false,
        STATIC_KW if has_static => false,
        STATIC_KW => can_follow_modifier(p, 1),
        EXPORT_KW => match p.nth(1) {
            DEFAULT_KW => can_follow_default(p, 2),
            TYPE_KW => can_follow_export(p, 2),
            _ => can_follow_export(p, 1),
        },
        DEFAULT_KW => can_follow_default(p, 1),
        _ => !p.newline_before(1) && can_follow_modifier(p, 1),
    }
}

fn can_follow_modifier(p: &mut P<'_, '_>, n: usize) -> bool {
    let kind = p.nth(n);
    matches!(kind, L_BRACK | L_BRACE | STAR | DOT3) || is_literal_property_name(kind)
}

fn can_follow_export(p: &mut P<'_, '_>, n: usize) -> bool {
    let kind = p.nth(n);
    kind == AT || !matches!(kind, STAR | AS_KW | L_BRACE) && can_follow_modifier(p, n)
}

fn can_follow_default(p: &mut P<'_, '_>, n: usize) -> bool {
    match p.nth(n) {
        CLASS_KW | FUNCTION_KW | INTERFACE_KW | AT => true,
        ABSTRACT_KW => p.nth_at(n + 1, CLASS_KW) && !p.newline_before(n + 1),
        ASYNC_KW => p.nth_at(n + 1, FUNCTION_KW) && !p.newline_before(n + 1),
        _ => false,
    }
}

/// `@expr`, where the expression is a left-hand-side expression in which `[` does not
/// continue it, so that `@dec [key]() {}` decorates a computed method.
fn decorator(p: &mut P<'_, '_>) {
    // The expression of a decorator can be a class with decorators of its own.
    if !p.enter() {
        return;
    }
    let m = p.start();
    p.bump();
    if p.spec.is_some() {
        skip_decorator_expression(p);
    } else {
        let context = p.context.with(Context::DECORATOR, true);
        p.with_context(context, exprs::lhs);
    }
    m.complete(p, DECORATOR);
    p.leave();
}

/// Skips the expression of a decorator while speculating: names, member accesses and
/// bracketed arguments.
fn skip_decorator_expression(p: &mut P<'_, '_>) {
    loop {
        match p.current() {
            L_PAREN => p.skip_balanced(),
            DOT | QUESTION_DOT => p.bump(),
            _ if p.at_identifier_or_keyword() || p.at(PRIVATE_NAME) => p.bump(),
            _ => return,
        }
    }
}

/// Whether the tokens from here on start a declaration, as the TypeScript compiler judges
/// it: contextual keywords such as `type` or `namespace` count only if a name follows on
/// the same line, since otherwise they are ordinary identifiers. Modifiers are looked past
/// up to a limit, which no declaration reaches, so that a long run of them costs no more
/// than a constant per statement.
pub(super) fn at_declaration_start(p: &mut P<'_, '_>) -> bool {
    const MAX_MODIFIERS: usize = 32;
    let mut n = 0;
    while n <= MAX_MODIFIERS {
        match p.nth(n) {
            VAR_KW | LET_KW | CONST_KW | FUNCTION_KW | CLASS_KW | ENUM_KW => return true,
            USING_KW => return using_ahead(p, n),
            AWAIT_KW => return p.nth_at(n + 1, USING_KW) && using_ahead(p, n + 1),
            INTERFACE_KW | TYPE_KW => return p.nth_is_identifier(n + 1) && !p.newline_before(n + 1),
            // A Flow hook, `hook useThing(x: T): U { ... }`, declared as a function.
            IDENT
                if p.dialect.flow
                    && p.nth_is_identifier(n + 1)
                    && !p.newline_before(n + 1)
                    && matches!(p.nth(n + 2), L_PAREN | LT)
                    && p.nth_text(n) == b"hook" =>
            {
                return true;
            }
            IDENT if p.dialect.flow && p.nth_at(n + 1, TYPE_KW) && p.nth_text(n) == b"opaque" => {
                return p.nth_is_identifier(n + 2) && !p.newline_before(n + 1);
            }
            MODULE_KW | NAMESPACE_KW => {
                return (p.nth_is_identifier(n + 1) || p.nth_at(n + 1, STRING)) && !p.newline_before(n + 1);
            }
            kind @ (ABSTRACT_KW | ACCESSOR_KW | ASYNC_KW | DECLARE_KW | PRIVATE_KW | PROTECTED_KW
            | PUBLIC_KW | READONLY_KW) => {
                if p.newline_before(n + 1) {
                    return false;
                }
                if kind == DECLARE_KW && p.nth_at(n + 1, TYPE_KW) {
                    return true;
                }
                n += 1;
            }
            GLOBAL_KW => return matches!(p.nth(n + 1), L_BRACE | IDENT | EXPORT_KW),
            IMPORT_KW => {
                let next = p.nth(n + 1);
                return matches!(next, DEFER_KW | STRING | STAR | L_BRACE)
                    || p.nth_at_set(n + 1, NAME_TOKENS.union(RESERVED_WORDS));
            }
            EXPORT_KW => {
                let mut next = n + 1;
                if p.nth_at(next, TYPE_KW) {
                    next += 1;
                }
                if matches!(p.nth(next), EQ | STAR | L_BRACE | DEFAULT_KW | AS_KW | AT) {
                    return true;
                }
                n += 1;
            }
            STATIC_KW => n += 1,
            _ => return false,
        }
    }
    false
}

/// Whether `using` at `n` tokens ahead starts a declaration: a name or `{` follows on the
/// same line.
pub(super) fn using_ahead(p: &mut P<'_, '_>, n: usize) -> bool {
    (p.nth_is_binding_identifier(n + 1) || p.nth_at(n + 1, L_BRACE)) && !p.newline_before(n + 1)
}

impl P<'_, '_> {
    /// A name that can be declared: identifiers and contextual keywords, `yield` and
    /// `await` included, whose misuse is reported later.
    pub(super) fn nth_is_binding_identifier(&mut self, n: usize) -> bool {
        self.nth_at_set(n, NAME_TOKENS)
    }
}

/// A declaration after decorators or modifiers, or of a kind that starts with a contextual
/// keyword.
pub(super) fn declaration(p: &mut P<'_, '_>) {
    let m = p.start();
    let seen = modifiers(p, Modifiers::DECLARATION);
    // `await` is an operator at the top level of a module, but not in ambient
    // declarations and imports, where the TypeScript compiler leaves it a name.
    let ambient = seen.is_declare() || p.at(IMPORT_KW);
    let context = p.context.with(Context::AWAIT, p.has(Context::AWAIT) && !ambient);
    p.with_context(context, |p| declaration_rest(p, m, seen));
}

fn declaration_rest(p: &mut P<'_, '_>, m: Marker, seen: Seen) {
    match p.current() {
        VAR_KW | LET_KW | CONST_KW | USING_KW | AWAIT_KW => {
            var_decl(p, m, false);
        }
        FUNCTION_KW => {
            function_decl(p, m, seen);
        }
        CLASS_KW => {
            classes::class(p, m, CLASS_DECL);
        }
        INTERFACE_KW => interface_decl(p, m),
        TYPE_KW => type_alias(p, m),
        IDENT
            if p.dialect.flow
                && p.nth_is_identifier(1)
                && matches!(p.nth(2), L_PAREN | LT)
                && p.nth_text(0) == b"hook" =>
        {
            function_decl(p, m, seen);
        }
        // A Flow opaque type, `opaque type T: Super = U`.
        IDENT if p.dialect.flow && p.nth_at(1, TYPE_KW) && p.nth_text(0) == b"opaque" => {
            p.bump();
            type_alias(p, m);
        }
        ENUM_KW => enum_decl(p, m),
        GLOBAL_KW | MODULE_KW | NAMESPACE_KW => module_decl(p, m),
        IMPORT_KW => import_decl(p, m),
        EXPORT_KW => {
            p.bump();
            match p.current() {
                DEFAULT_KW | EQ => export_assignment(p, m),
                AS_KW => {
                    p.bump();
                    p.expect(NAMESPACE_KW);
                    p.name();
                    p.semicolon();
                    m.complete(p, NAMESPACE_EXPORT_DECL);
                }
                _ => export_decl(p, m),
            }
        }
        _ if seen.any() => {
            p.error("declaration expected");
            m.complete(p, SyntaxKind::ERROR);
        }
        _ => m.abandon(p),
    }
}

/// `var`, `let`, `const`, `using` or `await using` and the declarators after it. In the
/// head of a `for`, there is no semicolon.
pub(super) fn var_decl(p: &mut P<'_, '_>, m: Marker, in_for: bool) -> Done {
    p.eat(AWAIT_KW);
    p.bump();
    // `for (let of x)` declares nothing: `of` here is the keyword.
    let empty = in_for && p.at(OF_KW) && p.nth_is_identifier(1) && p.nth_at(2, R_PAREN);
    // An empty list, or a trailing comma, is reported later, as the TypeScript compiler
    // does.
    if !empty {
        while at_binding_start(p) {
            declarator(p, in_for);
            if !p.eat(COMMA) {
                break;
            }
        }
    }
    if !in_for {
        p.semicolon();
    }
    m.complete(p, VAR_DECL)
}

fn declarator(p: &mut P<'_, '_>, in_for: bool) {
    let m = p.start();
    let is_name = !p.at(L_BRACK) && !p.at(L_BRACE);
    binding(p);
    if is_name && !in_for && p.at(BANG) && !p.newline_before(0) {
        p.bump();
    }
    types::type_annotation_opt(p);
    if !p.at(IN_KW) && !p.at(OF_KW) && p.eat(EQ) {
        initializer_value(p);
    }
    m.complete(p, DECLARATOR);
}

fn at_binding_start(p: &mut P<'_, '_>) -> bool {
    matches!(p.current(), L_BRACK | L_BRACE | PRIVATE_NAME) || p.nth_is_binding_identifier(0)
}

/// A declared name or a destructuring pattern.
pub(super) fn binding(p: &mut P<'_, '_>) -> bool {
    match p.current() {
        L_BRACK => array_pattern(p),
        L_BRACE => object_pattern(p),
        _ if p.nth_is_binding_identifier(0) => {
            p.bump_node(NAME);
        }
        PRIVATE_NAME => {
            p.error("private names are not allowed here");
            p.bump_node(NAME);
        }
        _ => {
            p.error_identifier();
            return false;
        }
    }
    true
}

fn object_pattern(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    p.comma_list(L_BRACE, R_BRACE, |p| {
        let element = p.start();
        p.eat(DOT3);
        if p.nth_is_binding_identifier(0) && !p.nth_at(1, COLON) {
            p.bump_node(NAME);
        } else {
            if !property_name(p) {
                element.abandon(p);
                return false;
            }
            p.expect(COLON);
            binding(p);
        }
        if p.eat(EQ) {
            pattern_initializer(p);
        }
        element.complete(p, BINDING_ELEMENT);
        true
    });
    m.complete(p, OBJECT_PATTERN);
    p.leave();
}

fn array_pattern(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    p.bump();
    while !p.at(R_BRACK) && !p.at_eof() {
        if p.eat(COMMA) {
            continue;
        }
        if !(p.at(DOT3) || p.at(L_BRACK) || p.at(L_BRACE) || p.nth_is_binding_identifier(0)) {
            if p.at_list_stop() {
                break;
            }
            p.error_and_skip("binding element expected", TokenSet::EMPTY);
            continue;
        }
        let element = p.start();
        p.eat(DOT3);
        binding(p);
        // Flow lets an element of an array pattern have a type, `[a: string, b: T]`.
        if p.dialect.flow {
            types::type_annotation_opt(p);
        }
        if p.eat(EQ) {
            pattern_initializer(p);
        }
        element.complete(p, BINDING_ELEMENT);
        if !p.eat(COMMA) && !p.at(R_BRACK) {
            if p.at_list_stop() {
                break;
            }
            p.error("`,` expected");
        }
    }
    p.expect(R_BRACK);
    m.complete(p, ARRAY_PATTERN);
    p.leave();
}

/// A default value inside a destructuring pattern, where `in` is an operator even in the
/// head of a `for`.
fn pattern_initializer(p: &mut P<'_, '_>) {
    let context = p.context.with(Context::NO_IN, false);
    p.with_context(context, initializer_value);
}

/// The value after `=` in a declaration, parameter or pattern. While speculating, it is
/// skipped up to the next `,` or closing bracket.
pub(super) fn initializer_value(p: &mut P<'_, '_>) {
    if p.spec.is_none() {
        exprs::assign(p);
        return;
    }
    while !matches!(p.current(), COMMA | R_PAREN | R_BRACK | R_BRACE | SEMICOLON | SyntaxKind::EOF) {
        p.skip_balanced();
    }
}

/// A property name: an identifier or keyword, a string or number, a private name, or a
/// computed name in brackets. Returns whether there was one.
pub(super) fn property_name(p: &mut P<'_, '_>) -> bool {
    if is_literal_property_name(p.current()) {
        p.bump();
        return true;
    }
    if p.at(L_BRACK) {
        let m = p.start();
        if p.spec.is_some() {
            p.skip_balanced();
        } else {
            p.bump();
            exprs::expr_allow_in(p);
            p.expect(R_BRACK);
        }
        m.complete(p, COMPUTED_NAME);
        return true;
    }
    p.error("property name expected");
    false
}

/// `function` and what follows it in a declaration; the modifiers are parsed already.
fn function_decl(p: &mut P<'_, '_>, m: Marker, seen: Seen) -> Done {
    p.bump();
    let generator = p.eat(STAR);
    if p.nth_is_binding_identifier(0) {
        p.bump_node(NAME);
    } else if !seen.is_default() {
        p.error_identifier();
    }
    signature_and_body(p, generator, seen.is_async(), false);
    m.complete(p, FUNCTION_DECL)
}

/// Type parameters, parameters, return type and body of a function. Without
/// `body_required`, a `;` or line break may stand for the body, as in overloads.
pub(super) fn signature_and_body(p: &mut P<'_, '_>, generator: bool, is_async: bool, body_required: bool) {
    let context = p.context.with(Context::YIELD, generator).with(Context::AWAIT, is_async);
    p.with_context(context, |p| {
        types::type_params_opt(p);
        param_list(p);
        if p.at(COLON) {
            types::return_type(p);
        }
    });
    body(p, generator, is_async, body_required);
}

/// A function body, or a `;` where none is required.
pub(super) fn body(p: &mut P<'_, '_>, generator: bool, is_async: bool, body_required: bool) {
    if !p.at(L_BRACE) && !body_required && (p.at(SEMICOLON) || p.can_insert_semicolon()) {
        p.semicolon();
        return;
    }
    if p.spec.is_some() {
        if p.at(L_BRACE) {
            p.skip_balanced();
        }
        return;
    }
    let context = p
        .context
        .with(Context::YIELD, generator)
        .with(Context::AWAIT, is_async)
        .with(Context::DECORATOR, false);
    p.with_context(context, stmts::function_body);
}

pub(super) fn param_list(p: &mut P<'_, '_>) {
    let m = p.start();
    let context = p.context.with(Context::NO_IN, false).with(Context::NO_BARE_ARROW, false);
    p.with_context(context, |p| {
        p.comma_list(L_PAREN, R_PAREN, |p| {
            if at_param_start(p, 0) {
                param(p);
                true
            } else {
                false
            }
        });
    });
    m.complete(p, PARAM_LIST);
}

/// Whether a parameter can start `n` tokens ahead.
pub(super) fn at_param_start(p: &mut P<'_, '_>, n: usize) -> bool {
    let kind = p.nth(n);
    matches!(kind, DOT3 | L_BRACK | L_BRACE | PRIVATE_NAME | AT | THIS_KW)
        || p.nth_is_binding_identifier(n)
        || is_modifier_kind(kind)
        || types::at_type_start(p, n, true)
}

pub(super) fn param(p: &mut P<'_, '_>) {
    let m = p.start();
    let seen = modifiers(p, Modifiers::PARAM);
    if p.at(THIS_KW) {
        if seen.any() {
            p.error("neither decorators nor modifiers may be applied to `this` parameters");
        }
        p.bump_node(NAME);
        types::type_annotation_opt(p);
        m.complete(p, PARAM);
        return;
    }
    p.eat(DOT3);
    binding(p);
    p.eat(QUESTION);
    types::type_annotation_opt(p);
    if p.eat(EQ) {
        initializer_value(p);
    }
    m.complete(p, PARAM);
}

fn interface_decl(p: &mut P<'_, '_>, m: Marker) {
    p.bump();
    p.name();
    types::type_params_opt(p);
    classes::heritage_clauses(p);
    types::object_type(p);
    m.complete(p, INTERFACE_DECL);
}

fn type_alias(p: &mut P<'_, '_>, m: Marker) {
    p.bump();
    if p.newline_before(0) {
        p.error("line break not permitted here");
    }
    p.name();
    types::type_params_opt(p);
    // The supertype of a Flow opaque type; a declared one has no `=`.
    if p.dialect.flow && p.eat(COLON) {
        types::type_(p);
    }
    if p.dialect.flow && !p.at(EQ) {
        p.semicolon();
        m.complete(p, TYPE_ALIAS_DECL);
        return;
    }
    if p.expect(EQ) {
        types::type_(p);
    }
    p.semicolon();
    m.complete(p, TYPE_ALIAS_DECL);
}

fn enum_decl(p: &mut P<'_, '_>, m: Marker) {
    p.bump();
    p.name();
    if p.at(L_BRACE) {
        p.comma_list(L_BRACE, R_BRACE, |p| {
            if !is_literal_property_name(p.current()) && !p.at(L_BRACK) {
                return false;
            }
            let member = p.start();
            property_name(p);
            if p.eat(EQ) {
                exprs::assign_allow_in(p);
            }
            member.complete(p, ENUM_MEMBER);
            true
        });
    } else {
        p.error("`{` expected");
    }
    m.complete(p, ENUM_DECL);
}

/// `namespace a.b {}`, `module a {}`, `module "m" {}`, `declare module "m";` and
/// `declare global {}`.
fn module_decl(p: &mut P<'_, '_>, m: Marker) {
    let keyword = p.current();
    p.bump();
    let needs_body = match keyword {
        GLOBAL_KW => false,
        MODULE_KW if p.at(STRING) => {
            p.bump();
            false
        }
        _ => {
            p.name();
            while p.eat(DOT) {
                p.name();
            }
            true
        }
    };
    if p.at(L_BRACE) || needs_body {
        module_block(p);
    } else {
        p.semicolon();
    }
    m.complete(p, MODULE_DECL);
}

fn module_block(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.expect(L_BRACE) {
        stmts::statements(p, stmts::End::Block);
        p.expect(R_BRACE);
    }
    m.complete(p, MODULE_BLOCK);
}

/// `import` in all its forms; `import x = ...` is an `IMPORT_EQUALS_DECL`.
fn import_decl(p: &mut P<'_, '_>, m: Marker) {
    p.bump();
    let deferred = match p.current() {
        TYPE_KW if type_is_phase(p) => {
            p.bump();
            false
        }
        // A Flow import of the types of values, `import typeof T from "m"`.
        TYPEOF_KW if p.dialect.flow && (p.nth_is_identifier(1) || matches!(p.nth(1), STAR | L_BRACE)) => {
            p.bump();
            false
        }
        DEFER_KW if defer_is_phase(p) => {
            p.bump();
            true
        }
        _ => false,
    };
    if p.at_identifier() && !matches!(p.nth(1), COMMA | FROM_KW) && !deferred {
        p.bump_node(NAME);
        p.expect(EQ);
        module_reference(p);
        p.semicolon();
        m.complete(p, IMPORT_EQUALS_DECL);
        return;
    }
    if p.at_identifier() || p.at(STAR) || p.at(L_BRACE) {
        import_clause(p);
        p.expect(FROM_KW);
    }
    module_specifier(p);
    import_attributes_opt(p);
    p.semicolon();
    m.complete(p, IMPORT_DECL);
}

/// After `import`, whether `type` marks a type-only import rather than being the name of
/// the default import, as in `import type from "m"`.
fn type_is_phase(p: &mut P<'_, '_>) -> bool {
    let next = p.nth(1);
    let not_name = next != FROM_KW || p.nth_is_identifier(1) && matches!(p.nth(2), FROM_KW | EQ);
    not_name && (p.nth_is_identifier(1) || matches!(next, STAR | L_BRACE))
}

/// After `import`, whether `defer` is the phase of a deferred import.
fn defer_is_phase(p: &mut P<'_, '_>) -> bool {
    match p.nth(1) {
        FROM_KW => !p.nth_at(2, STRING),
        next => next != COMMA && next != EQ,
    }
}

fn import_clause(p: &mut P<'_, '_>) {
    let m = p.start();
    let has_default = p.at_identifier();
    if has_default {
        p.bump_node(NAME);
    }
    if !has_default || p.eat(COMMA) {
        if p.at(STAR) {
            let namespace = p.start();
            p.bump();
            p.expect(AS_KW);
            p.name();
            namespace.complete(p, NAMESPACE_IMPORT);
        } else {
            named_specifiers(p, true);
        }
    }
    m.complete(p, IMPORT_CLAUSE);
}

/// `{ a, b as c, type d }` of an import or export.
fn named_specifiers(p: &mut P<'_, '_>, import: bool) {
    let m = p.start();
    p.comma_list(L_BRACE, R_BRACE, |p| specifier(p, import));
    m.complete(p, if import { NAMED_IMPORTS } else { NAMED_EXPORTS });
}

fn specifier(p: &mut P<'_, '_>, import: bool) -> bool {
    let word = |p: &mut P<'_, '_>, n: usize| {
        p.nth_at_set(n, NAME_TOKENS.union(RESERVED_WORDS)) || p.nth_at(n, STRING)
    };
    if !word(p, 0) {
        return false;
    }
    let m = p.start();
    // The tokens before the local name. A leading `type` is a modifier unless it is the
    // name itself, and `as` can be a name too: `{ type as as x }` imports `as` as `x`.
    let before = if p.at(TYPE_KW) && p.nth_at(1, AS_KW) {
        match (p.nth(2), word(p, 3)) {
            (AS_KW, true) => 3,
            (AS_KW, false) => 2,
            _ if word(p, 2) => 2,
            _ => 1,
        }
    } else {
        let modifier = usize::from(p.at(TYPE_KW) && word(p, 1));
        if p.nth_at(modifier + 1, AS_KW) { modifier + 2 } else { modifier }
    };
    for _ in 0..before {
        p.bump();
    }
    if import {
        if p.at_identifier() {
            p.bump_node(NAME);
        } else {
            p.error("identifier expected");
            p.bump();
        }
    } else if word(p, 0) {
        p.bump();
    } else {
        p.error("identifier expected");
    }
    m.complete(p, if import { IMPORT_SPECIFIER } else { EXPORT_SPECIFIER });
    true
}

/// `"m"`, or, for recovery from missing quotes, any expression.
fn module_specifier(p: &mut P<'_, '_>) {
    if !p.eat(STRING) {
        exprs::expr(p);
    }
}

fn module_reference(p: &mut P<'_, '_>) {
    if p.at(REQUIRE_KW) && p.nth_at(1, L_PAREN) {
        let m = p.start();
        p.bump();
        p.bump();
        module_specifier(p);
        p.expect(R_PAREN);
        m.complete(p, EXTERNAL_MODULE_REF);
        return;
    }
    let m = p.start();
    if p.at_identifier() {
        p.bump();
    } else {
        p.error_identifier();
    }
    while p.eat(DOT) {
        if p.at_identifier() {
            p.bump();
        } else {
            p.error_identifier();
            break;
        }
    }
    m.complete(p, ENTITY_NAME);
}

/// `with { type: "json" }` or the older `assert { ... }`, on the line of the specifier.
fn import_attributes_opt(p: &mut P<'_, '_>) {
    if !(p.at(WITH_KW) || p.at(ASSERT_KW)) || p.newline_before(0) {
        return;
    }
    let m = p.start();
    p.bump();
    import_attributes_body(p);
    m.complete(p, IMPORT_ATTRIBUTES);
}

/// `{ key: value, ... }` of import attributes, where a key is a name or a string.
pub(super) fn import_attributes_body(p: &mut P<'_, '_>) {
    if !p.at(L_BRACE) {
        p.error("`{` expected");
        return;
    }
    p.comma_list(L_BRACE, R_BRACE, |p| {
        if !p.at_identifier_or_keyword() && !p.at(STRING) {
            return false;
        }
        let m = p.start();
        p.bump();
        p.expect(COLON);
        exprs::assign_allow_in(p);
        m.complete(p, IMPORT_ATTRIBUTE);
        true
    });
}

/// `export { ... }`, `export * from "m"` and the like, after `export`.
fn export_decl(p: &mut P<'_, '_>, m: Marker) {
    p.eat(TYPE_KW);
    let mut has_specifier = false;
    if p.eat(STAR) {
        if p.at(AS_KW) {
            let namespace = p.start();
            p.bump();
            if p.at_identifier_or_keyword() || p.at(STRING) {
                p.bump();
            } else {
                p.error("identifier expected");
            }
            namespace.complete(p, NAMESPACE_EXPORT);
        }
        p.expect(FROM_KW);
        module_specifier(p);
        has_specifier = true;
    } else {
        named_specifiers(p, false);
        // `from` is easily forgotten; a string on the same line cannot start a statement.
        if p.at(FROM_KW) || p.at(STRING) && !p.newline_before(0) {
            p.expect(FROM_KW);
            module_specifier(p);
            has_specifier = true;
        }
    }
    if has_specifier {
        import_attributes_opt(p);
    }
    p.semicolon();
    m.complete(p, EXPORT_DECL);
}

/// `export = x` and `export default x`, after `export`.
fn export_assignment(p: &mut P<'_, '_>, m: Marker) {
    p.bump();
    let context = p.context.with(Context::AWAIT, true);
    p.with_context(context, exprs::assign_allow_in);
    p.semicolon();
    m.complete(p, EXPORT_ASSIGNMENT);
}
