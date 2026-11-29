//! Declarations: functions, classes, interfaces, traits, enums and their members,
//! constants, parameters and attributes.

use tx0_syntax::TokenSet;

use super::{P, exprs, stmts, types};
use crate::kind::*;

/// The modifiers of declarations and promoted parameters.
const MODIFIER: TokenSet = TokenSet::new(&[
    PUBLIC_KW,
    PROTECTED_KW,
    PRIVATE_KW,
    STATIC_KW,
    ABSTRACT_KW,
    FINAL_KW,
    READONLY_KW,
    VAR_KW,
]);

/// A declared name. Keywords are accepted where PHP accepts them, and for recovery.
pub(super) fn name(p: &mut P<'_, '_>) {
    if p.at_set(NAME_LIKE) {
        p.bump_node(NAME);
    } else {
        p.error("expected a name");
    }
}

/// Whether the identifier at `n` is `enum` starting an enum declaration.
pub(super) fn at_enum(p: &P<'_, '_>, n: usize) -> bool {
    if !p.nth_at(n, IDENT) || !p.nth_at(n + 1, IDENT) {
        return false;
    }
    if n == 0 {
        return p.at_contextual("enum");
    }
    // Further ahead, after attributes, the text is not at hand; `enum` is the only
    // identifier followed by another that can start a statement there.
    true
}

pub(super) fn attributes(p: &mut P<'_, '_>) {
    while p.at(ATTR_OPEN) {
        let m = p.start();
        p.nonempty_comma_list(ATTR_OPEN, R_BRACK, "expected an attribute name", |p| {
            let a = p.start();
            if p.at(QUALIFIED_NAME) || p.at_set(NAME_LIKE) {
                p.bump();
            } else {
                p.error("expected an attribute name");
                a.abandon(p);
                return false;
            }
            if p.at(L_PAREN) {
                exprs::arg_list(p);
            }
            a.complete(p, ATTRIBUTE);
            true
        });
        m.complete(p, ATTRIBUTE_LIST);
    }
}

fn modifiers(p: &mut P<'_, '_>) -> bool {
    if !p.at_set(MODIFIER) {
        return false;
    }
    let m = p.start();
    while p.at_set(MODIFIER) {
        let visibility = matches!(p.current(), PUBLIC_KW | PROTECTED_KW | PRIVATE_KW);
        p.bump();
        // Asymmetric visibility: `private(set)`.
        if visibility && p.at(L_PAREN) && p.nth_at(1, IDENT) && p.nth_at(2, R_PAREN) {
            p.bump();
            p.bump();
            p.bump();
        }
    }
    m.complete(p, MODIFIERS);
    true
}

/// The hooks of a property: `{ get => ...; set { ... } }`.
fn property_hooks(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    while !p.at(R_BRACE) && !p.at_eof() && !p.at_item_start() {
        let before = p.pos();
        let hook = p.start();
        attributes(p);
        modifiers(p);
        p.eat(AMP);
        if p.at_set(NAME_LIKE) {
            p.bump();
        } else {
            p.error("expected `get` or `set`");
        }
        if p.at(L_PAREN) {
            param_list(p);
        }
        if p.eat(FAT_ARROW) {
            exprs::expr(p);
            p.expect_end();
        } else if p.at(L_BRACE) {
            stmts::block(p);
        } else {
            p.expect_end();
        }
        hook.complete(p, PROPERTY_HOOK);
        if p.pos() == before {
            p.error_and_skip("unexpected token", TokenSet::new(&[R_BRACE]));
            if p.pos() == before {
                break;
            }
        }
    }
    p.expect(R_BRACE);
    m.complete(p, PROPERTY_HOOKS);
}

pub(super) fn function_decl(p: &mut P<'_, '_>) {
    let m = p.start();
    attributes(p);
    p.expect(FUNCTION_KW);
    p.eat(AMP);
    name(p);
    param_list(p);
    return_type(p);
    stmts::block(p);
    m.complete(p, FUNCTION_DECL);
}

/// A class, interface, trait or enum declaration.
pub(super) fn type_decl(p: &mut P<'_, '_>) {
    let m = p.start();
    attributes(p);
    modifiers(p);
    let kind = match p.current() {
        CLASS_KW => {
            p.bump();
            name(p);
            if p.at(EXTENDS_KW) {
                type_clause(p, EXTENDS_KW, EXTENDS_CLAUSE);
            }
            if p.at(IMPLEMENTS_KW) {
                type_clause(p, IMPLEMENTS_KW, IMPLEMENTS_CLAUSE);
            }
            CLASS_DECL
        }
        INTERFACE_KW => {
            p.bump();
            name(p);
            if p.at(EXTENDS_KW) {
                type_clause(p, EXTENDS_KW, EXTENDS_CLAUSE);
            }
            INTERFACE_DECL
        }
        TRAIT_KW => {
            p.bump();
            name(p);
            TRAIT_DECL
        }
        IDENT if p.at_contextual("enum") => {
            p.bump();
            name(p);
            if p.eat(COLON) {
                types::type_(p);
            }
            if p.at(IMPLEMENTS_KW) {
                type_clause(p, IMPLEMENTS_KW, IMPLEMENTS_CLAUSE);
            }
            ENUM_DECL
        }
        _ => {
            p.error("expected `class`");
            CLASS_DECL
        }
    };
    class_body(p);
    m.complete(p, kind);
}

/// `extends` or `implements` and a list of type names.
pub(super) fn type_clause(p: &mut P<'_, '_>, keyword: tx0_syntax::SyntaxKind, kind: tx0_syntax::SyntaxKind) {
    let m = p.start();
    p.expect(keyword);
    loop {
        types::named_type(p);
        if !p.eat(COMMA) {
            break;
        }
    }
    m.complete(p, kind);
}

pub(super) fn class_body(p: &mut P<'_, '_>) {
    let m = p.start();
    if !p.expect(L_BRACE) {
        m.abandon(p);
        return;
    }
    loop {
        if p.at(R_BRACE) || p.at_eof() || p.at_item_start() && !p.at(ATTR_OPEN) && !p.at(FUNCTION_KW) {
            break;
        }
        let before = p.pos();
        member(p);
        if p.pos() == before {
            p.error_and_skip("expected a member", TokenSet::EMPTY);
        }
    }
    p.expect(R_BRACE);
    m.complete(p, CLASS_BODY);
}

fn member(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    if p.at(USE_KW) {
        trait_use(p);
        p.leave();
        return;
    }
    let m = p.start();
    attributes(p);
    let modified = modifiers(p);
    let kind = match p.current() {
        FUNCTION_KW => {
            p.bump();
            p.eat(AMP);
            name(p);
            param_list(p);
            return_type(p);
            if p.at(L_BRACE) {
                stmts::block(p);
            } else {
                p.expect_end();
            }
            METHOD_DECL
        }
        CONST_KW => {
            p.bump();
            const_items(p, true);
            CONST_DECL
        }
        CASE_KW => {
            p.bump();
            name(p);
            if p.eat(EQ) {
                exprs::expr(p);
            }
            p.expect_end();
            ENUM_CASE
        }
        VAR_NAME => {
            property_items(p);
            PROPERTY_DECL
        }
        _ if modified && types::at_type_start(p) => {
            types::type_(p);
            property_items(p);
            PROPERTY_DECL
        }
        _ => {
            p.error_and_skip("expected a member", TokenSet::new(&[R_BRACE]));
            m.complete(p, tx0_syntax::SyntaxKind::ERROR);
            p.leave();
            return;
        }
    };
    m.complete(p, kind);
    p.leave();
}

fn property_items(p: &mut P<'_, '_>) {
    loop {
        let item = p.start();
        if p.at(VAR_NAME) {
            p.bump_node(VARIABLE);
        } else {
            p.error("expected a property name");
        }
        if p.eat(EQ) {
            exprs::expr(p);
        }
        let hooked = p.at(L_BRACE);
        if hooked {
            property_hooks(p);
        }
        item.complete(p, PROPERTY_ITEM);
        if hooked {
            return;
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    p.expect_end();
}

/// `const` at the top level or in a namespace.
pub(super) fn const_decl(p: &mut P<'_, '_>) {
    let m = p.start();
    attributes(p);
    p.expect(CONST_KW);
    const_items(p, false);
    m.complete(p, CONST_DECL);
}

/// The constants after `const`, and in classes the type before them.
fn const_items(p: &mut P<'_, '_>, typed: bool) {
    if typed && !(p.at_set(NAME_LIKE) && p.nth_at(1, EQ)) && types::at_type_start(p) {
        types::type_(p);
    }
    loop {
        let item = p.start();
        name(p);
        p.expect(EQ);
        exprs::expr(p);
        item.complete(p, CONST_ITEM);
        if !p.eat(COMMA) {
            break;
        }
    }
    p.expect_end();
}

fn trait_use(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    loop {
        types::named_type(p);
        if !p.eat(COMMA) {
            break;
        }
    }
    if p.at(L_BRACE) {
        p.bump();
        while !p.at(R_BRACE) && !p.at_eof() && !p.at_item_start() {
            let rule = p.start();
            while !p.at(SEMICOLON) && !p.at(R_BRACE) && !p.at_eof() {
                p.bump();
            }
            p.expect(SEMICOLON);
            rule.complete(p, TRAIT_RULE);
        }
        p.expect(R_BRACE);
    } else {
        p.expect_end();
    }
    m.complete(p, TRAIT_USE);
}

pub(super) fn param_list(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(L_PAREN, R_PAREN, param);
    m.complete(p, PARAM_LIST);
}

fn param(p: &mut P<'_, '_>) -> bool {
    let m = p.start();
    attributes(p);
    modifiers(p);
    if !p.at(AMP) && !p.at(DOT3) && !p.at(VAR_NAME) && types::at_type_start(p) {
        types::type_(p);
    }
    p.eat(AMP);
    p.eat(DOT3);
    if p.at(VAR_NAME) {
        p.bump_node(VARIABLE);
    } else {
        p.error("expected a parameter name");
    }
    if p.eat(EQ) {
        exprs::expr(p);
    }
    if p.at(L_BRACE) {
        property_hooks(p);
    }
    m.complete(p, PARAM);
    true
}

pub(super) fn return_type(p: &mut P<'_, '_>) {
    if p.at(COLON) {
        let m = p.start();
        p.bump();
        types::type_(p);
        m.complete(p, RETURN_TYPE);
    }
}

/// `class` after `new`, with attributes and modifiers before it.
pub(super) fn anonymous_class(p: &mut P<'_, '_>) {
    let m = p.start();
    attributes(p);
    modifiers(p);
    p.expect(CLASS_KW);
    if p.at(L_PAREN) {
        exprs::arg_list(p);
    }
    if p.at(EXTENDS_KW) {
        type_clause(p, EXTENDS_KW, EXTENDS_CLAUSE);
    }
    if p.at(IMPLEMENTS_KW) {
        type_clause(p, IMPLEMENTS_KW, IMPLEMENTS_CLAUSE);
    }
    class_body(p);
    m.complete(p, ANON_CLASS);
}
