//! Compilation units, namespaces, types and their members.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::lookahead::Mode;
use super::{Done, Marker, P, exprs, stmts, types};
use crate::kind::contextual::{
    ADD, ALIAS, ALLOWS, ARGLIST, EXTENSION, FILE, GET, GLOBAL, INIT, PARTIAL, REMOVE, REQUIRED, SCOPED, SET,
    WHERE,
};
use crate::kind::*;

/// Where members are declared.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Context {
    /// The compilation unit, where top-level statements may stand.
    Top,
    Namespace,
    Type,
}

pub(super) fn compilation_unit(p: &mut P<'_, '_>) {
    while !p.at_eof() {
        member_or_skip(p, Context::Top);
    }
}

fn member_or_skip(p: &mut P<'_, '_>, cx: Context) {
    let before = p.pos();
    member(p, cx);
    if p.pos() == before {
        p.error_and_skip(
            if cx == Context::Type { "member expected" } else { "declaration expected" },
            TokenSet::EMPTY,
        );
    }
}

/// One member, directive or top-level statement.
fn member(p: &mut P<'_, '_>, cx: Context) {
    if p.at(EXTERN_KW) && p.nth_contextual(1) == ALIAS {
        let m = p.start();
        p.bump_n(2);
        exprs::name(p);
        p.expect(SEMICOLON);
        m.complete(p, EXTERN_ALIAS);
        return;
    }
    if cx != Context::Type && at_using_directive(p) {
        using_directive(p);
        return;
    }
    if cx != Context::Type && p.at(L_BRACK) && at_global_attribute(p) {
        attribute_list(p);
        return;
    }
    if cx == Context::Top && at_global_statement(p) {
        let m = p.start();
        stmts::statement(p);
        m.complete(p, GLOBAL_STMT);
        return;
    }
    if !p.enter() {
        return;
    }
    let m = p.start();
    let modified = modifiers(p);
    if !declaration(p, m) && modified {
        p.error(if cx == Context::Type { "member expected" } else { "declaration expected" });
    }
    p.leave();
}

/// The declaration after the modifiers. Returns false if there is none; `m` is then
/// abandoned.
fn declaration(p: &mut P<'_, '_>, m: Marker) -> bool {
    match p.current() {
        NAMESPACE_KW => {
            namespace(p, m);
            return true;
        }
        CLASS_KW => type_decl(p, m, CLASS_DECL),
        STRUCT_KW => type_decl(p, m, STRUCT_DECL),
        INTERFACE_KW => type_decl(p, m, INTERFACE_DECL),
        ENUM_KW => enum_decl(p, m),
        DELEGATE_KW if !p.nth_at(1, STAR) => delegate_decl(p, m),
        IDENT if p.at_record(p.pos()) => {
            p.bump();
            if p.at(CLASS_KW) || p.at(STRUCT_KW) {
                p.bump();
            }
            type_decl_rest(p, m, RECORD_DECL);
        }
        IDENT if at_extension(p) => {
            p.bump();
            if p.at(LT) {
                type_params(p);
            }
            p.in_extension_receiver = true;
            param_list(p);
            p.in_extension_receiver = false;
            constraints(p);
            if p.at(L_BRACE) {
                type_body(p);
            } else {
                p.expect(L_BRACE);
            }
            m.complete(p, EXTENSION_DECL);
        }
        EVENT_KW => event(p, m),
        TILDE => {
            p.bump();
            exprs::name(p);
            param_list(p);
            body(p);
            m.complete(p, DESTRUCTOR_DECL);
        }
        IMPLICIT_KW | EXPLICIT_KW => {
            p.bump();
            explicit_interface(p);
            p.expect(OPERATOR_KW);
            p.eat(CHECKED_KW);
            types::ty(p, Mode::Decl);
            param_list(p);
            body(p);
            m.complete(p, CONVERSION_DECL);
        }
        IDENT if p.nth_at(1, L_PAREN) => {
            exprs::name(p);
            param_list(p);
            if p.at(COLON) {
                let init = p.start();
                p.bump();
                if p.at(BASE_KW) || p.at(THIS_KW) {
                    p.bump();
                } else {
                    p.error("`base` or `this` expected");
                }
                exprs::arg_list(p);
                init.complete(p, CTOR_INITIALIZER);
            }
            body(p);
            m.complete(p, CONSTRUCTOR_DECL);
        }
        _ if p.scan_type(p.pos(), Mode::Decl).is_some() => typed_member(p, m),
        _ => {
            m.abandon(p);
            return false;
        }
    }
    true
}

/// Whether an extension block starts at the current token: `extension`, type parameters,
/// parameters and a body.
fn at_extension(p: &P<'_, '_>) -> bool {
    if !p.at_contextual(EXTENSION) {
        return false;
    }
    let mut i = p.pos() + 1;
    if p.kind_at(i) == LT {
        let Some(close) = p.closer(i) else { return false };
        i = close + 1;
    }
    if p.kind_at(i) != L_PAREN {
        return false;
    }
    let Some(close) = p.closer(i) else { return false };
    p.kind_at(close + 1) == L_BRACE || p.contextual_at(close + 1) == WHERE
}

/// A member that starts with a type: a field, method, property, indexer or operator.
fn typed_member(p: &mut P<'_, '_>, m: Marker) {
    types::ty(p, Mode::Decl);
    if p.at(IMPLICIT_KW) || p.at(EXPLICIT_KW) {
        // A conversion operator in an interface with a static abstract member, written
        // after its return type is not C#; keep going as for an operator.
        p.bump();
    }
    let explicit = explicit_interface(p);
    match p.current() {
        OPERATOR_KW => {
            p.bump();
            p.eat(CHECKED_KW);
            let mut count = 0;
            while !p.at(L_PAREN) && !p.at_eof() && count < 4 && !p.at(L_BRACE) && !p.at(SEMICOLON) {
                p.bump();
                count += 1;
            }
            if count == 0 {
                p.error("operator expected");
            }
            param_list(p);
            body(p);
            m.complete(p, OPERATOR_DECL);
        }
        THIS_KW => {
            p.bump();
            let params = p.start();
            p.comma_list(L_BRACK, R_BRACK, false, param);
            params.complete(p, BRACKETED_PARAM_LIST);
            property_body(p, false);
            m.complete(p, INDEXER_DECL);
        }
        IDENT => match p.nth(1) {
            L_PAREN | LT => {
                exprs::name(p);
                if p.at(LT) {
                    type_params(p);
                }
                param_list(p);
                constraints(p);
                body(p);
                m.complete(p, METHOD_DECL);
            }
            L_BRACE | FAT_ARROW => {
                exprs::name(p);
                property_body(p, true);
                m.complete(p, PROPERTY_DECL);
            }
            _ if explicit => {
                exprs::name(p);
                p.error("`(` or `{` expected");
                m.complete(p, PROPERTY_DECL);
            }
            _ => {
                declarators(p);
                p.expect(SEMICOLON);
                m.complete(p, FIELD_DECL);
            }
        },
        _ => {
            p.error("name expected");
            m.complete(p, FIELD_DECL);
        }
    }
}

/// `NAMED_TYPE '.'` before the name of a member that implements a member of an interface
/// explicitly, as in `void IDisposable.Dispose()`. Returns whether there was one.
fn explicit_interface(p: &mut P<'_, '_>) -> bool {
    let start = p.pos();
    let mut i = start;
    if p.kind_at(i) == IDENT && p.kind_at(i + 1) == COLON2 {
        i += 2;
    }
    let mut last_dot = None;
    loop {
        if p.kind_at(i) != IDENT {
            break;
        }
        i += 1;
        if p.kind_at(i) == LT {
            match p.closer(i) {
                Some(close) => i = close + 1,
                None => break,
            }
        }
        if p.kind_at(i) == DOT && matches!(p.kind_at(i + 1), IDENT | THIS_KW | OPERATOR_KW) {
            last_dot = Some(i);
            i += 1;
        } else {
            break;
        }
    }
    let Some(last_dot) = last_dot else { return false };
    let m = p.start();
    let ty = p.start();
    if p.nth_at(1, COLON2) {
        p.bump_n(2);
    }
    loop {
        p.expect(IDENT);
        if p.at(LT) {
            types::type_args(p);
        }
        if p.pos() >= last_dot || !p.at(DOT) {
            break;
        }
        p.bump();
    }
    ty.complete(p, NAMED_TYPE);
    p.expect(DOT);
    m.complete(p, EXPLICIT_INTERFACE);
    true
}

/// The accessors of a property or indexer and the initializer of a property, or an
/// expression body.
fn property_body(p: &mut P<'_, '_>, initializer: bool) {
    if p.at(FAT_ARROW) {
        arrow_body(p);
        p.expect(SEMICOLON);
        return;
    }
    accessor_list(p);
    if initializer && p.eat(EQ) {
        var_initializer(p);
        p.expect(SEMICOLON);
    }
}

fn accessor_list(p: &mut P<'_, '_>) {
    let m = p.start();
    let indent = p.line_indent();
    if p.expect(L_BRACE) {
        let mut indented = false;
        while !p.at(R_BRACE) && !p.at_eof() {
            if p.at_block_end(indent, &mut indented) {
                break;
            }
            let accessor = p.start();
            modifiers(p);
            if p.at(IDENT) && matches!(p.nth_contextual(0), GET | SET | INIT | ADD | REMOVE) {
                p.bump();
                body(p);
                accessor.complete(p, ACCESSOR);
            } else {
                accessor.abandon(p);
                p.error_and_skip("accessor expected", TokenSet::new(&[R_BRACE]));
                if p.at(R_BRACE) {
                    break;
                }
            }
        }
        p.expect(R_BRACE);
    }
    m.complete(p, ACCESSOR_LIST);
}

/// `'=>' Expr`.
fn arrow_body(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    exprs::expr(p);
    m.complete(p, ARROW_BODY);
}

/// The body of a method, accessor or local function: a block, an expression body and
/// `;`, or `;` alone.
pub(super) fn body(p: &mut P<'_, '_>) {
    match p.current() {
        L_BRACE => {
            stmts::block(p);
        }
        FAT_ARROW => {
            arrow_body(p);
            p.expect(SEMICOLON);
        }
        _ => {
            p.expect(SEMICOLON);
        }
    }
}

fn event(p: &mut P<'_, '_>, m: Marker) {
    p.bump();
    types::ty(p, Mode::Decl);
    let explicit = explicit_interface(p);
    if explicit || (p.at(IDENT) && p.nth_at(1, L_BRACE)) {
        exprs::name(p);
        accessor_list(p);
        m.complete(p, EVENT_DECL);
    } else {
        declarators(p);
        p.expect(SEMICOLON);
        m.complete(p, EVENT_FIELD_DECL);
    }
}

fn declarators(p: &mut P<'_, '_>) {
    loop {
        var_declarator(p);
        if !p.eat(COMMA) {
            break;
        }
    }
}

/// `NAME BRACKETED_ARG_LIST? ('=' (Expr | INITIALIZER_EXPR))?`.
pub(super) fn var_declarator(p: &mut P<'_, '_>) {
    let m = p.start();
    exprs::name(p);
    if p.at(L_BRACK) {
        exprs::bracketed_args(p);
    }
    if p.eat(EQ) {
        var_initializer(p);
    }
    m.complete(p, VAR_DECLARATOR);
}

fn var_initializer(p: &mut P<'_, '_>) {
    if p.at(L_BRACE) {
        exprs::initializer(p);
    } else if exprs::nested_expr(p).is_none() {
        p.error("expression expected");
    }
}

fn namespace(p: &mut P<'_, '_>, m: Marker) {
    p.bump();
    qualified_name(p);
    if p.eat(SEMICOLON) {
        while !p.at_eof() {
            member_or_skip(p, Context::Namespace);
        }
        m.complete(p, FILE_SCOPED_NAMESPACE_DECL);
        return;
    }
    let body = p.start();
    let indent = p.line_indent();
    if p.expect(L_BRACE) {
        let mut indented = false;
        while !p.at(R_BRACE) && !p.at_eof() {
            if p.at_block_end(indent, &mut indented) {
                break;
            }
            member_or_skip(p, Context::Namespace);
        }
        p.expect(R_BRACE);
    }
    body.complete(p, NAMESPACE_BODY);
    p.eat(SEMICOLON);
    m.complete(p, NAMESPACE_DECL);
}

fn qualified_name(p: &mut P<'_, '_>) {
    let m = p.start();
    p.expect(IDENT);
    while p.at(DOT) && p.nth_at(1, IDENT) {
        p.bump_n(2);
    }
    m.complete(p, QUALIFIED_NAME);
}

fn type_decl(p: &mut P<'_, '_>, m: Marker, kind: SyntaxKind) {
    p.bump();
    type_decl_rest(p, m, kind);
}

fn type_decl_rest(p: &mut P<'_, '_>, m: Marker, kind: SyntaxKind) {
    exprs::name(p);
    if p.at(LT) {
        type_params(p);
    }
    if p.at(L_PAREN) {
        param_list(p);
    }
    if p.at(COLON) {
        base_list(p);
    }
    constraints(p);
    if p.at(L_BRACE) {
        type_body(p);
        p.eat(SEMICOLON);
    } else {
        p.expect(SEMICOLON);
    }
    m.complete(p, kind);
}

fn type_body(p: &mut P<'_, '_>) {
    let m = p.start();
    let indent = p.line_indent();
    p.bump();
    let mut indented = false;
    while !p.at(R_BRACE) && !p.at_eof() {
        if p.at_block_end(indent, &mut indented) {
            break;
        }
        member_or_skip(p, Context::Type);
    }
    p.expect(R_BRACE);
    m.complete(p, TYPE_BODY);
}

fn enum_decl(p: &mut P<'_, '_>, m: Marker) {
    p.bump();
    exprs::name(p);
    if p.at(COLON) {
        base_list(p);
    }
    let body = p.start();
    p.comma_list(L_BRACE, R_BRACE, true, |p| {
        let member = p.start();
        modifiers(p);
        if exprs::name(p).is_none() {
            member.abandon(p);
            return false;
        }
        if p.eat(EQ) {
            exprs::nested_expr(p);
        }
        member.complete(p, ENUM_MEMBER);
        true
    });
    body.complete(p, ENUM_BODY);
    p.eat(SEMICOLON);
    m.complete(p, ENUM_DECL);
}

fn delegate_decl(p: &mut P<'_, '_>, m: Marker) {
    p.bump();
    types::ty(p, Mode::Decl);
    exprs::name(p);
    if p.at(LT) {
        type_params(p);
    }
    param_list(p);
    constraints(p);
    p.expect(SEMICOLON);
    m.complete(p, DELEGATE_DECL);
}

fn base_list(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    loop {
        let base = p.start();
        types::ty(p, Mode::Decl);
        if p.at(L_PAREN) {
            exprs::arg_list(p);
        }
        base.complete(p, BASE_TYPE);
        if !p.eat(COMMA) {
            break;
        }
    }
    m.complete(p, BASE_LIST);
}

/// `'<' TYPE_PARAM (',' TYPE_PARAM)* '>'`.
pub(super) fn type_params(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(LT, GT, false, |p| {
        let param = p.start();
        while p.at(L_BRACK) {
            attribute_list(p);
        }
        if p.at(IN_KW) || p.at(OUT_KW) {
            p.bump();
        }
        if exprs::name(p).is_none() {
            param.abandon(p);
            return false;
        }
        param.complete(p, TYPE_PARAM);
        true
    });
    m.complete(p, TYPE_PARAMS);
}

/// `where T : ...` clauses.
pub(super) fn constraints(p: &mut P<'_, '_>) {
    while p.at_contextual(WHERE) && p.nth_at(1, IDENT) && p.nth_at(2, COLON) {
        let m = p.start();
        p.bump();
        p.bump_node(NAME_REF);
        p.bump();
        loop {
            let c = p.start();
            match p.current() {
                CLASS_KW => {
                    p.bump();
                    p.eat(QUESTION);
                }
                STRUCT_KW | DEFAULT_KW => p.bump(),
                NEW_KW => {
                    p.bump();
                    p.expect(L_PAREN);
                    p.expect(R_PAREN);
                }
                IDENT if p.at_contextual(ALLOWS) && p.nth_at(1, REF_KW) => {
                    p.bump();
                    p.expect(REF_KW);
                    p.expect(STRUCT_KW);
                }
                _ => {
                    types::ty(p, Mode::Decl);
                }
            }
            c.complete(p, CONSTRAINT);
            if !p.eat(COMMA) {
                break;
            }
        }
        m.complete(p, CONSTRAINT_CLAUSE);
    }
}

/// `'(' (PARAM (',' PARAM)*)? ')'`.
pub(super) fn param_list(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.comma_list(L_PAREN, R_PAREN, false, param);
    m.complete(p, PARAM_LIST)
}

fn param(p: &mut P<'_, '_>) -> bool {
    let before = p.pos();
    let m = p.start();
    if p.at_contextual(ARGLIST) {
        p.bump();
        m.complete(p, PARAM);
        return true;
    }
    let modifiers = p.start();
    let mut any = false;
    loop {
        match p.current() {
            L_BRACK => attribute_list(p),
            THIS_KW | REF_KW | OUT_KW | IN_KW | PARAMS_KW | READONLY_KW => p.bump(),
            IDENT if p.at_contextual(SCOPED) && p.modifier_follows(p.pos() + 1) => p.bump(),
            _ => break,
        }
        any = true;
    }
    if any {
        modifiers.complete(p, MODIFIERS);
    } else {
        modifiers.abandon(p);
    }
    if p.at(IDENT) && matches!(p.nth(1), COMMA | R_PAREN) && !p.in_extension_receiver {
        // A parameter of a lambda, without a type.
        p.bump_node(NAME);
    } else {
        if types::ty(p, Mode::Decl).is_none() && p.pos() == before {
            m.abandon(p);
            return false;
        }
        // The receiver of an extension block may be a type alone, as `extension(int)`.
        if !(p.in_extension_receiver && matches!(p.current(), COMMA | R_PAREN)) {
            exprs::name(p);
        }
        if p.eat(EQ) {
            exprs::nested_expr(p);
        }
    }
    m.complete(p, PARAM);
    true
}

/// Attributes and modifiers before a declaration, in a MODIFIERS node. Returns whether
/// there were any.
fn modifiers(p: &mut P<'_, '_>) -> bool {
    let m = p.start();
    let mut any = false;
    loop {
        match p.current() {
            L_BRACK => attribute_list(p),
            REF_KW if ref_struct_follows(p) => p.bump(),
            kind if MODIFIER_KEYWORDS.contains(kind) || kind == READONLY_KW => p.bump(),
            IDENT if p.contextual_modifier_at(p.pos()) => p.bump(),
            _ => break,
        }
        any = true;
    }
    if any {
        m.complete(p, MODIFIERS);
    } else {
        m.abandon(p);
    }
    any
}

/// Whether the `ref` at the current token is a modifier of a struct.
fn ref_struct_follows(p: &P<'_, '_>) -> bool {
    let mut i = p.pos() + 1;
    while p.kind_at(i) == READONLY_KW || (p.kind_at(i) == IDENT && p.contextual_at(i) == PARTIAL) {
        i += 1;
    }
    p.kind_at(i) == STRUCT_KW
}

/// `'[' (target ':')? ATTRIBUTE (',' ATTRIBUTE)* ','? ']'`.
pub(super) fn attribute_list(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.nth_at(1, COLON) && !p.at(R_BRACK) && !p.at(COMMA) {
        p.bump_n(2);
    }
    let saved = std::mem::replace(&mut p.no_lambda, false);
    if !p.at(R_BRACK) {
        p.list_until(R_BRACK, true, &mut |p: &mut P<'_, '_>| {
            if !p.at(IDENT) {
                return false;
            }
            let attribute = p.start();
            types::named_type(p, Mode::Decl);
            if p.at(L_PAREN) {
                let args = p.start();
                p.comma_list(L_PAREN, R_PAREN, false, |p| {
                    let arg = p.start();
                    if p.at(IDENT) && matches!(p.nth(1), EQ | COLON) {
                        p.bump_n(2);
                    }
                    let before = p.pos();
                    exprs::nested_expr(p);
                    if p.pos() == before {
                        arg.abandon(p);
                        return false;
                    }
                    arg.complete(p, ATTRIBUTE_ARG);
                    true
                });
                args.complete(p, ATTRIBUTE_ARGS);
            }
            attribute.complete(p, ATTRIBUTE);
            true
        });
    }
    p.no_lambda = saved;
    p.expect(R_BRACK);
    m.complete(p, ATTRIBUTE_LIST);
}

/// Whether the `[` at the current token starts an attribute for the assembly or module.
fn at_global_attribute(p: &P<'_, '_>) -> bool {
    use crate::kind::contextual::{ASSEMBLY, MODULE};
    p.nth_at(1, IDENT) && matches!(p.nth_contextual(1), ASSEMBLY | MODULE) && p.nth_at(2, COLON)
}

/// Whether a `using` directive starts at the current token, rather than a `using`
/// statement or declaration.
fn at_using_directive(p: &P<'_, '_>) -> bool {
    let mut i = p.pos();
    if p.kind_at(i) == IDENT && p.contextual_at(i) == GLOBAL && p.kind_at(i + 1) == USING_KW {
        i += 1;
    }
    if p.kind_at(i) != USING_KW {
        return false;
    }
    match p.kind_at(i + 1) {
        STATIC_KW | UNSAFE_KW => true,
        IDENT if p.kind_at(i + 2) == EQ => true,
        IDENT => p.scan_type(i + 1, Mode::Decl).is_some_and(|ty| p.kind_at(ty.end) == SEMICOLON),
        _ => false,
    }
}

fn using_directive(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.at(IDENT) {
        p.bump();
    }
    p.bump();
    if p.at(STATIC_KW) || p.at(UNSAFE_KW) {
        p.bump();
    }
    if p.at(IDENT) && p.nth_at(1, EQ) {
        p.bump_node(NAME);
        p.bump();
    }
    types::ty(p, Mode::Decl);
    p.expect(SEMICOLON);
    m.complete(p, USING_DIRECTIVE);
}

/// Whether the tokens at the current position are a top-level statement rather than a
/// declaration. Declarations start with a keyword of a type or namespace, or carry a
/// modifier that statements cannot have; local functions and variables can be `static`,
/// `async`, `unsafe` or `const` and have attributes.
fn at_global_statement(p: &P<'_, '_>) -> bool {
    let mut i = p.pos();
    let mut member = false;
    loop {
        match p.kind_at(i) {
            L_BRACK => match p.closer(i) {
                Some(close) => i = close + 1,
                None => return false,
            },
            PUBLIC_KW | PRIVATE_KW | PROTECTED_KW | INTERNAL_KW | ABSTRACT_KW | SEALED_KW | OVERRIDE_KW
            | VIRTUAL_KW | NEW_KW | READONLY_KW | VOLATILE_KW | FIXED_KW => {
                if p.kind_at(i) == NEW_KW && i == p.pos() {
                    // `new Foo().Run();`
                    return true;
                }
                member = true;
                i += 1;
            }
            EXTERN_KW | STATIC_KW | UNSAFE_KW | CONST_KW => i += 1,
            IDENT if p.contextual_modifier_at(i) => {
                if matches!(p.contextual_at(i), PARTIAL | FILE | REQUIRED) {
                    member = true;
                }
                i += 1;
            }
            _ => break,
        }
    }
    match p.kind_at(i) {
        CLASS_KW | STRUCT_KW | INTERFACE_KW | ENUM_KW | NAMESPACE_KW | EVENT_KW => false,
        DELEGATE_KW => matches!(p.kind_at(i + 1), STAR | L_PAREN | L_BRACE),
        REF_KW if p.kind_at(i + 1) == STRUCT_KW => false,
        IDENT if p.at_record(i) => false,
        _ => !member,
    }
}
