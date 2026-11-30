//! Specifiers, struct, union and enum types, attributes, declarators, parameters and type
//! names.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::lookahead::{self, Role};
use super::{Marker, P, decls, exprs};
use crate::kind::*;

/// What the specifiers of a declaration held.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Specs {
    /// Anything at all.
    pub(super) any: bool,
    /// A type: a type keyword, a struct, union or enum, a type name or `typeof`.
    pub(super) typed: bool,
    /// `typedef`.
    pub(super) typedef: bool,
}

/// Declaration specifiers, as a `SPECIFIERS` node if there are any. In a type name,
/// `abstract_only` says that no declarator name can follow, so a name is always a type or
/// a macro.
pub(super) fn specifiers(p: &mut P<'_, '_>, abstract_only: bool) -> Specs {
    let mut specs = Specs::default();
    let mut m: Option<Marker> = None;
    let mut after_body = false;
    loop {
        let kind = p.current();
        if after_body && p.newline_before(p.pos()) && (STORAGE.contains(kind) || TYPE_KEYWORDS.contains(kind))
        {
            // The next declaration, after a body whose `;` is missing.
            break;
        }
        let start = |p: &mut P<'_, '_>, m: &mut Option<Marker>| {
            if m.is_none() {
                *m = Some(p.start());
            }
        };
        let mut body = false;
        match kind {
            ATOMIC_KW if p.nth_at(1, L_PAREN) => {
                start(p, &mut m);
                atomic_spec(p);
                specs.typed = true;
            }
            _ if TYPE_KEYWORDS.contains(kind) => {
                start(p, &mut m);
                p.bump();
                specs.typed = true;
            }
            _ if QUALIFIERS.contains(kind) || STORAGE.contains(kind) => {
                start(p, &mut m);
                specs.typedef |= kind == TYPEDEF_KW;
                p.bump();
            }
            STRUCT_KW | UNION_KW => {
                start(p, &mut m);
                body = struct_spec(p);
                specs.typed = true;
            }
            ENUM_KW => {
                start(p, &mut m);
                body = enum_spec(p);
                specs.typed = true;
            }
            TYPEOF_KW | TYPEOF_UNQUAL_KW => {
                start(p, &mut m);
                typeof_spec(p);
                specs.typed = true;
            }
            BITINT_KW => {
                start(p, &mut m);
                let n = p.start();
                p.bump();
                paren_expr_or_type(p, false);
                n.complete(p, BITINT_SPEC);
                specs.typed = true;
            }
            ALIGNAS_KW => {
                start(p, &mut m);
                let n = p.start();
                p.bump();
                paren_expr_or_type(p, true);
                n.complete(p, ALIGNAS_SPEC);
            }
            ATTRIBUTE_KW | DECLSPEC_KW => {
                start(p, &mut m);
                attribute_spec(p);
            }
            L_BRACK if p.nth_at(1, L_BRACK) => {
                start(p, &mut m);
                attribute_spec(p);
            }
            IDENT => {
                let at = p.pos();
                let role = if after_body && !specs.typedef && lookahead::attribute_after_body(p, at) {
                    Role::Macro
                } else {
                    lookahead::ident_role(p, at, specs.typed, abstract_only)
                };
                if role == Role::Declarator {
                    break;
                }
                start(p, &mut m);
                specs.typed |= named_specifier(p, role, specs.typed);
            }
            _ => break,
        }
        after_body = body;
    }
    if let Some(m) = m {
        specs.any = true;
        m.complete(p, SPECIFIERS);
    }
    specs
}

/// A name among specifiers as a type or a macro. Returns whether it gave a type.
fn named_specifier(p: &mut P<'_, '_>, role: Role, typed: bool) -> bool {
    if role == Role::Type {
        p.bump_node(TYPEDEF_NAME);
        return true;
    }
    if p.nth_at(1, L_PAREN) && matches!(p.nth(2), STAR | CARET) {
        // The parenthesis is a declarator, as in `__u8 __user (*p)[4]`.
        p.bump_node(MACRO_SPECIFIER);
    } else {
        macro_specifier(p);
    }
    // A macro that makes a type, as in `STACK_OF(X509) *`.
    !typed && p.at(STAR) && p.prev_kind() == R_PAREN
}

/// A name, and the arguments in parentheses after it if any, as a `MACRO_SPECIFIER`.
pub(super) fn macro_specifier(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.at(L_PAREN) {
        p.token_tree();
    }
    m.complete(p, MACRO_SPECIFIER);
}

fn atomic_spec(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    p.expect(L_PAREN);
    type_name(p);
    p.expect(R_PAREN);
    m.complete(p, ATOMIC_SPEC);
}

fn typeof_spec(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    paren_expr_or_type(p, true);
    m.complete(p, TYPEOF_SPEC);
}

/// `(` with a type name or an expression, and `)`. Types are only considered with
/// `types`.
fn paren_expr_or_type(p: &mut P<'_, '_>, types: bool) {
    let open = p.pos();
    if !p.expect(L_PAREN) {
        return;
    }
    if types && lookahead::type_in_parens(p, open, false) {
        type_name(p);
    } else if exprs::expr(p).is_none() {
        p.error("expression expected");
    }
    p.expect(R_PAREN);
}

/// A struct or union type. Returns whether it has a body.
fn struct_spec(p: &mut P<'_, '_>) -> bool {
    let m = p.start();
    let kind = if p.at(STRUCT_KW) { STRUCT_SPEC } else { UNION_SPEC };
    p.bump();
    let named = tag(p);
    let body = p.at(L_BRACE);
    if body {
        field_list(p);
    } else if !named {
        p.error("name or `{` expected");
    }
    m.complete(p, kind);
    body
}

/// Attributes and the tag of a struct, union or enum. Returns whether there is a tag.
fn tag(p: &mut P<'_, '_>) -> bool {
    loop {
        match p.current() {
            ATTRIBUTE_KW | DECLSPEC_KW => attribute_spec(p),
            L_BRACK if p.nth_at(1, L_BRACK) => attribute_spec(p),
            // A macro before the tag, as in `struct __packed name {`.
            IDENT
                if p.nth_at(1, IDENT)
                    && p.nth_at(2, L_BRACE)
                    && lookahead::looks_like_attribute(p, p.pos()) =>
            {
                macro_specifier(p);
            }
            IDENT => {
                p.bump_node(NAME);
                // Attributes may also follow the tag, before the body.
                let attributes_ahead = p.at(ATTRIBUTE_KW) || p.at(L_BRACK) && p.nth_at(1, L_BRACK);
                if attributes_ahead && attributes_then_body(p) {
                    while p.at(ATTRIBUTE_KW) || p.at(L_BRACK) && p.nth_at(1, L_BRACK) {
                        attribute_spec(p);
                    }
                }
                return true;
            }
            _ => return false,
        }
    }
}

/// Whether the attributes at the current token are followed by `{`.
fn attributes_then_body(p: &P<'_, '_>) -> bool {
    let mut at = p.pos();
    loop {
        let open = match p.kind_at(at) {
            ATTRIBUTE_KW => at + 1,
            L_BRACK if p.kind_at(at + 1) == L_BRACK => at,
            kind => return kind == L_BRACE,
        };
        match p.closer(open) {
            Some(closer) => at = closer + 1,
            None => return false,
        }
    }
}

fn field_list(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    let indent = p.indent(p.pos());
    p.bump();
    while !p.at(R_BRACE) && !p.at_eof() && !p.at_block_end(indent) {
        let before = p.pos();
        field(p);
        if p.pos() == before {
            p.error_and_skip("field declaration expected", TokenSet::EMPTY);
        }
    }
    p.expect(R_BRACE);
    m.complete(p, FIELD_LIST);
    p.leave();
}

fn field(p: &mut P<'_, '_>) {
    match p.current() {
        SEMICOLON => p.bump(),
        STATIC_ASSERT_KW => decls::static_assert(p),
        IDENT if decls::macro_invocation_ahead(p) => decls::macro_invocation(p),
        _ => {
            let m = p.start();
            let specs = specifiers(p, false);
            if !specs.any {
                m.abandon(p);
                p.error_and_skip("field declaration expected", TokenSet::new(&[R_BRACE]));
                return;
            }
            if !p.at(SEMICOLON) {
                loop {
                    field_declarator(p);
                    if !p.eat(COMMA) {
                        break;
                    }
                }
            }
            decls::end_declaration(p);
            m.complete(p, FIELD_DECL);
        }
    }
}

fn field_declarator(p: &mut P<'_, '_>) {
    let m = p.start();
    if !p.at(COLON) {
        declarator(p, Mode::Named);
    }
    if p.eat(COLON) && exprs::conditional_expr(p).is_none() {
        p.error("width expected");
    }
    post_declarator(p);
    m.complete(p, FIELD_DECLARATOR);
}

/// An enum type. Returns whether it has a body.
fn enum_spec(p: &mut P<'_, '_>) -> bool {
    let m = p.start();
    p.bump();
    let named = tag(p);
    if p.at(COLON) && enum_base_ahead(p) {
        p.bump();
        type_name(p);
    }
    let body = p.at(L_BRACE);
    if body {
        enumerator_list(p);
    } else if !named {
        p.error("name or `{` expected");
    }
    m.complete(p, ENUM_SPEC);
    body
}

/// Whether the `:` after an enum's tag gives its underlying type, followed by the body,
/// rather than the width of a bit-field.
fn enum_base_ahead(p: &P<'_, '_>) -> bool {
    for at in (p.pos() + 1..).take(8) {
        match p.kind_at(at) {
            L_BRACE => return true,
            IDENT => {}
            kind if TYPE_KEYWORDS.contains(kind) || QUALIFIERS.contains(kind) => {}
            _ => return false,
        }
    }
    false
}

fn enumerator_list(p: &mut P<'_, '_>) {
    let m = p.start();
    let indent = p.indent(p.pos());
    p.bump();
    while !p.at(R_BRACE) && !p.at_eof() && !p.at_block_end(indent) {
        // `false` and `true` were names before C23.
        if matches!(p.current(), IDENT | FALSE_KW | TRUE_KW) {
            enumerator(p);
        } else {
            p.error_and_skip("enumerator expected", TokenSet::new(&[R_BRACE, COMMA, SEMICOLON]));
            if p.at(SEMICOLON) {
                break;
            }
        }
        if !p.eat(COMMA) && !p.at(R_BRACE) {
            // Enumerators made by macros may stand without commas between them.
            if !p.at(IDENT) || !p.first_on_line(p.pos()) {
                p.error("`,` or `}` expected");
                if !p.at(IDENT) {
                    break;
                }
            }
        }
    }
    p.expect(R_BRACE);
    m.complete(p, ENUMERATOR_LIST);
}

fn enumerator(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump_node(NAME);
    if p.at(L_PAREN) {
        p.token_tree();
    }
    while p.at(ATTRIBUTE_KW) || p.at(L_BRACK) && p.nth_at(1, L_BRACK) {
        attribute_spec(p);
    }
    if p.eat(EQ) && exprs::conditional_expr(p).is_none() {
        p.error("value expected");
    }
    m.complete(p, ENUMERATOR);
}

/// `__attribute__((...))`, `[[...]]` or `__declspec(...)`.
pub(super) fn attribute_spec(p: &mut P<'_, '_>) {
    let m = p.start();
    match p.current() {
        DECLSPEC_KW => {
            p.bump();
            if p.at(L_PAREN) {
                p.token_tree();
            } else {
                p.error("`(` expected");
            }
        }
        ATTRIBUTE_KW => {
            p.bump();
            if p.expect(L_PAREN) && p.expect(L_PAREN) {
                attribute_list(p, R_PAREN);
                p.expect(R_PAREN);
            }
            p.expect(R_PAREN);
        }
        _ => {
            p.bump_n(2);
            attribute_list(p, R_BRACK);
            p.expect(R_BRACK);
            p.expect(R_BRACK);
        }
    }
    m.complete(p, ATTRIBUTE_SPEC);
}

fn attribute_list(p: &mut P<'_, '_>, close: SyntaxKind) {
    loop {
        if p.at(COMMA) {
            p.bump();
            continue;
        }
        if p.at(close) || p.at_eof() {
            return;
        }
        if p.at(IDENT) || KEYWORDS.contains(p.current()) {
            let m = p.start();
            p.bump();
            if p.at(COLON) && p.nth_at(1, COLON) {
                p.bump_n(2);
                if p.at(IDENT) || KEYWORDS.contains(p.current()) {
                    p.bump();
                } else {
                    p.error("attribute name expected");
                }
            }
            if p.at(L_PAREN) {
                p.token_tree();
            }
            m.complete(p, ATTRIBUTE);
        } else {
            p.error_and_skip("attribute expected", TokenSet::new(&[R_PAREN, R_BRACK]));
            if p.at(R_PAREN) || p.at(R_BRACK) {
                return;
            }
        }
    }
}

/// Attributes, `asm` labels and macros after a declarator.
pub(super) fn post_declarator(p: &mut P<'_, '_>) {
    loop {
        match p.current() {
            ATTRIBUTE_KW | DECLSPEC_KW => attribute_spec(p),
            L_BRACK if p.nth_at(1, L_BRACK) => attribute_spec(p),
            ASM_KW => {
                let m = p.start();
                p.bump();
                p.expect(L_PAREN);
                if exprs::expr(p).is_none() {
                    p.error("name expected");
                }
                p.expect(R_PAREN);
                m.complete(p, ASM_LABEL);
            }
            IDENT => macro_specifier(p),
            _ => return,
        }
    }
}

/// Whether a declarator must have a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    /// In declarations: a name is required.
    Named,
    /// In parameters: with or without a name.
    Either,
    /// In type names: no name.
    Abstract,
}

/// What a declarator declares.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Info {
    /// The token of the declared name.
    pub(super) name: Option<usize>,
    /// It declares a function: the first derivation from the name is a parameter list.
    pub(super) function: bool,
    /// That parameter list is the identifier list of a K&R definition.
    pub(super) kr: bool,
    /// It is the name alone.
    pub(super) plain: bool,
}

/// A declarator: pointers, a name or a parenthesized declarator, and suffixes.
pub(super) fn declarator(p: &mut P<'_, '_>, mode: Mode) -> Info {
    if !p.enter() {
        return Info::default();
    }
    // Attributes and macros before the declarator, as in the second of
    // `int *a, __rcu **b;`.
    loop {
        if p.at(ATTRIBUTE_KW) {
            attribute_spec(p);
        } else if mode != Mode::Abstract
            && p.at(IDENT)
            && matches!(p.nth(1), STAR | IDENT)
            && lookahead::looks_like_attribute(p, p.pos())
        {
            macro_specifier(p);
        } else {
            break;
        }
    }
    let info = if p.at(STAR) {
        let m = p.start();
        p.bump();
        pointer_qualifiers(p, mode);
        let inner = if at_declarator_start(p, mode) { declarator(p, mode) } else { Info::default() };
        if inner.name.is_none() && mode == Mode::Named {
            p.error("name expected");
        }
        m.complete(p, POINTER_DECLARATOR);
        Info { plain: false, ..inner }
    } else {
        direct_declarator(p, mode)
    };
    p.leave();
    info
}

/// Whether a declarator, or the rest of one after a `*`, starts at the current token.
fn at_declarator_start(p: &P<'_, '_>, mode: Mode) -> bool {
    match p.current() {
        STAR | L_PAREN | L_BRACK => true,
        IDENT => mode != Mode::Abstract,
        _ => false,
    }
}

/// Qualifiers, attributes and macros after a `*`. A name is a macro if a name or a star
/// follows it, as in `char * __user * p`.
fn pointer_qualifiers(p: &mut P<'_, '_>, mode: Mode) {
    loop {
        match p.current() {
            kind if QUALIFIERS.contains(kind) => p.bump(),
            ATTRIBUTE_KW | DECLSPEC_KW => attribute_spec(p),
            L_BRACK if p.nth_at(1, L_BRACK) => attribute_spec(p),
            IDENT if p.nth_at(1, STAR) => macro_specifier(p),
            IDENT if p.nth_at(1, IDENT) && pointer_macro_ahead(p) => macro_specifier(p),
            // A macro with arguments, as in `* __aligned(1) *p`.
            IDENT
                if p.nth_at(1, L_PAREN)
                    && lookahead::looks_like_attribute(p, p.pos())
                    && !lookahead::params_ahead(p, p.pos() + 1)
                    && p.closer(p.pos() + 1)
                        .is_some_and(|closer| matches!(p.kind_at(closer + 1), STAR | IDENT)) =>
            {
                macro_specifier(p);
            }
            // A macro at the end of an abstract declarator, as in `(T ** __force)`.
            IDENT if mode == Mode::Abstract && lookahead::looks_like_attribute(p, p.pos()) => {
                macro_specifier(p);
            }
            _ => return,
        }
    }
}

/// Whether the name after a `*`, followed by another name, is a macro rather than the
/// declared name: it looks like one and the next does not, as in `* __user p` and not
/// `*area __guarded_by(&lock)`, or the next name is that of a function.
fn pointer_macro_ahead(p: &P<'_, '_>) -> bool {
    let at = p.pos();
    lookahead::looks_like_attribute(p, at) || !lookahead::looks_like_attribute(p, at + 1)
}

fn direct_declarator(p: &mut P<'_, '_>, mode: Mode) -> Info {
    let mut info = Info::default();
    let mut core = None;
    match p.current() {
        IDENT if mode != Mode::Abstract => {
            info.name = Some(p.pos());
            info.plain = true;
            let m = p.start();
            p.bump();
            // A macro that makes the name, as in `FN(name)(int a)`, where a function cannot
            // return a function, so two parameter lists in a row are not plain C; or one
            // that makes the whole declarator, as in `_PyCode_DEF(8)`.
            if p.at(L_PAREN)
                && (p.closer(p.pos()).is_some_and(|closer| p.kind_at(closer + 1) == L_PAREN)
                    || matches!(p.nth(1), INT_LITERAL | FLOAT_LITERAL | STRING_LITERAL | CHAR_LITERAL))
            {
                p.token_tree();
            }
            core = Some(m.complete(p, NAME));
        }
        L_PAREN if paren_declarator_ahead(p, mode) => {
            let m = p.start();
            p.bump();
            while p.at(ATTRIBUTE_KW) || p.at(DECLSPEC_KW) {
                attribute_spec(p);
            }
            // Calling conventions and similar macros, as in `(__stdcall *f)`.
            while p.at(IDENT) && matches!(p.nth(1), STAR | IDENT) {
                macro_specifier(p);
            }
            let inner = declarator(p, mode);
            p.expect(R_PAREN);
            info = inner;
            core = Some(m.complete(p, PAREN_DECLARATOR));
        }
        _ => {
            if mode == Mode::Named {
                p.error("declarator expected");
            }
        }
    }
    let mut first = true;
    let mut node = core;
    loop {
        let kind = match p.current() {
            L_BRACK if !p.nth_at(1, L_BRACK) => {
                let m = match node {
                    Some(done) => done.precede(p),
                    None => p.start(),
                };
                array_suffix(p);
                m.complete(p, ARRAY_DECLARATOR)
            }
            L_PAREN => {
                let m = match node {
                    Some(done) => done.precede(p),
                    None => p.start(),
                };
                let kr = param_list(p);
                if first && info.plain {
                    info.function = true;
                    info.kr = kr;
                }
                m.complete(p, FUNCTION_DECLARATOR)
            }
            _ => break,
        };
        info.plain = false;
        first = false;
        node = Some(kind);
    }
    info
}

/// Whether `(` in a declarator starts a parenthesized declarator rather than the
/// parameters of an abstract function declarator.
fn paren_declarator_ahead(p: &P<'_, '_>, mode: Mode) -> bool {
    match p.nth(1) {
        STAR | L_PAREN | ATTRIBUTE_KW | DECLSPEC_KW | CARET => true,
        L_BRACK => !p.nth_at(2, L_BRACK),
        IDENT => match mode {
            Mode::Named => true,
            Mode::Either => {
                !lookahead::is_type_name(p, p.pos() + 1) && matches!(p.nth(2), R_PAREN | L_BRACK | L_PAREN)
            }
            Mode::Abstract => {
                matches!(p.nth(2), STAR | IDENT) && lookahead::looks_like_attribute(p, p.pos() + 1)
            }
        },
        _ => false,
    }
}

fn array_suffix(p: &mut P<'_, '_>) {
    p.bump();
    // A name followed by a name or a number cannot start the size, so it is a macro for a
    // qualifier or for `static`, as Linux's `at_least` in `u8 key[at_least KEY_SIZE]`.
    while p.at(STATIC_KW) || p.at_set(QUALIFIERS) || (p.at(IDENT) && matches!(p.nth(1), IDENT | INT_LITERAL))
    {
        if p.at(IDENT) {
            macro_specifier(p);
        } else {
            p.bump();
        }
    }
    if p.at(STAR) && p.nth_at(1, R_BRACK) {
        p.bump();
    } else if !p.at(R_BRACK) && exprs::assign_expr(p).is_none() {
        p.error("size expected");
    }
    p.expect(R_BRACK);
}

/// A parameter list. Returns whether it is a non-empty identifier list, as in a K&R
/// definition.
fn param_list(p: &mut P<'_, '_>) -> bool {
    let macro_args = std::mem::take(&mut p.macro_params);
    let m = p.start();
    p.bump();
    let mut names = true;
    let mut count = 0;
    while !p.at(R_PAREN) && !p.at_eof() {
        let before = p.pos();
        if p.at(DOT3) {
            p.bump();
            names = false;
        } else if macro_args && !lookahead::param_ahead(p) {
            let arg = p.start();
            while !matches!(p.current(), COMMA | R_PAREN) && !p.at_eof() && !p.at(R_BRACE) && !p.at(SEMICOLON)
            {
                p.skip_balanced();
            }
            arg.complete(p, MACRO_ARG);
            names = false;
            count += 1;
        } else {
            names &= param(p);
            count += 1;
        }
        if p.eat(COMMA) {
            continue;
        }
        if p.at(R_PAREN) || p.at_list_stop() && !p.at_item_start() || p.at(L_BRACE) {
            break;
        }
        if p.pos() == before {
            p.error_and_skip("parameter expected", TokenSet::EMPTY);
        } else {
            p.error_and_skip("`,` or `)` expected", TokenSet::EMPTY);
        }
        if p.at_item_start() {
            break;
        }
    }
    p.expect(R_PAREN);
    m.complete(p, PARAM_LIST);
    names && count > 0
}

/// One parameter. Returns whether it is a bare name, as in an identifier list.
fn param(p: &mut P<'_, '_>) -> bool {
    let m = p.start();
    if p.at(IDENT)
        && p.nth_at(1, L_PAREN)
        && p.closer(p.pos() + 1).is_some_and(|closer| matches!(p.kind_at(closer + 1), COMMA | R_PAREN))
    {
        // A macro that makes parameters, as in `f(DECL_PARAMS(size, token), gfp_t flags)`.
        macro_specifier(p);
        m.complete(p, PARAM);
        return false;
    }
    if p.at(IDENT) && matches!(p.nth(1), COMMA | R_PAREN | L_BRACK) {
        // A name followed by `[` is a type with an abstract array declarator, since a
        // parameter without a type has no brackets.
        if lookahead::is_type_name(p, p.pos()) || p.nth_at(1, L_BRACK) {
            let specifiers = p.start();
            p.bump_node(TYPEDEF_NAME);
            specifiers.complete(p, SPECIFIERS);
            if p.at(L_BRACK) {
                declarator(p, Mode::Abstract);
            }
            post_declarator(p);
            m.complete(p, PARAM);
            return false;
        }
        p.bump_node(NAME);
        m.complete(p, PARAM);
        return true;
    }
    let specs = specifiers(p, false);
    if !specs.any {
        p.error("parameter expected");
    }
    if at_declarator_start(p, Mode::Either) {
        declarator(p, Mode::Either);
    }
    post_declarator(p);
    m.complete(p, PARAM);
    false
}

/// A type name: specifiers and an abstract declarator.
pub(super) fn type_name(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    let specs = specifiers(p, true);
    if !specs.any {
        p.error("type expected");
    }
    if matches!(p.current(), STAR | L_PAREN | L_BRACK) {
        declarator(p, Mode::Abstract);
    }
    m.complete(p, TYPE_NAME);
    p.leave();
}

impl P<'_, '_> {
    /// The kind of the last grammar token consumed.
    pub(super) fn prev_kind(&self) -> SyntaxKind {
        self.pos.checked_sub(1).map_or(SyntaxKind::EOF, |at| self.kind_at(at))
    }
}
