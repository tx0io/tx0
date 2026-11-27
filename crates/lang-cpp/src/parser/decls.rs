//! The translation unit and the items in it: declarations and function definitions,
//! namespaces, using declarations, templates, concepts, linkage specifications, modules,
//! macro invocations, static assertions and initializers.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::lookahead::{self, SPECIFIER_START};
use super::names::{self, Ctx, Last};
use super::types::{self, Mode, Scope};
use super::{Done, P, exprs, stmts};
use crate::kind::*;

pub(super) fn translation_unit(p: &mut P<'_, '_>) {
    while !p.at_eof() {
        let before = p.pos();
        item(p, Place::File);
        if p.pos() == before {
            p.skip_into_error();
        }
    }
    p.flush();
}

/// Where a declaration stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// At namespace scope.
    File,
    /// In the body of a class.
    Member,
    /// In a block.
    Block,
    /// The first clause of a classic `for` loop, which holds no function definition.
    For,
    /// A condition, or the variable of a range `for`, without a `;`.
    Condition,
}

/// An item where declarations stand: at namespace scope, in a class, or in a block for
/// the items that are not statements.
pub(super) fn item(p: &mut P<'_, '_>, place: Place) {
    match p.current() {
        SEMICOLON => p.bump(),
        ASM_KW => stmts::asm_stmt(p),
        STATIC_ASSERT_KW => static_assert(p),
        NAMESPACE_KW => namespace(p),
        INLINE_KW if p.nth_at(1, NAMESPACE_KW) => namespace(p),
        USING_KW => using(p),
        TEMPLATE_KW => template_decl(p, place),
        EXTERN_KW if p.nth_at(1, STRING_LITERAL) => linkage(p, place),
        EXTERN_KW if p.nth_at(1, TEMPLATE_KW) => explicit_instantiation(p, place),
        EXPORT_KW => export(p, place),
        CONCEPT_KW => concept_def(p),
        IDENT if place == Place::File && module_ahead(p) => module_decl(p),
        IDENT if place == Place::File && import_ahead(p) => import_decl(p),
        IDENT if !p.templated && macro_invocation_ahead(p) => macro_invocation(p),
        kind if SPECIFIER_START.contains(kind) || matches!(kind, IDENT | COLON2 | TILDE | OPERATOR_KW) => {
            declaration(p, place);
        }
        L_BRACK if p.nth_at(1, L_BRACK) => {
            if p.closer(p.pos()).is_some_and(|closer| p.kind_at(closer + 1) == USING_KW) {
                using(p);
            } else {
                declaration(p, place);
            }
        }
        _ => {
            p.error("declaration expected");
            skip_to_item(p);
        }
    }
}

/// Wraps tokens up to the start of the next declaration in an ERROR node: a token at the
/// first column that can start one, or the token after a `;` or `}`.
fn skip_to_item(p: &mut P<'_, '_>) {
    let m = p.start();
    loop {
        let kind = p.current();
        p.skip_balanced();
        if p.at_eof() || matches!(kind, SEMICOLON | R_BRACE) || p.at(R_BRACE) {
            break;
        }
        let next = p.current();
        if p.line_start(p.pos())
            && (SPECIFIER_START.contains(next)
                || matches!(next, IDENT | STATIC_ASSERT_KW | NAMESPACE_KW | TEMPLATE_KW | USING_KW))
        {
            break;
        }
    }
    m.complete(p, SyntaxKind::ERROR);
}

/// A declaration, or a function definition where one can stand.
pub(super) fn declaration(p: &mut P<'_, '_>, place: Place) {
    let m = p.start();
    let templated = std::mem::take(&mut p.templated);
    p.templated_class = templated;
    let specs = types::specifiers(p, lookahead::Spec::Named);
    p.templated_class = false;
    if p.at(SEMICOLON) && specs.any && place != Place::Condition {
        p.bump();
        m.complete(p, DECLARATION);
        return;
    }
    let scope = if matches!(place, Place::Block | Place::For | Place::Condition) {
        Scope::Block
    } else {
        Scope::Outside
    };
    let d = p.start();
    if place == Place::Member && p.at(COLON) && specs.typed {
        // An unnamed bit-field, as in `unsigned : 4;`.
        declarator_rest(p, place, types::Info::default());
        d.complete(p, INIT_DECLARATOR);
        end_declaration(p);
        m.complete(p, DECLARATION);
        return;
    }
    p.macro_params = !specs.typed && place == Place::File;
    let info = types::declarator(p, Mode::Named, scope);
    p.macro_params = false;
    record(p, info, specs, templated);
    types::post_declarator(p);
    if info.function && !matches!(place, Place::For | Place::Condition) && function_body_ahead(p) {
        d.abandon(p);
        function_body(p);
        m.complete(p, FUNCTION_DEF);
        return;
    }
    declarator_rest(p, place, info);
    d.complete(p, INIT_DECLARATOR);
    while p.eat(COMMA) {
        let d = p.start();
        let info = types::declarator(p, Mode::Named, scope);
        record(p, info, specs, templated);
        types::post_declarator(p);
        declarator_rest(p, place, info);
        d.complete(p, INIT_DECLARATOR);
    }
    if place != Place::Condition {
        end_declaration(p);
    }
    m.complete(p, DECLARATION);
}

/// Records the name a declarator declares in the parser's tables.
fn record(p: &mut P<'_, '_>, info: types::Info, specs: types::Specs, templated: bool) {
    let Some(name) = info.name else { return };
    if p.kind_at(name) != IDENT {
        return;
    }
    if specs.typedef {
        p.add_type(name);
    } else if templated {
        p.add_template(name);
    } else if !specs.friend {
        p.add_value(name);
    }
}

/// A bit-field width and an initializer after a declarator.
fn declarator_rest(p: &mut P<'_, '_>, place: Place, info: types::Info) {
    if place == Place::Member && p.at(COLON) {
        p.bump();
        if exprs::conditional_expr(p).is_none() {
            p.error("width expected");
        }
    }
    if p.eat(EQ) {
        initializer(p);
    } else if p.at(L_BRACE) && !info.function {
        initializer_list(p);
    } else if p.at(L_PAREN) && !info.function {
        exprs::arg_list(p, false);
    }
}

/// Whether the body of a function definition starts at the current token: `{`, `:` and
/// member initializers, `try`, or `= default` and `= delete`.
fn function_body_ahead(p: &P<'_, '_>) -> bool {
    match p.current() {
        L_BRACE | TRY_KW => true,
        COLON => !p.nth_at(1, COLON),
        EQ => matches!(p.nth(1), DEFAULT_KW | DELETE_KW) && p.nth_at(2, SEMICOLON),
        _ => false,
    }
}

/// The body of a function definition, see [`function_body_ahead`].
fn function_body(p: &mut P<'_, '_>) {
    p.in_function += 1;
    let no_gt = std::mem::replace(&mut p.no_gt, false);
    match p.current() {
        TRY_KW => stmts::try_stmt(p, true),
        EQ => {
            let m = p.start();
            p.bump_n(3);
            m.complete(p, DEFAULT_BODY);
        }
        _ => {
            if p.at(COLON) {
                ctor_initializer(p);
            }
            stmts::compound_stmt(p);
        }
    }
    p.no_gt = no_gt;
    p.in_function -= 1;
}

/// `:` and the initializers of bases and members.
pub(super) fn ctor_initializer(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    loop {
        let init = p.start();
        if names::name(p, Ctx::Type, Last::Type).is_none() {
            p.error("member name expected");
        }
        match p.current() {
            L_PAREN => exprs::arg_list(p, false),
            L_BRACE => {
                initializer_list(p);
            }
            _ => p.error("initializer expected"),
        }
        p.eat(DOT3);
        init.complete(p, MEM_INITIALIZER);
        if !p.eat(COMMA) {
            break;
        }
    }
    m.complete(p, CTOR_INITIALIZER);
}

/// The `;` that ends a declaration. If it is missing, tokens up to it on the same line
/// become an ERROR node.
pub(super) fn end_declaration(p: &mut P<'_, '_>) {
    if p.eat(SEMICOLON) {
        return;
    }
    p.error("`;` expected");
    while !p.at_eof() && !p.at(SEMICOLON) && !p.newline_before(p.pos()) && !p.at_list_stop() && !p.at(L_BRACE)
    {
        p.skip_into_error();
    }
    p.eat(SEMICOLON);
}

/// Whether a macro invocation starts at the current token, where a declaration could:
/// a name that is not a type, with or without arguments, followed by `;` or `}`, or by a
/// line break before what is not the rest of a declaration. A name of the class whose body
/// is open is a constructor instead.
pub(super) fn macro_invocation_ahead(p: &P<'_, '_>) -> bool {
    let at = p.pos();
    if lookahead::is_type_name(p, at) || p.classes.last().is_some_and(|class| *class == p.text_at(at)) {
        return false;
    }
    let after = match p.kind_at(at + 1) {
        L_PAREN => match p.closer(at + 1) {
            Some(closer) => closer + 1,
            None => return false,
        },
        // A macro before what cannot follow specifiers, as in `FMT_EXPORT template <...>`.
        TEMPLATE_KW | NAMESPACE_KW | USING_KW | EXPORT_KW => return lookahead::looks_like_attribute(p, at),
        SEMICOLON | R_BRACE => return true,
        kind if kind == SyntaxKind::EOF => return true,
        // A name alone on its line before another declaration or the end of a list.
        _ => {
            return p.newline_before(at + 1) && (declaration_start_at(p, at + 1) || macro_line_at(p, at + 1));
        }
    };
    match p.kind_at(after) {
        SEMICOLON | R_BRACE => true,
        kind if kind == SyntaxKind::EOF => true,
        // A macro on a line of its own before the declaration it annotates.
        kind if p.newline_before(after)
            && lookahead::looks_like_attribute(p, at)
            && !matches!(kind, L_BRACE | COLON | EQ | COMMA | L_PAREN | L_BRACK | ARROW | DOT) =>
        {
            true
        }
        // Calls on what a macro made, as in `BENCHMARK(f)->Range(1, 8);`.
        ARROW | DOT => p.kind_at(after + 1) == IDENT && p.kind_at(after + 2) == L_PAREN,
        COMMA | EQ | L_BRACK | L_PAREN | L_BRACE | ATTRIBUTE_KW | ASM_KW | COLON | CONST_KW | NOEXCEPT_KW
        | TRY_KW | THROW_KW | VOLATILE_KW | AMP | AMP2 => false,
        IDENT if lookahead::is_virt_specifier(p, after) => false,
        _ => p.newline_before(after),
    }
}

/// Whether a new declaration, or the end of the list, plainly starts at `at`: a specifier
/// keyword, `}`, or a name followed by a name, a star or a reference.
fn declaration_start_at(p: &P<'_, '_>, at: usize) -> bool {
    match p.kind_at(at) {
        IDENT => {
            matches!(p.kind_at(at + 1), IDENT | STAR | AMP | COLON2 | LT)
                && !matches!(p.kind_at(at + 2), L_PAREN)
        }
        R_BRACE | STATIC_ASSERT_KW | NAMESPACE_KW | TEMPLATE_KW | USING_KW | PUBLIC_KW | PRIVATE_KW
        | PROTECTED_KW | TILDE => true,
        kind => SPECIFIER_START.contains(kind) && kind != ATTRIBUTE_KW,
    }
}

/// Whether the line that starts at `at`, after a name alone on its line, starts with what
/// shows that name to be a macro: a keyword, a macro call such as
/// `FOLLY_GNU_DISABLE_WARNING("-Wshadow")`, or another name alone on its line.
fn macro_line_at(p: &P<'_, '_>, at: usize) -> bool {
    match p.kind_at(at) {
        IDENT => {
            p.newline_before(at + 1) && !matches!(p.kind_at(at + 1), SEMICOLON | EQ | L_PAREN | L_BRACK)
                || lookahead::looks_like_attribute(p, at) && !matches!(p.kind_at(at + 1), SEMICOLON | EQ)
        }
        kind => KEYWORDS.contains(kind) && !matches!(kind, OPERATOR_KW | CONST_KW | VOLATILE_KW),
    }
}

pub(super) fn macro_invocation(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.at(L_PAREN) {
        p.token_tree();
    }
    while matches!(p.current(), ARROW | DOT) && p.nth_at(1, IDENT) && p.nth_at(2, L_PAREN) {
        p.bump_n(2);
        p.token_tree();
    }
    p.eat(SEMICOLON);
    m.complete(p, MACRO_INVOCATION);
}

pub(super) fn static_assert(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    p.with_gt(|p| {
        if p.expect(L_PAREN) {
            if exprs::assign_expr(p).is_none() {
                p.error("condition expected");
            }
            if p.eat(COMMA) && exprs::assign_expr(p).is_none() {
                p.error("message expected");
            }
            p.expect(R_PAREN);
        }
    });
    end_declaration(p);
    m.complete(p, STATIC_ASSERT);
}

/// `namespace` with its body, or a namespace alias.
fn namespace(p: &mut P<'_, '_>) {
    let m = p.start();
    p.eat(INLINE_KW);
    p.bump();
    if p.at(IDENT) && p.nth_at(1, EQ) {
        p.bump_node(NAME);
        p.bump();
        if names::name(p, Ctx::Type, Last::Ref).is_none() {
            p.error("namespace name expected");
        }
        end_declaration(p);
        m.complete(p, NAMESPACE_ALIAS);
        return;
    }
    attributes(p);
    if p.at(IDENT) {
        if p.nth_at(1, COLON2) {
            // `a::b::inline c`.
            let name = p.start();
            loop {
                p.eat(INLINE_KW);
                if p.at(IDENT) {
                    p.bump_node(NAME);
                } else {
                    p.error("namespace name expected");
                    break;
                }
                if !p.eat(COLON2) {
                    break;
                }
            }
            name.complete(p, QUALIFIED_NAME);
        } else {
            p.bump_node(NAME);
        }
    }
    attributes(p);
    if p.at(L_BRACE) {
        declaration_list(p, Place::File);
    } else {
        p.error("`{` expected");
    }
    m.complete(p, NAMESPACE_DEF);
}

/// Attributes, of any form, before or after a name.
fn attributes(p: &mut P<'_, '_>) {
    while p.at(ATTRIBUTE_KW) || p.at(DECLSPEC_KW) || p.at(L_BRACK) && p.nth_at(1, L_BRACK) {
        types::attribute_spec(p);
    }
}

/// Items in braces, the body of a namespace, a linkage specification or an export.
fn declaration_list(p: &mut P<'_, '_>, place: Place) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    p.bump();
    let saved = std::mem::replace(&mut p.in_function, 0);
    let classes = std::mem::take(&mut p.classes);
    while !p.at(R_BRACE) && !p.at_eof() {
        let before = p.pos();
        item(p, place);
        if p.pos() == before {
            p.error_and_skip("declaration expected", TokenSet::EMPTY);
        }
    }
    p.classes = classes;
    p.in_function = saved;
    p.expect(R_BRACE);
    m.complete(p, DECLARATION_LIST);
    p.leave();
}

/// `using` and what follows: a using directive, an alias declaration or a using
/// declaration.
pub(super) fn using(p: &mut P<'_, '_>) {
    let templated = std::mem::take(&mut p.templated);
    let m = p.start();
    attributes(p);
    p.bump();
    if p.eat(NAMESPACE_KW) {
        if names::name(p, Ctx::Type, Last::Ref).is_none() {
            p.error("namespace name expected");
        }
        end_declaration(p);
        m.complete(p, USING_DIRECTIVE);
        return;
    }
    let alias = p.at(IDENT)
        && (p.nth_at(1, EQ)
            || matches!(p.nth(1), L_BRACK | ATTRIBUTE_KW)
                && p.closer(p.pos() + if p.nth_at(1, L_BRACK) { 1 } else { 2 })
                    .is_some_and(|closer| p.kind_at(closer + 1) == EQ || p.kind_at(closer + 2) == EQ));
    if alias {
        if templated {
            p.add_template(p.pos());
        } else {
            p.add_type(p.pos());
        }
        p.bump_node(NAME);
        attributes(p);
        p.expect(EQ);
        types::type_name(p);
        end_declaration(p);
        m.complete(p, ALIAS_DECL);
        return;
    }
    if p.at(ENUM_KW) || p.at(TYPENAME_KW) {
        p.bump();
    }
    loop {
        if names::name(p, Ctx::Type, Last::Ref).is_none() {
            p.error("name expected");
            break;
        }
        p.eat(DOT3);
        if !p.eat(COMMA) {
            break;
        }
    }
    // Attribute macros after the names, as in `using std::make_unique ABSL_REFACTOR_INLINE;`.
    while p.at(IDENT) && lookahead::looks_like_attribute(p, p.pos()) {
        types::macro_specifier(p);
    }
    end_declaration(p);
    m.complete(p, USING_DECL);
}

/// `template` with its parameters and the item it declares, or an explicit
/// instantiation.
fn template_decl(p: &mut P<'_, '_>, place: Place) {
    if !p.nth_at(1, LT) {
        explicit_instantiation(p, place);
        return;
    }
    if !p.enter() {
        return;
    }
    let m = p.start();
    p.bump();
    types::template_param_list(p);
    if p.at(REQUIRES_KW) {
        requires_clause(p);
    }
    let before = p.pos();
    p.templated = true;
    if p.at(SEMICOLON) || p.at_eof() || p.at(R_BRACE) {
        p.error("declaration expected");
    } else {
        item(p, place);
    }
    p.templated = false;
    if p.pos() == before && !p.at_eof() {
        p.skip_into_error();
    }
    m.complete(p, TEMPLATE_DECL);
    p.leave();
}

/// `template` without parameters, or `extern template`, and a declaration.
fn explicit_instantiation(p: &mut P<'_, '_>, place: Place) {
    let m = p.start();
    p.eat(EXTERN_KW);
    p.bump();
    declaration(p, place);
    m.complete(p, EXPLICIT_INSTANTIATION);
}

/// `requires` and a constraint, after template parameters or a function declarator.
pub(super) fn requires_clause(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    let saved = std::mem::replace(&mut p.no_brace, true);
    if exprs::constraint(p).is_none() {
        p.error("constraint expected");
    }
    p.no_brace = saved;
    m.complete(p, REQUIRES_CLAUSE);
}

/// `concept`, its name and its constraint.
fn concept_def(p: &mut P<'_, '_>) {
    p.templated = false;
    let m = p.start();
    p.bump();
    if p.at(IDENT) {
        p.add_template(p.pos());
        let name = p.current_text();
        p.concepts.insert(name);
        p.bump_node(NAME);
    } else {
        p.error("name expected");
    }
    attributes(p);
    p.expect(EQ);
    if exprs::assign_expr(p).is_none() {
        p.error("constraint expected");
    }
    end_declaration(p);
    m.complete(p, CONCEPT_DEF);
}

/// `extern "C"` and a declaration or declarations in braces.
fn linkage(p: &mut P<'_, '_>, place: Place) {
    let m = p.start();
    p.bump_n(2);
    if p.at(L_BRACE) {
        declaration_list(p, place);
    } else if !p.at_eof() {
        item(p, place);
    }
    m.complete(p, LINKAGE_SPEC);
}

/// `export` and a module declaration, an import, declarations in braces or one item.
fn export(p: &mut P<'_, '_>, place: Place) {
    if p.is_word(p.pos() + 1, b"module") {
        module_decl(p);
        return;
    }
    if p.is_word(p.pos() + 1, b"import") {
        import_decl(p);
        return;
    }
    let m = p.start();
    p.bump();
    if p.at(L_BRACE) {
        declaration_list(p, place);
    } else if !p.at_eof() {
        item(p, place);
    }
    m.complete(p, EXPORT_DECL);
}

/// Whether a module declaration starts at the current token: `module` first on its line,
/// followed by `;`, `:` or a name.
fn module_ahead(p: &P<'_, '_>) -> bool {
    p.current_text() == b"module"
        && p.first_on_line(p.pos())
        && matches!(p.nth(1), SEMICOLON | COLON | IDENT)
        && !matches!(p.nth(2), IDENT | STAR | AMP | L_PAREN)
}

/// Whether an import starts at the current token: `import` first on its line, followed by
/// a module name, `:`, a header name in angle brackets or a string.
fn import_ahead(p: &P<'_, '_>) -> bool {
    p.current_text() == b"import"
        && p.first_on_line(p.pos())
        && matches!(p.nth(1), IDENT | COLON | LT | STRING_LITERAL)
        && !matches!(p.nth(2), IDENT | STAR | AMP | L_PAREN)
}

fn module_decl(p: &mut P<'_, '_>) {
    let m = p.start();
    p.eat(EXPORT_KW);
    p.bump();
    if p.at(IDENT) {
        module_name(p);
    }
    if p.eat(COLON) {
        if p.at(PRIVATE_KW) {
            p.bump();
        } else {
            module_name(p);
        }
    }
    attributes(p);
    end_declaration(p);
    m.complete(p, MODULE_DECL);
}

fn import_decl(p: &mut P<'_, '_>) {
    let m = p.start();
    p.eat(EXPORT_KW);
    p.bump();
    match p.current() {
        STRING_LITERAL => p.bump(),
        LT => {
            // A header unit: the tokens of the header name up to `>`.
            while !p.at_eof() && !p.at(SEMICOLON) && !p.newline_before(p.pos() + 1) {
                let close = p.at(GT);
                p.bump();
                if close {
                    break;
                }
            }
        }
        COLON => {
            p.bump();
            module_name(p);
        }
        _ => module_name(p),
    }
    attributes(p);
    end_declaration(p);
    m.complete(p, IMPORT_DECL);
}

/// A module name: identifiers joined by dots.
fn module_name(p: &mut P<'_, '_>) {
    loop {
        if !p.eat(IDENT) {
            p.error("module name expected");
            return;
        }
        if !(p.at(DOT) && p.nth_at(1, IDENT)) {
            return;
        }
        p.bump();
    }
}

pub(super) fn initializer(p: &mut P<'_, '_>) {
    if p.at(L_BRACE) {
        initializer_list(p);
    } else if exprs::assign_expr(p).is_none() {
        p.error("initializer expected");
    }
}

pub(super) fn initializer_list(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let m = p.start();
    let indent = p.indent(p.pos());
    p.bump();
    let no_gt = std::mem::replace(&mut p.no_gt, false);
    let no_brace = std::mem::replace(&mut p.no_brace, false);
    while !p.at(R_BRACE) && !p.at_eof() && !p.at_block_end(indent) {
        let before = p.pos();
        init_item(p);
        if p.at(DOT3) {
            p.bump();
        }
        if p.eat(COMMA) {
            continue;
        }
        if p.at(R_BRACE) || p.at(SEMICOLON) && p.newline_before(p.pos()) {
            break;
        }
        if matches!(p.current(), IDENT | L_BRACE)
            && matches!(p.prev_kind(), IDENT | R_PAREN | INT_LITERAL | FLOAT_LITERAL | STRING_LITERAL)
        {
            // Items made by macros may stand without commas between them.
            continue;
        }
        if p.pos() == before {
            p.error_and_skip("initializer expected", TokenSet::new(&[SEMICOLON]));
        } else {
            p.error_and_skip("`,` or `}` expected", TokenSet::new(&[SEMICOLON]));
        }
        if p.at(SEMICOLON) {
            break;
        }
    }
    p.no_gt = no_gt;
    p.no_brace = no_brace;
    p.expect(R_BRACE);
    let done = m.complete(p, INITIALIZER_LIST);
    p.leave();
    Some(done)
}

fn init_item(p: &mut P<'_, '_>) {
    let designated = match p.current() {
        DOT => p.nth_at(1, IDENT),
        // A GNU array designator, rather than a lambda: `[` and an index, then `]` and `=`.
        L_BRACK => p.closer(p.pos()).is_some_and(|closer| p.kind_at(closer + 1) == EQ),
        IDENT => p.nth_at(1, COLON) && !p.nth_at(2, COLON),
        _ => false,
    };
    if !designated {
        initializer(p);
        return;
    }
    let m = p.start();
    if p.at(IDENT) {
        p.bump_node(NAME);
        p.bump();
    } else {
        loop {
            match p.current() {
                DOT if p.nth_at(1, IDENT) => {
                    let d = p.start();
                    p.bump();
                    p.bump_node(NAME);
                    d.complete(p, FIELD_DESIGNATOR);
                }
                L_BRACK => {
                    let d = p.start();
                    p.bump();
                    if exprs::conditional_expr(p).is_none() {
                        p.error("index expected");
                    }
                    if p.eat(DOT3) && exprs::conditional_expr(p).is_none() {
                        p.error("index expected");
                    }
                    p.expect(R_BRACK);
                    d.complete(p, ARRAY_DESIGNATOR);
                }
                _ => break,
            }
        }
        if !p.eat(EQ) && !p.at(L_BRACE) {
            p.error("`=` expected");
        }
    }
    initializer(p);
    m.complete(p, DESIGNATED_INIT);
}
