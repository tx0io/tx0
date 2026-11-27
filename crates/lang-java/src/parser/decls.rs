//! Compilation units, modules, modifiers, annotations, and the declarations of types and
//! their members.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::{Marker, P, exprs, lookahead, stmts, types};
use crate::kind::*;

pub(super) fn source_file(p: &mut P<'_, '_>) {
    let file = p.pos();
    let mut seen_package = false;
    if p.at(AT) || p.at(PACKAGE_KW) {
        // Annotations before `package` belong to it; otherwise to the first declaration.
        let after = lookahead::skip_annotations(p, file);
        if p.kind_at(after) == PACKAGE_KW {
            package_decl(p);
            seen_package = true;
        }
    }
    // Whether a declaration has been seen; text that is not one does not count.
    let mut first_declaration = true;
    let mut module = false;
    let mut implicit_class = false;
    while !p.at_eof() {
        let before = p.pos();
        // Semicolons are allowed between the imports and the first declaration, but not
        // before an import or a module.
        let mut semicolons = false;
        while first_declaration && p.at(SEMICOLON) {
            p.bump();
            semicolons = true;
        }
        if p.at_eof() {
            break;
        }
        if p.at(IMPORT_KW) {
            if semicolons {
                p.error("extraneous semicolon");
            } else if !first_declaration {
                p.error("imports must come before all declarations");
            }
            import_decl(p);
            continue;
        }
        let m = p.start();
        let modifiers = modifiers(p, Place::Member);
        if module_ahead(p) {
            if semicolons {
                p.error("extraneous semicolon");
            } else if !first_declaration {
                p.error("a module declaration must be the only declaration of its file");
            }
            module_decl(p, m, modifiers);
            module = true;
            first_declaration = false;
            continue;
        }
        if module {
            p.error("end of file expected after the module declaration");
        }
        if at_type_declaration(p) {
            first_declaration = false;
            type_declaration(p, m, modifiers);
        } else if p.at(SEMICOLON) && !modifiers.any {
            m.abandon(p);
            p.bump();
        } else if top_level_member_ahead(p) {
            if seen_package && !implicit_class {
                p.error("a compact source file has no package declaration");
            }
            first_declaration = false;
            implicit_class = true;
            member_rest(p, m, modifiers, &Body::TopLevel);
        } else if stmts::at_definite_statement(p) {
            p.error("class, interface, enum or record expected; statements are not allowed here");
            stmts::statement(p);
            m.complete(p, SyntaxKind::ERROR);
        } else {
            p.error("class, interface, enum or record expected");
            if modifiers.any {
                m.complete(p, SyntaxKind::ERROR);
            } else {
                m.abandon(p);
            }
            if !p.at_eof() && p.pos() == before {
                p.skip_into_error();
            }
        }
        if p.pos() == before {
            p.skip_into_error();
        }
    }
}

/// Whether a module declaration follows: `open`, `module`, a qualified name and `{`.
fn module_ahead(p: &P<'_, '_>) -> bool {
    let mut at = p.pos();
    if p.at(OPEN_KW) {
        at += 1;
    }
    if p.kind_at(at) != MODULE_KW || !NAME_TOKENS.contains(p.kind_at(at + 1)) {
        return false;
    }
    at += 2;
    while p.kind_at(at) == DOT && NAME_TOKENS.contains(p.kind_at(at + 1)) {
        at += 2;
    }
    p.kind_at(at) == L_BRACE
}

/// Whether a method or field of a compact source file follows: a type or `void`, possibly
/// after type parameters, then a name and `(`, `=`, `;` or `,`.
fn top_level_member_ahead(p: &P<'_, '_>) -> bool {
    let mut at = p.pos();
    if p.at(LT) {
        let Some(closer) = p.closer(at).or_else(|| type_params_end(p, at)) else { return false };
        at = lookahead::skip_annotations(p, closer + 1);
    }
    let end = if p.kind_at(at) == VOID_KW {
        at + 1
    } else {
        match lookahead::scan_type(p, at) {
            Some(scan) => scan.end,
            None => return false,
        }
    };
    let next = p.kind_at(end);
    if next == L_PAREN {
        // `Name(` is a constructor without a class, which is reported where it stands.
        return end == at + 1 && NAME_TOKENS.contains(p.kind_at(at));
    }
    NAME_TOKENS.contains(next) && matches!(p.kind_at(end + 1), L_PAREN | EQ | SEMICOLON | COMMA | L_BRACK)
}

/// The `>` that ends type parameters starting at `lt`, for type parameters with bounds
/// such as `<T extends A & B>`, which the lexer does not match.
fn type_params_end(p: &P<'_, '_>, lt: usize) -> Option<usize> {
    let mut depth = 0u32;
    let mut at = lt;
    loop {
        match p.kind_at(at) {
            LT => depth += 1,
            GT => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            AMP | COMMA | DOT | QUESTION | EXTENDS_KW | SUPER_KW | L_BRACK | R_BRACK | AT => {}
            kind if NAME_TOKENS.contains(kind) || PRIMITIVE_TYPES.contains(kind) => {}
            _ => return None,
        }
        at += 1;
    }
}

fn package_decl(p: &mut P<'_, '_>) {
    let m = p.start();
    annotations(p);
    p.expect(PACKAGE_KW);
    qualified_name(p);
    p.expect(SEMICOLON);
    m.complete(p, PACKAGE_DECL);
}

fn import_decl(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.at(STATIC_KW) || p.at(MODULE_KW) && p.nth_at_set(1, NAME_TOKENS) {
        let module = p.at(MODULE_KW);
        p.bump();
        if module {
            qualified_name(p);
            p.expect(SEMICOLON);
            m.complete(p, IMPORT_DECL);
            return;
        }
    }
    let name = p.start();
    name_token(p);
    let mut dots = 0;
    while p.at(DOT) {
        dots += 1;
        if p.nth_at(1, STAR) {
            break;
        }
        p.bump();
        name_token(p);
    }
    name.complete(p, QUALIFIED_NAME);
    if p.at(DOT) {
        p.bump();
        p.bump();
    } else if dots == 0 {
        p.error("`.` expected");
    }
    p.expect(SEMICOLON);
    m.complete(p, IMPORT_DECL);
}

/// A qualified name: names separated by `.`.
pub(super) fn qualified_name(p: &mut P<'_, '_>) {
    let m = p.start();
    name_token(p);
    while p.at(DOT) && p.nth_at_set(1, NAME_TOKENS.union(RESERVED_WORDS)) {
        p.bump();
        name_token(p);
    }
    m.complete(p, QUALIFIED_NAME);
}

/// A name as a bare token: an identifier or a contextual keyword.
pub(super) fn name_token(p: &mut P<'_, '_>) {
    if p.at_set(NAME_TOKENS) {
        p.bump();
    } else {
        error_identifier(p);
    }
}

fn error_identifier(p: &mut P<'_, '_>) {
    if p.at(UNDERSCORE) {
        p.error("`_` is a keyword and cannot be used as an identifier");
        p.bump();
    } else if p.at_set(RESERVED_WORDS) {
        p.error("identifier expected; this is a reserved word");
        if !p.at_set(TokenSet::new(&[L_BRACE, R_BRACE, SEMICOLON])) {
            p.bump();
        }
    } else {
        p.error("identifier expected");
    }
}

/// A declared name in a `NAME` node. With `underscore`, as for local variables and
/// parameters, `_` declares an unnamed variable.
pub(super) fn name(p: &mut P<'_, '_>, underscore: bool) -> bool {
    if p.at_set(NAME_TOKENS) || underscore && p.at(UNDERSCORE) {
        p.bump_node(NAME);
        true
    } else if p.at(UNDERSCORE) {
        p.error("`_` is only allowed for local variables, parameters and patterns");
        p.bump_node(NAME);
        true
    } else {
        error_identifier(p);
        false
    }
}

/// The declared name of a type, which cannot be `var`, `yield` or `record`.
pub(super) fn type_name(p: &mut P<'_, '_>) {
    if p.at_set(TokenSet::new(&[VAR_KW, YIELD_KW, RECORD_KW])) {
        p.error("this name is restricted and cannot name a type");
    }
    name(p, false);
}

fn module_decl(p: &mut P<'_, '_>, m: Marker, modifiers: Modifiers) {
    if modifiers.keywords {
        p.error("modifiers are not allowed on a module declaration");
    }
    p.eat(OPEN_KW);
    p.bump();
    qualified_name(p);
    if p.expect(L_BRACE) {
        while !p.at(R_BRACE) && !p.at_eof() {
            let before = p.pos();
            directive(p);
            if p.pos() == before {
                p.error_and_skip("module directive expected", TokenSet::new(&[R_BRACE]));
            }
        }
        p.expect(R_BRACE);
    }
    m.complete(p, MODULE_DECL);
}

fn directive(p: &mut P<'_, '_>) {
    let m = p.start();
    let kind = match p.current() {
        REQUIRES_KW => {
            p.bump();
            let (mut transitive, mut is_static) = (false, false);
            loop {
                if p.at(TRANSITIVE_KW) && !matches!(p.nth(1), SEMICOLON | DOT) {
                    if transitive {
                        p.error("repeated modifier");
                    }
                    transitive = true;
                } else if p.at(STATIC_KW) {
                    if is_static {
                        p.error("repeated modifier");
                    }
                    is_static = true;
                } else {
                    break;
                }
                p.bump();
            }
            qualified_name(p);
            REQUIRES_DIRECTIVE
        }
        EXPORTS_KW | OPENS_KW => {
            let kind = if p.at(EXPORTS_KW) { EXPORTS_DIRECTIVE } else { OPENS_DIRECTIVE };
            p.bump();
            qualified_name(p);
            if p.eat(TO_KW) {
                qualified_names(p);
            }
            kind
        }
        PROVIDES_KW => {
            p.bump();
            qualified_name(p);
            if p.eat(WITH_KW) {
                qualified_names(p);
            } else {
                p.error("`with` expected");
            }
            PROVIDES_DIRECTIVE
        }
        USES_KW => {
            p.bump();
            qualified_name(p);
            USES_DIRECTIVE
        }
        _ => {
            m.abandon(p);
            return;
        }
    };
    p.expect(SEMICOLON);
    m.complete(p, kind);
}

fn qualified_names(p: &mut P<'_, '_>) {
    qualified_name(p);
    while p.eat(COMMA) {
        qualified_name(p);
    }
}

/// Where modifiers stand, which decides which of them are allowed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// Before a member, a type declaration, or a declaration in a block.
    Member,
    /// Before a parameter or a pattern: `final` and annotations.
    Param,
    /// Before a type parameter or an enum constant: annotations.
    Annotations,
}

/// What a `MODIFIERS` node held.
#[derive(Clone, Copy, Default)]
#[allow(clippy::struct_excessive_bools)]
pub(super) struct Modifiers {
    /// Any modifier or annotation.
    pub(super) any: bool,
    /// Any modifier keyword.
    pub(super) keywords: bool,
    /// A modifier keyword other than `static`.
    pub(super) not_static: bool,
    pub(super) is_static: bool,
    pub(super) sealed: bool,
    /// Any annotation.
    pub(super) annotations: bool,
}

const MODIFIER_KEYWORDS: TokenSet = TokenSet::new(&[
    PUBLIC_KW,
    PROTECTED_KW,
    PRIVATE_KW,
    STATIC_KW,
    ABSTRACT_KW,
    FINAL_KW,
    NATIVE_KW,
    SYNCHRONIZED_KW,
    TRANSIENT_KW,
    VOLATILE_KW,
    STRICTFP_KW,
    DEFAULT_KW,
]);

/// Whether the current token starts a modifier, at `place`.
pub(super) fn at_modifier(p: &P<'_, '_>, place: Place) -> bool {
    match p.current() {
        AT => !p.nth_at(1, INTERFACE_KW),
        FINAL_KW => place != Place::Annotations,
        SEALED_KW => place == Place::Member && lookahead::sealed_modifier_ahead(p, p.pos() + 1, false),
        IDENT => {
            place == Place::Member
                && p.non_sealed_at(p.pos())
                && lookahead::sealed_modifier_ahead(p, p.pos() + 3, false)
        }
        kind => place != Place::Annotations && MODIFIER_KEYWORDS.contains(kind),
    }
}

/// Modifiers and annotations in a `MODIFIERS` node, if there are any.
pub(super) fn modifiers(p: &mut P<'_, '_>, place: Place) -> Modifiers {
    let mut found = Modifiers::default();
    if !at_modifier(p, place) {
        return found;
    }
    let m = p.start();
    // Modifier keywords seen so far, as a bit per kind, to report repeated ones.
    let mut seen = 0u64;
    while at_modifier(p, place) {
        let kind = p.current();
        found.any = true;
        if kind == AT {
            found.annotations = true;
            annotation(p);
            continue;
        }
        let bit = 1u64 << (kind.raw() % 64);
        if seen & bit != 0 {
            p.error("repeated modifier");
        }
        seen |= bit;
        found.keywords = true;
        found.is_static |= kind == STATIC_KW;
        found.not_static |= kind != STATIC_KW;
        found.sealed |= kind == SEALED_KW;
        if place == Place::Param && kind != FINAL_KW {
            p.error("modifier not allowed here");
        }
        if kind == IDENT {
            // `non-sealed`
            p.bump_n(3);
        } else {
            p.bump();
        }
    }
    m.complete(p, MODIFIERS);
    found
}

/// Annotations, each its own node.
pub(super) fn annotations(p: &mut P<'_, '_>) {
    while p.at(AT) && !p.nth_at(1, INTERFACE_KW) {
        annotation(p);
    }
}

pub(super) fn annotation(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    qualified_name(p);
    if p.at(L_PAREN) {
        let args = p.start();
        p.comma_list(L_PAREN, R_PAREN, |p| {
            if p.at_set(NAME_TOKENS) && p.nth_at(1, EQ) {
                let pair = p.start();
                p.bump();
                p.bump();
                element_value(p);
                pair.complete(p, ELEMENT_VALUE_PAIR);
            } else {
                element_value(p);
            }
            true
        });
        args.complete(p, ANNOTATION_ARGS);
    }
    m.complete(p, ANNOTATION);
}

/// The value of an annotation element: an expression, an annotation, or values in braces.
fn element_value(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    match p.current() {
        AT => annotation(p),
        L_BRACE => {
            let m = p.start();
            p.bump();
            if !p.eat(COMMA) {
                while !p.at(R_BRACE) && !p.at_eof() {
                    let before = p.pos();
                    element_value(p);
                    if p.pos() == before || !p.eat(COMMA) {
                        break;
                    }
                }
            }
            p.expect(R_BRACE);
            m.complete(p, ELEMENT_VALUE_ARRAY);
        }
        _ => {
            exprs::conditional_expr(p);
        }
    }
    p.leave();
}

/// The kind of body a member stands in.
pub(super) enum Body<'a> {
    Class {
        name: &'a [u8],
    },
    Interface,
    Enum {
        name: &'a [u8],
    },
    Record {
        name: &'a [u8],
    },
    /// The top level of a compact source file, without a class.
    TopLevel,
}

/// Whether a type declaration starts here, after its modifiers.
pub(super) fn at_type_declaration(p: &P<'_, '_>) -> bool {
    match p.current() {
        CLASS_KW | INTERFACE_KW | ENUM_KW => true,
        AT => p.nth_at(1, INTERFACE_KW),
        RECORD_KW => p.nth_at_set(1, NAME_TOKENS),
        _ => false,
    }
}

/// A class, interface, enum, record or annotation interface, after its modifiers, which
/// `m` precedes.
pub(super) fn type_declaration(p: &mut P<'_, '_>, m: Marker, modifiers: Modifiers) {
    if !p.enter() {
        m.complete(p, SyntaxKind::ERROR);
        return;
    }
    let kind = p.current();
    let at_interface = kind == AT;
    p.bump();
    if at_interface {
        p.bump();
    }
    let name = if p.at_set(NAME_TOKENS) { p.current_text() } else { b"" };
    type_name(p);
    if p.at(LT) {
        if kind == ENUM_KW {
            p.error("an enum cannot be generic");
        }
        types::type_params(p);
    }
    let node = match kind {
        CLASS_KW => {
            if p.at(EXTENDS_KW) {
                let clause = p.start();
                p.bump();
                types::ty(p);
                clause.complete(p, EXTENDS_CLAUSE);
            }
            type_list_clause(p, IMPLEMENTS_KW, IMPLEMENTS_CLAUSE);
            permits_clause(p, modifiers);
            class_body(p, &Body::Class { name });
            CLASS_DECL
        }
        INTERFACE_KW | AT => {
            type_list_clause(p, EXTENDS_KW, EXTENDS_CLAUSE);
            permits_clause(p, modifiers);
            class_body(p, &Body::Interface);
            if at_interface { ANNOTATION_TYPE_DECL } else { INTERFACE_DECL }
        }
        ENUM_KW => {
            type_list_clause(p, IMPLEMENTS_KW, IMPLEMENTS_CLAUSE);
            enum_body(p, name);
            ENUM_DECL
        }
        _ => {
            record_header(p);
            type_list_clause(p, IMPLEMENTS_KW, IMPLEMENTS_CLAUSE);
            class_body(p, &Body::Record { name });
            RECORD_DECL
        }
    };
    m.complete(p, node);
    p.leave();
}

fn type_list_clause(p: &mut P<'_, '_>, keyword: SyntaxKind, kind: SyntaxKind) {
    if !p.at(keyword) {
        return;
    }
    let m = p.start();
    p.bump();
    types::ty(p);
    while p.eat(COMMA) {
        types::ty(p);
    }
    m.complete(p, kind);
}

fn permits_clause(p: &mut P<'_, '_>, modifiers: Modifiers) {
    if p.at(PERMITS_KW) {
        if !modifiers.sealed {
            p.error("a `permits` clause needs a sealed class or interface");
        }
        type_list_clause(p, PERMITS_KW, PERMITS_CLAUSE);
    }
}

fn record_header(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(L_PAREN, R_PAREN, |p| {
        let m = p.start();
        let modifiers = modifiers(p, Place::Member);
        if modifiers.keywords {
            p.error("record components cannot have modifiers");
        }
        let parsed = types::ty(p).is_some();
        varargs_opt(p);
        name(p, false);
        if types::at_dims(p) {
            p.error("record components cannot use the old array syntax");
            types::dims(p);
        }
        m.complete(p, RECORD_COMPONENT);
        parsed
    });
    m.complete(p, RECORD_HEADER);
}

/// `...` after a parameter type, with the annotations before it. Returns whether it was
/// there.
fn varargs_opt(p: &mut P<'_, '_>) -> bool {
    let at = lookahead::skip_annotations(p, p.pos());
    if p.kind_at(at) != DOT3 {
        return false;
    }
    annotations(p);
    p.bump();
    true
}

/// The body of a class, interface, record or annotation interface, in braces.
pub(super) fn class_body(p: &mut P<'_, '_>, body: &Body<'_>) {
    let m = p.start();
    let indent = p.line_indent();
    if p.expect(L_BRACE) {
        members(p, body, indent);
        p.expect(R_BRACE);
    }
    m.complete(p, CLASS_BODY);
}

fn members(p: &mut P<'_, '_>, body: &Body<'_>, indent: u32) {
    let mut indented = false;
    while !p.at(R_BRACE) && !p.at_eof() && !p.at_block_end(indent, &mut indented) {
        let before = p.pos();
        member(p, body);
        if p.pos() == before {
            p.error_and_skip("member declaration expected", TokenSet::new(&[R_BRACE]));
        }
    }
}

fn enum_body(p: &mut P<'_, '_>, enum_name: &[u8]) {
    let m = p.start();
    let indent = p.line_indent();
    if !p.expect(L_BRACE) {
        m.complete(p, ENUM_BODY);
        return;
    }
    let mut after_semicolon = false;
    let mut structural_error = false;
    if p.eat(COMMA) {
        if p.eat(SEMICOLON) {
            after_semicolon = true;
        } else if !p.at(R_BRACE) {
            p.error("`}` or `;` expected");
        }
    }
    let mut indented = false;
    let body = Body::Enum { name: enum_name };
    while !p.at(R_BRACE) && !p.at_eof() && !p.at_block_end(indent, &mut indented) {
        if p.eat(SEMICOLON) {
            after_semicolon = true;
            continue;
        }
        let before = p.pos();
        if enum_constant_ahead(p, enum_name, after_semicolon) {
            if after_semicolon && !structural_error {
                p.error("enum constant not expected here");
                structural_error = true;
            }
            enum_constant(p);
            if !p.at(R_BRACE) && !p.at(SEMICOLON) && !p.at_eof() && !p.eat(COMMA) {
                p.error("`,`, `}` or `;` expected");
            }
        } else {
            if !after_semicolon && !structural_error {
                p.error("enum constant expected here");
                structural_error = true;
            }
            member(p, &body);
        }
        if p.pos() == before {
            p.error_and_skip("enum constant or member expected", TokenSet::new(&[R_BRACE]));
        }
    }
    p.expect(R_BRACE);
    m.complete(p, ENUM_BODY);
}

/// Whether an enum constant follows rather than a member, as the compiler estimates it.
fn enum_constant_ahead(p: &P<'_, '_>, enum_name: &[u8], after_semicolon: bool) -> bool {
    let kind = p.current();
    let record = kind == RECORD_KW && p.nth_at_set(1, NAME_TOKENS);
    if (NAME_TOKENS.contains(kind) || kind == UNDERSCORE)
        && p.current_text() != enum_name
        && !record
        && matches!(p.nth(1), L_PAREN | L_BRACE | COMMA | SEMICOLON)
    {
        return true;
    }
    if record {
        return false;
    }
    if NAME_TOKENS.contains(kind) || matches!(kind, AT | LT | UNDERSCORE) {
        return !after_semicolon;
    }
    false
}

fn enum_constant(p: &mut P<'_, '_>) {
    let m = p.start();
    modifiers(p, Place::Annotations);
    if p.at(LT) {
        types::type_args(p);
    }
    name(p, false);
    if p.at(L_PAREN) {
        exprs::arg_list(p);
    }
    if p.at(L_BRACE) {
        class_body(p, &Body::Class { name: b"" });
    }
    m.complete(p, ENUM_CONSTANT);
}

/// One member of a body: a declaration, an initializer or `;`.
pub(super) fn member(p: &mut P<'_, '_>, body: &Body<'_>) {
    if p.at(SEMICOLON) {
        p.bump();
        return;
    }
    if !p.enter() {
        return;
    }
    let m = p.start();
    let modifiers = modifiers(p, Place::Member);
    if at_type_declaration(p) {
        type_declaration(p, m, modifiers);
    } else if p.at(L_BRACE) && !modifiers.not_static && !modifiers.annotations {
        match body {
            Body::Interface => p.error("initializers are not allowed in interfaces"),
            Body::Record { .. } if !modifiers.is_static => {
                p.error("instance initializers are not allowed in records");
            }
            _ => {}
        }
        stmts::block(p);
        m.complete(p, INITIALIZER);
    } else if stmts::at_definite_statement(p) {
        p.error("statements are not allowed here");
        stmts::statement(p);
        m.complete(p, SyntaxKind::ERROR);
    } else {
        member_rest(p, m, modifiers, body);
    }
    p.leave();
}

/// A method, constructor or field, after its modifiers.
fn member_rest(p: &mut P<'_, '_>, m: Marker, mut found: Modifiers, body: &Body<'_>) {
    let type_params = p.at(LT);
    if type_params {
        types::type_params(p);
        if p.at(AT) {
            let after = modifiers(p, Place::Member);
            found.annotations |= after.annotations;
        }
    }
    let is_void = p.at(VOID_KW);
    let class_name = match body {
        Body::Class { name } | Body::Enum { name } | Body::Record { name } => Some(*name),
        Body::Interface | Body::TopLevel => None,
    };
    let record = matches!(body, Body::Record { .. });
    // A constructor: a name and `(`, or in a record a name and `{`.
    if p.at_set(NAME_TOKENS) && (p.nth_at(1, L_PAREN) || record && matches!(p.nth(1), L_BRACE | THROWS_KW)) {
        if class_name.is_none_or(|name| name != p.current_text()) {
            p.error("invalid method declaration; return type required");
        }
        p.bump_node(NAME);
        if p.at(L_PAREN) {
            param_list(p);
            throws_opt(p);
            stmts::method_body(p);
            m.complete(p, CONSTRUCTOR_DECL);
        } else {
            if p.at(THROWS_KW) {
                p.error("a compact constructor cannot have a throws clause");
                throws_opt(p);
            }
            stmts::method_body(p);
            m.complete(p, COMPACT_CONSTRUCTOR_DECL);
        }
        return;
    }
    if is_void {
        let t = p.start();
        p.bump();
        t.complete(p, PRIMITIVE_TYPE);
    } else if types::ty(p).is_none() {
        m.complete(p, SyntaxKind::ERROR);
        return;
    }
    let variable = p.start();
    let name_ok = name(p, false);
    if p.at(L_PAREN) {
        variable.abandon(p);
        param_list(p);
        if !is_void && types::at_dims(p) {
            types::dims(p);
        }
        throws_opt(p);
        if p.at(L_BRACE) {
            stmts::method_body(p);
        } else {
            if p.at(DEFAULT_KW) {
                let d = p.start();
                p.bump();
                element_value(p);
                d.complete(p, DEFAULT_VALUE);
            }
            p.expect(SEMICOLON);
        }
        m.complete(p, METHOD_DECL);
        return;
    }
    if is_void || type_params || !name_ok {
        variable.abandon(p);
        p.expect(L_PAREN);
        m.complete(p, if name_ok { METHOD_DECL } else { SyntaxKind::ERROR });
        return;
    }
    if record && !found.is_static {
        p.error("records cannot declare instance fields");
    }
    // Fields of interfaces are constants and need an initializer.
    let required = matches!(body, Body::Interface);
    declarator_tail(p, required);
    variable.complete(p, DECLARATOR);
    while p.eat(COMMA) {
        let m = p.start();
        name(p, false);
        declarator_tail(p, required);
        m.complete(p, DECLARATOR);
    }
    p.expect(SEMICOLON);
    m.complete(p, FIELD_DECL);
}

fn throws_opt(p: &mut P<'_, '_>) {
    type_list_clause(p, THROWS_KW, THROWS_CLAUSE);
}

/// Dimensions and an initializer after the name of a field. With `required`, the
/// initializer must be there.
fn declarator_tail(p: &mut P<'_, '_>, required: bool) {
    if types::at_dims(p) {
        types::dims(p);
    }
    if p.eat(EQ) {
        variable_initializer(p);
    } else if required {
        p.error("`=` expected");
    }
}

/// An initializer: an expression or an array initializer.
pub(super) fn variable_initializer(p: &mut P<'_, '_>) {
    if p.at(L_BRACE) {
        exprs::array_init(p);
    } else {
        exprs::expr(p);
    }
}

/// Formal parameters in parentheses.
pub(super) fn param_list(p: &mut P<'_, '_>) {
    let m = p.start();
    let mut first = true;
    let mut varargs_seen = false;
    p.comma_list(L_PAREN, R_PAREN, |p| {
        if varargs_seen {
            p.error("a variable arity parameter must be last");
        }
        let (parsed, varargs) = param(p, first);
        first = false;
        varargs_seen = varargs;
        parsed
    });
    m.complete(p, PARAM_LIST);
}

/// One formal parameter, or the receiver parameter if `receiver_ok`. Returns whether it
/// parsed something and whether it was variable arity.
fn param(p: &mut P<'_, '_>, receiver_ok: bool) -> (bool, bool) {
    let m = p.start();
    modifiers(p, Place::Param);
    if types::ty(p).is_none() {
        m.complete(p, PARAM);
        return (false, false);
    }
    let varargs = varargs_opt(p);
    if let Some(length) = receiver_ahead(p) {
        if !receiver_ok {
            p.error("a receiver parameter must come first");
        }
        if varargs {
            p.error("a receiver parameter cannot be variable arity");
        }
        p.bump_n(length);
        if types::at_dims(p) {
            p.error("a receiver parameter cannot have brackets");
            types::dims(p);
        }
        m.complete(p, RECEIVER_PARAM);
        return (true, varargs);
    }
    variable_name(p);
    if types::at_dims(p) {
        if varargs {
            p.error("variable arity parameters cannot use the old array syntax");
        }
        types::dims(p);
    }
    m.complete(p, PARAM);
    (true, varargs)
}

/// The name of a local variable or parameter, which may be `_`, and the brackets of the old
/// array syntax after it, which `_` does not allow.
pub(super) fn variable_name(p: &mut P<'_, '_>) {
    let underscore = p.at(UNDERSCORE);
    name(p, true);
    if underscore && types::at_dims(p) {
        p.error("`_` cannot be followed by brackets");
    }
}

/// The length of the name of a receiver parameter, `this` or `A.B.this`, if one follows.
fn receiver_ahead(p: &P<'_, '_>) -> Option<usize> {
    let start = p.pos();
    let mut at = start;
    while NAME_TOKENS.contains(p.kind_at(at)) && p.kind_at(at + 1) == DOT {
        at += 2;
    }
    (p.kind_at(at) == THIS_KW).then_some(at + 1 - start)
}

/// Annotations and modifiers before a local declaration, which can be a class or a
/// variable; see [`stmts`].
pub(super) fn local_modifiers(p: &mut P<'_, '_>) -> Modifiers {
    modifiers(p, Place::Member)
}
