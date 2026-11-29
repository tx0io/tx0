//! Classes and their members, and the heritage clauses shared with interfaces.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::{Context, Done, Marker, P, decls, exprs, stmts, types};
use crate::kind::*;

/// `class` and what follows it; decorators and modifiers are parsed already into `m`.
pub(super) fn class(p: &mut P<'_, '_>, m: Marker, kind: SyntaxKind) -> Done {
    p.bump();
    let implements_ahead = p.at(IMPLEMENTS_KW) && p.nth_at_set(1, NAME_TOKENS.union(RESERVED_WORDS));
    if p.nth_is_binding_identifier(0) && !implements_ahead {
        p.bump_node(NAME);
    }
    types::type_params_opt(p);
    heritage_clauses(p);
    class_body(p);
    m.complete(p, kind)
}

/// `extends A, B<T>` and `implements C`, in any order and number; which are allowed where
/// is checked later.
pub(super) fn heritage_clauses(p: &mut P<'_, '_>) {
    while p.at(EXTENDS_KW) || p.at(IMPLEMENTS_KW) {
        let m = p.start();
        let kind = if p.at(EXTENDS_KW) { EXTENDS_CLAUSE } else { IMPLEMENTS_CLAUSE };
        p.bump();
        while at_heritage_element(p) {
            let heritage = p.start();
            if let Some(expression) = exprs::lhs(p)
                && expression.kind() == INSTANTIATION_EXPR
            {
                expression.dissolve(p);
            } else if p.at(LT) {
                types::type_args(p);
            }
            heritage.complete(p, HERITAGE_TYPE);
            if !p.eat(COMMA) {
                break;
            }
        }
        m.complete(p, kind);
    }
}

/// Whether a base type starts here. A `{` counts only if `,` or `{` follows its closing
/// brace, so that a class body is not taken for an object literal.
fn at_heritage_element(p: &mut P<'_, '_>) -> bool {
    if p.at(L_BRACE) {
        let closer = p.tokens.closers[p.pos()];
        return closer != u32::MAX
            && matches!(p.stream.get(closer as usize + 1).map(|token| token.kind), Some(COMMA | L_BRACE));
    }
    !p.at(EXTENDS_KW) && !p.at(IMPLEMENTS_KW) && exprs::at_lhs_start(p)
}

fn class_body(p: &mut P<'_, '_>) {
    let m = p.start();
    if !p.expect(L_BRACE) {
        m.complete(p, CLASS_BODY);
        return;
    }
    let mut indented = false;
    while !p.at(R_BRACE) && !p.at_eof() && !p.at_outdented_item(&mut indented) {
        if p.eat(SEMICOLON) {
            continue;
        }
        if at_member_start(p) {
            let before = p.pos();
            member(p);
            if p.pos() != before {
                continue;
            }
        }
        if p.at_list_stop() {
            break;
        }
        p.error_and_skip(
            "unexpected token; a constructor, method, accessor or property was expected",
            TokenSet::EMPTY,
        );
    }
    p.expect(R_BRACE);
    m.complete(p, CLASS_BODY);
}

/// Whether a class member starts here, as the TypeScript compiler judges it.
fn at_member_start(p: &mut P<'_, '_>) -> bool {
    let mut n = 0;
    let mut name = None;
    if p.at(AT) {
        return true;
    }
    while decls::is_modifier_kind(p.nth(n)) {
        let kind = p.nth(n);
        if matches!(
            kind,
            PUBLIC_KW | PRIVATE_KW | PROTECTED_KW | READONLY_KW | STATIC_KW | OVERRIDE_KW | ACCESSOR_KW
        ) {
            return true;
        }
        name = Some(kind);
        n += 1;
    }
    if p.nth_at(n, STAR) {
        return true;
    }
    if decls::is_literal_property_name(p.nth(n)) {
        name = Some(p.nth(n));
        n += 1;
    }
    if p.nth_at(n, L_BRACK) {
        return true;
    }
    let Some(name) = name else { return false };
    if !KEYWORDS.contains(name) || name == GET_KW || name == SET_KW {
        return true;
    }
    matches!(p.nth(n), L_PAREN | LT | BANG | COLON | EQ | QUESTION | SEMICOLON | R_BRACE | SyntaxKind::EOF)
        || p.newline_before(n)
}

fn member(p: &mut P<'_, '_>) {
    let m = p.start();
    let seen = decls::modifiers(p, decls::Modifiers::CLASS_MEMBER);
    if p.at(STATIC_KW) && p.nth_at(1, L_BRACE) {
        p.bump();
        let context = p.context.with(Context::AWAIT, true).with(Context::YIELD, false);
        p.with_context(context, stmts::function_body);
        m.complete(p, STATIC_BLOCK);
        return;
    }
    if let Some(kind) = at_accessor(p) {
        accessor(p, m, kind, false);
        return;
    }
    if at_constructor(p) {
        p.bump();
        types::signature(p, false);
        decls::body(p, false, false, false);
        m.complete(p, CONSTRUCTOR);
        return;
    }
    if at_index_signature(p) {
        index_signature(p, m);
        return;
    }
    if !(decls::is_literal_property_name(p.current()) || p.at(STAR) || p.at(L_BRACK)) {
        p.error("declaration expected");
        m.complete(p, PROPERTY_DECL);
        return;
    }
    let star = p.eat(STAR);
    decls::property_name(p);
    let question = p.eat(QUESTION);
    if star || p.at(L_PAREN) || p.at(LT) {
        method_rest(p, m, star, seen.is_async());
        return;
    }
    if !question && p.at(BANG) && !p.newline_before(0) {
        p.bump();
    }
    types::type_annotation_opt(p);
    if p.eat(EQ) {
        let context =
            p.context.with(Context::YIELD, false).with(Context::AWAIT, false).with(Context::NO_IN, false);
        p.with_context(context, exprs::assign);
    }
    p.semicolon();
    m.complete(p, PROPERTY_DECL);
}

/// `constructor`, or `"constructor"` before a parameter list.
fn at_constructor(p: &mut P<'_, '_>) -> bool {
    p.at(CONSTRUCTOR_KW)
        || p.at(STRING)
            && p.nth_at(1, L_PAREN)
            && matches!(p.current_text(), b"\"constructor\"" | b"'constructor'")
}

/// The signature and body of a method after its name, in a class or an object literal.
pub(super) fn method_rest(p: &mut P<'_, '_>, m: Marker, generator: bool, is_async: bool) {
    decls::signature_and_body(p, generator, is_async, false);
    m.complete(p, METHOD);
}

/// `get` or `set` starting an accessor: a property name or `[` follows.
pub(super) fn at_accessor(p: &mut P<'_, '_>) -> Option<SyntaxKind> {
    let kind = match p.current() {
        GET_KW => GET_ACCESSOR,
        SET_KW => SET_ACCESSOR,
        _ => return None,
    };
    let next = p.nth(1);
    (next == L_BRACK || decls::is_literal_property_name(next)).then_some(kind)
}

/// A getter or setter. In an object type the body is usually left out, and the member ends
/// like other type members.
pub(super) fn accessor(p: &mut P<'_, '_>, m: Marker, kind: SyntaxKind, in_type: bool) {
    p.bump();
    decls::property_name(p);
    types::signature(p, false);
    if in_type && !p.at(L_BRACE) {
        types::member_separator(p);
    } else {
        decls::body(p, false, false, false);
    }
    m.complete(p, kind);
}

/// Whether `[` starts an index signature rather than a computed property name: `[id:`,
/// or for recovery `[...`, `[]`, `[id,`, `[id?:`, `[id?,`, `[id?]` and `[public id`.
pub(super) fn at_index_signature(p: &mut P<'_, '_>) -> bool {
    if !p.at(L_BRACK) {
        return false;
    }
    if matches!(p.nth(1), DOT3 | R_BRACK) {
        return true;
    }
    let n = if decls::is_modifier_kind(p.nth(1)) {
        if p.nth_is_identifier(2) {
            return true;
        }
        2
    } else if p.nth_is_identifier(1) {
        2
    } else {
        return false;
    };
    match p.nth(n) {
        COLON | COMMA => true,
        QUESTION => matches!(p.nth(n + 1), COLON | COMMA | R_BRACK),
        _ => false,
    }
}

/// `[key: K]: T` after modifiers.
pub(super) fn index_signature(p: &mut P<'_, '_>, m: Marker) {
    p.comma_list(L_BRACK, R_BRACK, |p| {
        if decls::at_param_start(p, 0) {
            decls::param(p);
            true
        } else {
            false
        }
    });
    types::type_annotation_opt(p);
    types::member_separator(p);
    m.complete(p, INDEX_SIGNATURE);
}
