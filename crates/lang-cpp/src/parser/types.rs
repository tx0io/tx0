//! Specifiers, classes and enums, attributes, declarators, parameters, template
//! parameters and type names.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::lookahead::{self, Parens, Role, Spec};
use super::names::{self, Ctx, Last};
use super::{Done, Marker, P, decls, exprs};
use crate::kind::*;

/// What the specifiers of a declaration held.
#[derive(Clone, Copy, Debug, Default)]
#[allow(clippy::struct_excessive_bools, reason = "independent facts about the specifiers")]
pub(super) struct Specs {
    /// Anything at all.
    pub(super) any: bool,
    /// A type: a type keyword, a class or enum, a type name, `decltype` or `typeof`.
    pub(super) typed: bool,
    /// `typedef`.
    pub(super) typedef: bool,
    /// `friend`.
    pub(super) friend: bool,
}

/// Declaration specifiers, as a `SPECIFIERS` node if there are any. `spec` says what
/// kind of declarator may follow, which decides what names among them are.
#[allow(clippy::too_many_lines, reason = "one arm per specifier, which reads best in one piece")]
pub(super) fn specifiers(p: &mut P<'_, '_>, spec: Spec) -> Specs {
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
                let n = p.start();
                p.bump();
                p.expect(L_PAREN);
                type_name(p);
                p.expect(R_PAREN);
                n.complete(p, ATOMIC_SPEC);
                specs.typed = true;
            }
            AUTO_KW if specs.typed => {
                // `auto` after a constrained type, as in `std::integral auto x`.
                start(p, &mut m);
                p.bump();
            }
            _ if TYPE_KEYWORDS.contains(kind) => {
                start(p, &mut m);
                p.bump();
                specs.typed = true;
            }
            EXPLICIT_KW if p.nth_at(1, L_PAREN) => {
                start(p, &mut m);
                let n = p.start();
                p.bump();
                p.with_gt(|p| {
                    p.bump();
                    if exprs::expr(p).is_none() {
                        p.error("condition expected");
                    }
                    p.expect(R_PAREN);
                });
                n.complete(p, EXPLICIT_SPEC);
            }
            _ if QUALIFIERS.contains(kind) || STORAGE.contains(kind) => {
                start(p, &mut m);
                specs.typedef |= kind == TYPEDEF_KW;
                specs.friend |= kind == FRIEND_KW;
                p.bump();
            }
            STRUCT_KW | UNION_KW | CLASS_KW => {
                start(p, &mut m);
                body = class_spec(p, specs.friend);
                specs.typed = true;
            }
            ENUM_KW => {
                start(p, &mut m);
                body = enum_spec(p);
                specs.typed = true;
            }
            TYPENAME_KW => {
                start(p, &mut m);
                type_path_after_typename(p);
                specs.typed = true;
            }
            DECLTYPE_KW if specs.typed => break,
            DECLTYPE_KW => {
                start(p, &mut m);
                let qualified = p.closer(p.pos() + 1).is_some_and(|closer| p.kind_at(closer + 1) == COLON2);
                if qualified {
                    type_path(p);
                } else {
                    decltype_spec(p);
                }
                specs.typed = true;
            }
            TYPEOF_KW => {
                start(p, &mut m);
                let n = p.start();
                p.bump();
                paren_expr_or_type(p);
                n.complete(p, TYPEOF_SPEC);
                specs.typed = true;
            }
            ALIGNAS_KW => {
                start(p, &mut m);
                let n = p.start();
                p.bump();
                paren_expr_or_type(p);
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
            IDENT | COLON2 => {
                let at = p.pos();
                let role = if kind == IDENT && after_body && !specs.typedef && attribute_after_body(p, at) {
                    Role::Macro
                } else {
                    lookahead::name_role(p, at, specs.typed, spec)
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

/// Whether the name at `index`, right after the body of a class or enum, is an attribute
/// macro, as in `} __packed;` or `} __aligned(8) x;`.
fn attribute_after_body(p: &P<'_, '_>, index: usize) -> bool {
    if !p.text_at(index).starts_with(b"__") {
        return false;
    }
    let after = match p.kind_at(index + 1) {
        L_PAREN => match p.closer(index + 1) {
            Some(closer) => closer + 1,
            None => return false,
        },
        _ => index + 1,
    };
    matches!(p.kind_at(after), SEMICOLON | IDENT)
}

/// A name among specifiers as a type or a macro. Returns whether it gave a type.
fn named_specifier(p: &mut P<'_, '_>, role: Role, typed: bool) -> bool {
    if role == Role::Type {
        // A name used as the type of a declaration is a type from then on, also where it
        // was used as a variable before, as `Expr` can be in `Expr *Expr`.
        if p.at(IDENT)
            && !lookahead::looks_like_attribute(p, p.pos())
            && matches!(p.nth(1), IDENT | STAR | AMP | AMP2)
        {
            p.add_type(p.pos());
        }
        type_path(p);
        return true;
    }
    if p.at(COLON2) {
        type_path(p);
        return false;
    }
    if p.nth_at(1, L_PAREN) && lookahead::paren_declarator_at(p, p.pos() + 1) {
        // The parenthesis is a declarator, as in `__u8 __user (*p)[4]`.
        p.bump_node(MACRO_SPECIFIER);
    } else {
        macro_specifier(p);
    }
    // A macro that makes a type, as in `STACK_OF(X509) *`.
    !typed && p.at(STAR) && p.prev_kind() == R_PAREN
}

/// A type named by a possibly qualified name, as a `TYPEDEF_NAME`: the identifier itself
/// if it is a plain one, or the `TEMPLATE_ID` or `QUALIFIED_NAME`.
pub(super) fn type_path(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    let plain =
        p.at(IDENT) && !p.nth_at(1, COLON2) && names::template_args_at(p, p.pos(), Ctx::Type).is_none();
    if plain {
        p.bump();
    } else if names::name(p, Ctx::Type, Last::Type).is_none() {
        p.error("type expected");
    }
    if p.at(AUTO_KW) && p.nth(1) != L_PAREN {
        // A constrained placeholder, as in `std::integral auto`.
        p.bump();
    }
    m.complete(p, TYPEDEF_NAME)
}

/// `typename` and a name, as a `TYPEDEF_NAME`.
pub(super) fn type_path_after_typename(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    if names::name(p, Ctx::Type, Last::Type).is_none() {
        p.error("type expected");
    }
    m.complete(p, TYPEDEF_NAME)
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

/// `decltype(...)`, with an expression or `auto`.
pub(super) fn decltype_spec(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    p.with_gt(|p| {
        if p.expect(L_PAREN) {
            if p.at(AUTO_KW) && p.nth_at(1, R_PAREN) {
                p.bump();
            } else if exprs::expr(p).is_none() {
                p.error("expression expected");
            }
            p.expect(R_PAREN);
        }
    });
    m.complete(p, DECLTYPE_SPEC)
}

/// `(` with a type name or an expression, and `)`.
fn paren_expr_or_type(p: &mut P<'_, '_>) {
    let open = p.pos();
    p.with_gt(|p| {
        if !p.expect(L_PAREN) {
            return;
        }
        if lookahead::type_in_parens(p, open, false) {
            type_name(p);
        } else if exprs::expr(p).is_none() {
            p.error("expression expected");
        }
        p.expect(R_PAREN);
    });
}

/// A class, struct or union. Returns whether it has a body.
fn class_spec(p: &mut P<'_, '_>, friend: bool) -> bool {
    let m = p.start();
    p.bump();
    let name = class_head(p);
    if let Some(name) = name
        && (!friend || p.at(L_BRACE) || p.at(COLON))
    {
        p.add_type(name);
        if p.templated_class {
            p.add_template(name);
        }
    }
    p.templated_class = false;
    if p.at(IDENT) && lookahead::is_virt_specifier(p, p.pos()) {
        p.bump_node(VIRT_SPECIFIER);
    }
    if p.at(COLON) && !p.nth_at(1, COLON) {
        base_clause(p);
    }
    let body = p.at(L_BRACE);
    if body {
        let class = name.map_or(&b""[..], |name| p.text_at(name));
        p.classes.push(class);
        member_list(p);
        p.classes.pop();
    } else if name.is_none() {
        p.error("name or `{` expected");
    }
    m.complete(p, CLASS_SPEC);
    body
}

/// Attributes, macros and the name of a class. Returns the token of the name's last
/// identifier, if there is a name.
fn class_head(p: &mut P<'_, '_>) -> Option<usize> {
    loop {
        match p.current() {
            ATTRIBUTE_KW | DECLSPEC_KW | ALIGNAS_KW => {
                if p.at(ALIGNAS_KW) {
                    let n = p.start();
                    p.bump();
                    paren_expr_or_type(p);
                    n.complete(p, ALIGNAS_SPEC);
                } else {
                    attribute_spec(p);
                }
            }
            L_BRACK if p.nth_at(1, L_BRACK) => attribute_spec(p),
            // A macro before the name, as in `class LLVM_ABI Name {` or
            // `struct ABSL_ATTRIBUTE_TRIVIAL_ABI Name : Base`, but not in `struct S f(int)` or
            // `struct S x = {}`, where the second name is a declarator.
            IDENT
                if lookahead::looks_like_attribute(p, p.pos())
                    && (p.nth_at(1, IDENT)
                        && !matches!(p.nth(2), L_PAREN | EQ | COMMA | L_BRACK | R_PAREN)
                        || p.nth_at(1, L_BRACK) && p.nth_at(2, L_BRACK)
                        || p.nth_at(1, L_PAREN) && macro_before_name(p)) =>
            {
                macro_specifier(p);
            }
            IDENT | COLON2 => {
                let scan = names::scan_name(p, p.pos(), Ctx::Type)?;
                let last = scan.last;
                names::name(p, Ctx::Type, Last::Declared);
                // Attributes may also follow the name.
                while p.at(ATTRIBUTE_KW) || p.at(L_BRACK) && p.nth_at(1, L_BRACK) {
                    attribute_spec(p);
                }
                return Some(last);
            }
            _ => return None,
        }
    }
}

/// Whether the macro with arguments at the current token comes before the name of a class.
fn macro_before_name(p: &P<'_, '_>) -> bool {
    p.closer(p.pos() + 1).is_some_and(|closer| p.kind_at(closer + 1) == IDENT)
}

/// `:` and the base classes.
fn base_clause(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    loop {
        let base = p.start();
        loop {
            match p.current() {
                VIRTUAL_KW | PUBLIC_KW | PROTECTED_KW | PRIVATE_KW => p.bump(),
                L_BRACK if p.nth_at(1, L_BRACK) => attribute_spec(p),
                _ => break,
            }
        }
        if matches!(p.current(), IDENT | COLON2 | DECLTYPE_KW) {
            type_path(p);
        } else {
            p.error("base class expected");
        }
        p.eat(DOT3);
        base.complete(p, BASE_SPEC);
        if !p.eat(COMMA) {
            break;
        }
    }
    m.complete(p, BASE_CLAUSE);
}

/// The members of a class, with access specifiers between them.
fn member_list(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    let indent = p.indent(p.pos());
    p.bump();
    let saved = std::mem::replace(&mut p.in_function, 0);
    let no_gt = std::mem::replace(&mut p.no_gt, false);
    while !p.at(R_BRACE) && !p.at_eof() && !p.at_block_end(indent) {
        let before = p.pos();
        member(p);
        if p.pos() == before {
            p.error_and_skip("member declaration expected", TokenSet::EMPTY);
        }
    }
    p.in_function = saved;
    p.no_gt = no_gt;
    p.expect(R_BRACE);
    m.complete(p, MEMBER_LIST);
    p.leave();
}

fn member(p: &mut P<'_, '_>) {
    match p.current() {
        PUBLIC_KW | PROTECTED_KW | PRIVATE_KW
            if p.nth_at(1, COLON) || p.nth_at(1, IDENT) && p.nth_at(2, COLON) =>
        {
            let m = p.start();
            p.bump();
            p.eat(IDENT);
            p.bump();
            m.complete(p, ACCESS_SPEC);
        }
        // Access labels made by macros, as in Qt's `signals:` and `Q_SIGNALS:`.
        IDENT if p.nth_at(1, COLON) && (p.first_on_line(p.pos() + 2) || p.nth_at(2, R_BRACE)) => {
            let m = p.start();
            p.bump_n(2);
            m.complete(p, ACCESS_SPEC);
        }
        _ => decls::item(p, decls::Place::Member),
    }
}

/// An enum. Returns whether it has a body.
fn enum_spec(p: &mut P<'_, '_>) -> bool {
    let m = p.start();
    p.bump();
    if p.at(CLASS_KW) || p.at(STRUCT_KW) {
        p.bump();
    }
    let mut named = false;
    loop {
        match p.current() {
            ATTRIBUTE_KW | DECLSPEC_KW => attribute_spec(p),
            L_BRACK if p.nth_at(1, L_BRACK) => attribute_spec(p),
            IDENT if p.nth_at(1, IDENT) && lookahead::looks_like_attribute(p, p.pos()) => macro_specifier(p),
            IDENT | COLON2 if !named => {
                if let Some(scan) = names::scan_name(p, p.pos(), Ctx::Type) {
                    p.add_type(scan.last);
                }
                names::name(p, Ctx::Type, Last::Declared);
                named = true;
            }
            _ => break,
        }
    }
    if p.at(COLON) {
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

fn enumerator_list(p: &mut P<'_, '_>) {
    let m = p.start();
    let indent = p.indent(p.pos());
    p.bump();
    let no_gt = std::mem::replace(&mut p.no_gt, false);
    while !p.at(R_BRACE) && !p.at_eof() && !p.at_block_end(indent) {
        if p.at(IDENT) {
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
    p.no_gt = no_gt;
    p.expect(R_BRACE);
    m.complete(p, ENUMERATOR_LIST);
}

fn enumerator(p: &mut P<'_, '_>) {
    let m = p.start();
    p.add_value(p.pos());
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
    let no_gt = std::mem::replace(&mut p.no_gt, false);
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
            if p.at(USING_KW) {
                // `[[using gnu: a, b]]`.
                p.bump();
                p.eat(IDENT);
                p.expect(COLON);
            }
            attribute_list(p, R_BRACK);
            p.expect(R_BRACK);
            p.expect(R_BRACK);
        }
    }
    p.no_gt = no_gt;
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
            if p.at(COLON2) {
                p.bump();
                if p.at(IDENT) || KEYWORDS.contains(p.current()) {
                    p.bump();
                } else {
                    p.error("attribute name expected");
                }
            }
            if p.at(L_PAREN) {
                p.token_tree();
            }
            p.eat(DOT3);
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
                p.with_gt(|p| {
                    p.expect(L_PAREN);
                    if exprs::expr(p).is_none() {
                        p.error("name expected");
                    }
                    p.expect(R_PAREN);
                });
                m.complete(p, ASM_LABEL);
            }
            IDENT if lookahead::is_virt_specifier(p, p.pos()) => {
                p.bump_node(VIRT_SPECIFIER);
            }
            IDENT if !p.nth_at(1, COLON2) => macro_specifier(p),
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
    /// The token of the declared name's last identifier.
    pub(super) name: Option<usize>,
    /// It declares a function: the first derivation from the name is a parameter list.
    pub(super) function: bool,
    /// It is the name alone.
    pub(super) plain: bool,
}

/// Where a declarator stands, for the decision between parameters and arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    /// In a function body.
    Block,
    /// Anywhere else.
    Outside,
}

/// A declarator: pointers, references, a name or a parenthesized declarator, and suffixes.
pub(super) fn declarator(p: &mut P<'_, '_>, mode: Mode, scope: Scope) -> Info {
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
            && matches!(p.nth(1), STAR | IDENT | AMP | AMP2)
            && lookahead::looks_like_attribute(p, p.pos())
            && !p.nth_at(1, COLON2)
        {
            macro_specifier(p);
        } else {
            break;
        }
    }
    let info = match p.current() {
        STAR | AMP | AMP2 | DOT3 => {
            let kind = match p.current() {
                STAR => POINTER_DECLARATOR,
                DOT3 => PACK_DECLARATOR,
                _ => REFERENCE_DECLARATOR,
            };
            let m = p.start();
            p.bump();
            pointer_qualifiers(p, mode);
            let inner =
                if at_declarator_start(p, mode) { declarator(p, mode, scope) } else { Info::default() };
            if inner.name.is_none() && mode == Mode::Named && kind != PACK_DECLARATOR {
                p.error("name expected");
            }
            m.complete(p, kind);
            Info { plain: false, ..inner }
        }
        IDENT | COLON2 | DECLTYPE_KW if member_pointer_ahead(p) => {
            let m = p.start();
            names::name(p, Ctx::Type, Last::Type);
            p.expect(COLON2);
            p.expect(STAR);
            pointer_qualifiers(p, mode);
            let inner =
                if at_declarator_start(p, mode) { declarator(p, mode, scope) } else { Info::default() };
            m.complete(p, MEMBER_POINTER_DECLARATOR);
            Info { plain: false, ..inner }
        }
        _ => direct_declarator(p, mode, scope),
    };
    p.leave();
    info
}

/// Whether a pointer to member, `C::*`, starts at the current token.
fn member_pointer_ahead(p: &P<'_, '_>) -> bool {
    names::scan_name(p, p.pos(), Ctx::Type)
        .is_some_and(|scan| p.kind_at(scan.end) == COLON2 && p.kind_at(scan.end + 1) == STAR)
}

/// Whether a declarator, or the rest of one after a `*`, starts at the current token.
fn at_declarator_start(p: &P<'_, '_>, mode: Mode) -> bool {
    match p.current() {
        STAR | AMP | AMP2 | L_PAREN | DOT3 => true,
        L_BRACK => !p.nth_at(1, L_BRACK) || mode != Mode::Abstract,
        IDENT | COLON2 | TILDE | OPERATOR_KW => mode != Mode::Abstract || member_pointer_ahead(p),
        _ => false,
    }
}

/// Qualifiers, attributes and macros after a `*` or a reference.
fn pointer_qualifiers(p: &mut P<'_, '_>, mode: Mode) {
    loop {
        match p.current() {
            kind if QUALIFIERS.contains(kind) => p.bump(),
            ATTRIBUTE_KW | DECLSPEC_KW => attribute_spec(p),
            L_BRACK if p.nth_at(1, L_BRACK) => attribute_spec(p),
            IDENT if lookahead::is_qualifier_macro(p, p.pos()) => macro_specifier(p),
            IDENT if p.nth_at(1, STAR) && lookahead::looks_like_attribute(p, p.pos()) => macro_specifier(p),
            IDENT
                if p.nth_at(1, IDENT)
                    && lookahead::looks_like_attribute(p, p.pos())
                    && !lookahead::looks_like_attribute(p, p.pos() + 1) =>
            {
                macro_specifier(p);
            }
            // A macro at the end of an abstract declarator, as in `(T ** __force)`.
            IDENT
                if mode == Mode::Abstract
                    && lookahead::looks_like_attribute(p, p.pos())
                    && !p.nth_at(1, COLON2) =>
            {
                macro_specifier(p);
            }
            _ => return,
        }
    }
}

#[allow(clippy::too_many_lines, reason = "the core of a declarator and its suffixes belong together")]
fn direct_declarator(p: &mut P<'_, '_>, mode: Mode, scope: Scope) -> Info {
    let mut info = Info::default();
    let mut core = None;
    // The name is that of a destructor, an operator or a conversion, after which
    // parentheses always hold parameters.
    let mut special = false;
    match p.current() {
        IDENT | COLON2 | TILDE | OPERATOR_KW if mode != Mode::Abstract => {
            let scan = names::scan_name(p, p.pos(), Ctx::Type);
            let last = scan.map(|scan| scan.last);
            special = matches!(p.current(), TILDE | OPERATOR_KW)
                || scan.is_some_and(|scan| {
                    p.kind_at(scan.end) == COLON2 && matches!(p.kind_at(scan.end + 1), TILDE | OPERATOR_KW)
                });
            let simple = p.at(IDENT) && !p.nth_at(1, COLON2) && !p.nth_at(1, LT);
            info.name = match p.current() {
                TILDE | OPERATOR_KW => None,
                _ => last,
            };
            info.plain = true;
            let done = names::name(p, Ctx::Type, Last::Declared);
            if done
                .is_some_and(|done| matches!(done.kind(), DESTRUCTOR_NAME | OPERATOR_NAME | CONVERSION_NAME))
                && info.name.is_none()
            {
                info.name = Some(p.pos() - 1);
            }
            let mut done = done;
            // A macro that makes the name, as in `FN(name)(int a)`, where a function cannot
            // return a function, so two parameter lists in a row are not plain C++.
            if simple
                && p.at(L_PAREN)
                && p.closer(p.pos()).is_some_and(|closer| p.kind_at(closer + 1) == L_PAREN)
                && !matches!(p.nth(1), STAR | AMP | R_PAREN)
                && let Some(name) = done
            {
                let m = name.precede(p);
                p.token_tree();
                done = Some(m.complete(p, NAME));
            }
            core = done;
        }
        L_PAREN if paren_declarator_ahead(p, mode) => {
            let m = p.start();
            p.bump();
            while p.at(ATTRIBUTE_KW) || p.at(DECLSPEC_KW) {
                attribute_spec(p);
            }
            // Calling conventions and similar macros, as in `(__stdcall *f)`.
            while p.at(IDENT) && matches!(p.nth(1), STAR | IDENT) && !member_pointer_ahead(p) {
                macro_specifier(p);
            }
            let inner = declarator(p, mode, scope);
            p.expect(R_PAREN);
            info = inner;
            info.plain = false;
            core = Some(m.complete(p, PAREN_DECLARATOR));
        }
        L_BRACK if mode != Mode::Abstract && structured_binding_ahead(p) => {
            let m = p.start();
            p.bump();
            info.name = Some(p.pos());
            loop {
                if p.at(IDENT) {
                    p.add_value(p.pos());
                    p.bump_node(NAME);
                } else {
                    p.error("name expected");
                    break;
                }
                if !p.eat(COMMA) {
                    break;
                }
            }
            p.expect(R_BRACK);
            m.complete(p, STRUCTURED_BINDING);
            return info;
        }
        _ => {
            if mode == Mode::Named {
                p.error("declarator expected");
            }
        }
    }
    // Attributes that appertain to the declared name, as in `int x [[maybe_unused]][4];`.
    if core.is_some() {
        while p.at(L_BRACK) && p.nth_at(1, L_BRACK) {
            attribute_spec(p);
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
                if first && info.plain && mode == Mode::Named && !special {
                    let parens = lookahead::parens_after_declarator(p, p.pos());
                    let args = match parens {
                        Parens::Params => false,
                        Parens::Args => true,
                        Parens::Unknown => scope == Scope::Block,
                    };
                    if args {
                        break;
                    }
                }
                let m = match node {
                    Some(done) => done.precede(p),
                    None => p.start(),
                };
                param_list(p);
                function_suffix(p);
                if first && info.plain {
                    info.function = true;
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

/// Whether `[` starts a structured binding: names separated by commas, then `]` and what
/// follows a declarator.
fn structured_binding_ahead(p: &P<'_, '_>) -> bool {
    let Some(closer) = p.closer(p.pos()) else { return false };
    let mut at = p.pos() + 1;
    while at < closer {
        if p.kind_at(at) != IDENT || !matches!(p.kind_at(at + 1), COMMA | R_BRACK) {
            return false;
        }
        at += 2;
    }
    at > p.pos() + 1 && matches!(p.kind_at(closer + 1), EQ | COLON | L_BRACE | L_PAREN | L_BRACK | SEMICOLON)
}

/// What can follow the parameters of a function declarator: qualifiers, references,
/// exception specifications, attributes, a trailing return type, `override` and `final`,
/// and a requires clause.
fn function_suffix(p: &mut P<'_, '_>) {
    loop {
        match p.current() {
            kind if QUALIFIERS.contains(kind) => p.bump(),
            AMP | AMP2 => p.bump(),
            NOEXCEPT_KW => noexcept_spec(p),
            THROW_KW if p.nth_at(1, L_PAREN) => {
                let m = p.start();
                p.bump();
                p.token_tree();
                m.complete(p, THROW_SPEC);
            }
            ATTRIBUTE_KW | DECLSPEC_KW => attribute_spec(p),
            L_BRACK if p.nth_at(1, L_BRACK) => attribute_spec(p),
            ARROW => trailing_return(p),
            IDENT if lookahead::is_virt_specifier(p, p.pos()) => {
                p.bump_node(VIRT_SPECIFIER);
            }
            REQUIRES_KW => decls::requires_clause(p),
            _ => return,
        }
    }
}

/// `noexcept`, with a condition in parentheses or without.
pub(super) fn noexcept_spec(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.at(L_PAREN) {
        p.with_gt(|p| {
            p.bump();
            if exprs::expr(p).is_none() {
                p.error("condition expected");
            }
            p.expect(R_PAREN);
        });
    }
    m.complete(p, NOEXCEPT_SPEC);
}

/// `->` and a type.
pub(super) fn trailing_return(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    type_name(p);
    m.complete(p, TRAILING_RETURN);
}

/// Whether `(` in a declarator starts a parenthesized declarator rather than the
/// parameters of an abstract function declarator.
fn paren_declarator_ahead(p: &P<'_, '_>, mode: Mode) -> bool {
    match p.nth(1) {
        STAR | AMP | AMP2 | L_PAREN | ATTRIBUTE_KW | DECLSPEC_KW | CARET => true,
        L_BRACK => !p.nth_at(2, L_BRACK),
        IDENT | COLON2 => {
            let at = p.pos() + 1;
            if names::scan_name(p, at, Ctx::Type)
                .is_some_and(|scan| p.kind_at(scan.end) == COLON2 && p.kind_at(scan.end + 1) == STAR)
            {
                return true;
            }
            match mode {
                Mode::Named => true,
                Mode::Either => {
                    !lookahead::is_type_name(p, at) && matches!(p.nth(2), R_PAREN | L_BRACK | L_PAREN)
                }
                Mode::Abstract => matches!(p.nth(2), STAR | IDENT) && lookahead::looks_like_attribute(p, at),
            }
        }
        DOT3 | TILDE | OPERATOR_KW => mode != Mode::Abstract,
        _ => false,
    }
}

fn array_suffix(p: &mut P<'_, '_>) {
    p.bump();
    p.with_gt(|p| {
        while p.at(STATIC_KW) || p.at_set(QUALIFIERS) {
            p.bump();
        }
        if p.at(STAR) && p.nth_at(1, R_BRACK) {
            p.bump();
        } else if !p.at(R_BRACK) && exprs::assign_expr(p).is_none() {
            p.error("size expected");
        }
        p.expect(R_BRACK);
    });
    while p.at(L_BRACK) && p.nth_at(1, L_BRACK) {
        attribute_spec(p);
    }
}

/// A parameter list.
pub(super) fn param_list(p: &mut P<'_, '_>) {
    let macro_args = std::mem::take(&mut p.macro_params);
    let m = p.start();
    p.bump();
    let no_gt = std::mem::replace(&mut p.no_gt, false);
    while !p.at(R_PAREN) && !p.at_eof() {
        let before = p.pos();
        if p.at(DOT3) {
            p.bump();
        } else if macro_args && !lookahead::param_ahead(p) {
            let arg = p.start();
            while !matches!(p.current(), COMMA | R_PAREN) && !p.at_eof() && !p.at(R_BRACE) && !p.at(SEMICOLON)
            {
                p.skip_balanced();
            }
            arg.complete(p, MACRO_ARG);
        } else {
            param(p);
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
    p.no_gt = no_gt;
    p.expect(R_PAREN);
    m.complete(p, PARAM_LIST);
}

/// One parameter, with its default argument.
pub(super) fn param(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.at(IDENT)
        && p.nth_at(1, L_PAREN)
        && lookahead::looks_like_attribute(p, p.pos())
        && p.closer(p.pos() + 1).is_some_and(|closer| matches!(p.kind_at(closer + 1), COMMA | R_PAREN | GT))
    {
        // A macro that makes parameters, as in `f(DECL_PARAMS(size, token), int flags)`.
        macro_specifier(p);
        m.complete(p, PARAM);
        return;
    }
    while p.at(L_BRACK) && p.nth_at(1, L_BRACK) {
        attribute_spec(p);
    }
    p.eat(THIS_KW);
    let specs = specifiers(p, Spec::Param);
    if !specs.any {
        p.error("parameter expected");
    }
    if at_declarator_start(p, Mode::Either) {
        let info = declarator(p, Mode::Either, Scope::Outside);
        if let Some(name) = info.name {
            p.add_value(name);
        }
    }
    post_declarator(p);
    if p.eat(EQ) {
        decls::initializer(p);
    }
    m.complete(p, PARAM);
}

/// A type name: specifiers and an abstract declarator.
pub(super) fn type_name(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    let specs = specifiers(p, Spec::Abstract);
    if !specs.any {
        p.error("type expected");
    }
    if matches!(p.current(), STAR | AMP | AMP2 | L_PAREN | L_BRACK | DOT3)
        && !(p.at(L_BRACK) && p.nth_at(1, L_BRACK))
        || member_pointer_ahead(p)
    {
        // `...` after a type in template arguments is a pack expansion, not part of it.
        if !(p.at(DOT3) && p.no_gt) {
            declarator(p, Mode::Abstract, Scope::Outside);
        }
    }
    m.complete(p, TYPE_NAME);
    p.leave();
}

/// The type of a conversion function: specifiers and pointers or references, without
/// parentheses, which belong to the function.
pub(super) fn conversion_type(p: &mut P<'_, '_>) {
    let m = p.start();
    let specs = specifiers(p, Spec::Abstract);
    if !specs.any {
        p.error("type expected");
    }
    while matches!(p.current(), STAR | AMP | AMP2) {
        let n = p.start();
        p.bump();
        while p.at_set(QUALIFIERS) {
            p.bump();
        }
        n.complete(p, POINTER_DECLARATOR);
    }
    m.complete(p, TYPE_NAME);
}

/// A template parameter list, from `<` to `>`.
pub(super) fn template_param_list(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    let saved = std::mem::replace(&mut p.no_gt, true);
    if p.enter() {
        while !p.at(GT) && !p.at_eof() {
            let before = p.pos();
            template_param(p);
            if p.eat(COMMA) {
                continue;
            }
            if p.at(GT) || p.at_list_stop() {
                break;
            }
            if p.pos() == before {
                p.error_and_skip("template parameter expected", TokenSet::new(&[GT]));
            } else {
                p.error_and_skip("`,` or `>` expected", TokenSet::new(&[GT]));
            }
        }
        p.leave();
    }
    p.no_gt = saved;
    p.expect(GT);
    m.complete(p, TEMPLATE_PARAM_LIST);
}

fn template_param(p: &mut P<'_, '_>) {
    match p.current() {
        TYPENAME_KW | CLASS_KW if matches!(p.nth(1), IDENT | DOT3 | COMMA | GT | EQ) => {
            let m = p.start();
            p.bump();
            type_param_rest(p);
            m.complete(p, TYPE_PARAM);
        }
        TEMPLATE_KW if p.nth_at(1, LT) => {
            let m = p.start();
            p.bump();
            template_param_list(p);
            if p.at(REQUIRES_KW) {
                decls::requires_clause(p);
            }
            if p.at(CLASS_KW) || p.at(TYPENAME_KW) {
                p.bump();
            } else {
                p.error("`class` expected");
            }
            p.eat(DOT3);
            if p.at(IDENT) {
                p.add_template(p.pos());
                p.bump_node(NAME);
            }
            if p.eat(EQ) {
                type_name(p);
            }
            m.complete(p, TEMPLATE_TEMPLATE_PARAM);
        }
        IDENT | COLON2 if constrained_param_ahead(p) => {
            let m = p.start();
            type_path(p);
            type_param_rest(p);
            m.complete(p, TYPE_PARAM);
        }
        _ => param(p),
    }
}

/// `...`, the name and the default of a type parameter.
fn type_param_rest(p: &mut P<'_, '_>) {
    p.eat(DOT3);
    if p.at(IDENT) {
        p.add_type(p.pos());
        p.bump_node(NAME);
    }
    if p.eat(EQ) {
        type_name(p);
    }
}

/// Whether a constrained type parameter starts at the current token, as in
/// `std::integral T` or `Hashable<int> T`: a name that the file declared as a concept, or
/// that is qualified or has template arguments, followed by a name, `...`, `,`, `>` or `=`.
/// A plain name before a name, as in `size_t N`, is the type of a parameter that is not a
/// type, unless it is a known concept.
fn constrained_param_ahead(p: &P<'_, '_>) -> bool {
    let Some(scan) = names::scan_name(p, p.pos(), Ctx::Type) else { return false };
    if !matches!(p.kind_at(scan.end), IDENT | DOT3 | COMMA | GT | EQ) {
        return false;
    }
    let name = p.text_at(scan.last);
    if p.concepts.contains(name) {
        return true;
    }
    // Without a name after it, as in `EnableIf<X> = 0`, the name is the type of a parameter
    // that is not a type.
    matches!(p.kind_at(scan.end), IDENT | DOT3)
        && !lookahead::is_type_name(p, scan.last)
        && (scan.template || scan.qualified && name.first().is_some_and(u8::is_ascii_lowercase))
}
