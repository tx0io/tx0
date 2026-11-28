//! Items: functions, types, traits, implementations, modules, `use` and macros.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::paths::{self, Mode};
use super::{Marker, P, attrs, exprs, patterns, types};
use crate::kind::*;

pub(super) fn source_file(p: &mut P<'_, '_>) {
    attrs::inner_attrs(p);
    items_until(p, SyntaxKind::EOF);
}

/// Items up to `close` or the end of the file.
fn items_until(p: &mut P<'_, '_>, close: SyntaxKind) {
    while !p.at_eof() && !p.at(close) {
        if close != SyntaxKind::EOF && p.at_item_start() {
            break;
        }
        if !item(p) {
            p.error_and_skip("item expected", TokenSet::EMPTY);
        }
    }
}

/// Whether the current tokens start an item, as opposed to a statement or expression.
pub(super) fn at_item(p: &P<'_, '_>) -> bool {
    match p.current() {
        FN_KW | STRUCT_KW | ENUM_KW | TRAIT_KW | IMPL_KW | MOD_KW | USE_KW | TYPE_KW | PUB_KW | EXTERN_KW => {
            true
        }
        STATIC_KW => !matches!(p.nth(1), PIPE | PIPE2 | MOVE_KW | ASYNC_KW),
        CONST_KW => !matches!(p.nth(1), L_BRACE | PIPE | PIPE2 | MOVE_KW | ASYNC_KW | STATIC_KW),
        UNSAFE_KW => p.nth(1) != L_BRACE,
        ASYNC_KW => matches!(p.nth(1), FN_KW | UNSAFE_KW | EXTERN_KW),
        IDENT => contextual_item(p).is_some(),
        _ => false,
    }
}

/// An item that starts with a contextual keyword: `union U {`, `auto trait`, `default fn`,
/// `macro_rules! m`, `macro m`, `safe fn` in extern blocks.
fn contextual_item(p: &P<'_, '_>) -> Option<&'static [u8]> {
    if p.at_word(b"union") && p.nth_at(1, IDENT) {
        return Some(b"union");
    }
    if p.at_word(b"auto") && p.nth_at(1, TRAIT_KW) {
        return Some(b"auto");
    }
    if p.at_word(b"default")
        && matches!(p.nth(1), FN_KW | TYPE_KW | CONST_KW | UNSAFE_KW | IMPL_KW | ASYNC_KW | EXTERN_KW)
    {
        return Some(b"default");
    }
    if p.at_word(b"macro_rules") && p.nth_at(1, BANG) && p.nth_at(2, IDENT) {
        return Some(b"macro_rules");
    }
    if p.at_word(b"macro") && p.nth_at(1, IDENT) && matches!(p.nth(2), L_PAREN | L_BRACE) {
        return Some(b"macro");
    }
    if p.at_word(b"safe") && matches!(p.nth(1), FN_KW | STATIC_KW) {
        return Some(b"safe");
    }
    None
}

/// An item with its attributes and visibility, or nothing if the current tokens start
/// none. Returns whether it parsed anything.
pub(super) fn item(p: &mut P<'_, '_>) -> bool {
    if !p.enter() {
        return true;
    }
    let m = p.start();
    let attributes = attrs::outer_attrs(p);
    let parsed = item_after_attrs(p, m, attributes);
    p.leave();
    parsed
}

/// The item after its outer attributes, which `m` holds.
pub(super) fn item_after_attrs(p: &mut P<'_, '_>, m: Marker, attributes: bool) -> bool {
    let visible = attrs::visibility(p);
    let kind = match p.current() {
        FN_KW | ASYNC_KW => fn_(p),
        STRUCT_KW => struct_(p, STRUCT),
        ENUM_KW => enum_(p),
        TRAIT_KW => trait_(p),
        IMPL_KW => impl_(p),
        MOD_KW => module(p),
        USE_KW => use_(p),
        TYPE_KW => type_alias(p),
        STATIC_KW => static_(p),
        CONST_KW if matches!(p.nth(1), FN_KW | UNSAFE_KW | ASYNC_KW | EXTERN_KW) => fn_(p),
        CONST_KW => const_(p),
        UNSAFE_KW => match p.nth(1) {
            IMPL_KW => impl_(p),
            TRAIT_KW => trait_(p),
            MOD_KW => module(p),
            EXTERN_KW if !p.nth_at(2, FN_KW) && !p.nth_at(3, FN_KW) => extern_block(p),
            IDENT if p.nth_is_word(1, b"auto") => trait_(p),
            _ => fn_(p),
        },
        EXTERN_KW => match p.nth(1) {
            CRATE_KW => extern_crate(p),
            L_BRACE => extern_block(p),
            STRING | RAW_STRING if p.nth_at(2, L_BRACE) => extern_block(p),
            _ => fn_(p),
        },
        IDENT => match contextual_item(p) {
            Some(b"union") => struct_(p, UNION),
            Some(b"auto") => trait_(p),
            Some(b"default" | b"safe") => {
                p.bump();
                return item_after_attrs_modifier(p, m);
            }
            Some(b"macro_rules") => macro_rules(p),
            Some(b"macro") => macro_def(p),
            _ if p.nth_at(1, BANG) || (p.nth_at(1, COLON2) && macro_path_ahead(p)) => {
                return item_macro(p, m);
            }
            _ => return no_item(p, m, attributes || visible),
        },
        COLON2 | SELF_KW | SUPER_KW | CRATE_KW if macro_path_ahead(p) => return item_macro(p, m),
        _ => return no_item(p, m, attributes || visible),
    };
    m.complete(p, kind);
    true
}

/// After `default` or `safe`: the item it modifies.
fn item_after_attrs_modifier(p: &mut P<'_, '_>, m: Marker) -> bool {
    let kind = match p.current() {
        TYPE_KW => type_alias(p),
        CONST_KW if !matches!(p.nth(1), FN_KW | UNSAFE_KW | ASYNC_KW | EXTERN_KW) => const_(p),
        STATIC_KW => static_(p),
        IMPL_KW => impl_(p),
        UNSAFE_KW if p.nth_at(1, IMPL_KW) => impl_(p),
        _ => fn_(p),
    };
    m.complete(p, kind);
    true
}

fn no_item(p: &mut P<'_, '_>, m: Marker, consumed: bool) -> bool {
    if consumed {
        p.error("item expected");
        m.complete(p, SyntaxKind::ERROR);
        true
    } else {
        m.abandon(p);
        false
    }
}

/// Whether a path like `a::b::c!` starts here: segments and `::` up to `!`.
fn macro_path_ahead(p: &P<'_, '_>) -> bool {
    let mut n = usize::from(p.at(COLON2));
    loop {
        if !p.nth_at_set(n, paths::SEGMENT) {
            return false;
        }
        match p.nth(n + 1) {
            BANG => return !p.nth_at(n + 2, EQ),
            COLON2 => n += 2,
            _ => return false,
        }
    }
}

/// A macro invocation as an item: `thread_local! { ... }`, `foo!(...);`.
fn item_macro(p: &mut P<'_, '_>, m: Marker) -> bool {
    let name = if p.nth_at(1, BANG) { Some(p.current_text()) } else { None };
    paths::path(p, Mode::Plain);
    attrs::macro_call_with(p, m, name, true);
    true
}

/// A declared name.
pub(super) fn name(p: &mut P<'_, '_>) {
    if p.at(IDENT) || p.at(SELF_KW) {
        p.bump_node(NAME);
    } else {
        p.error("name expected");
    }
}

fn name_or_underscore(p: &mut P<'_, '_>) {
    if p.at(UNDERSCORE) {
        p.bump_node(NAME);
    } else {
        name(p);
    }
}

/// `extern` with an optional ABI string.
pub(super) fn abi(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.at(STRING) || p.at(RAW_STRING) {
        p.bump();
    }
    m.complete(p, ABI);
}

fn fn_(p: &mut P<'_, '_>) -> SyntaxKind {
    loop {
        match p.current() {
            CONST_KW | ASYNC_KW | UNSAFE_KW => p.bump(),
            EXTERN_KW => abi(p),
            IDENT if p.at_word(b"safe") || p.at_word(b"default") || p.at_word(b"gen") => p.bump(),
            _ => break,
        }
    }
    p.expect(FN_KW);
    name(p);
    if p.at(LT) {
        types::generic_params(p);
    }
    if p.at(L_PAREN) {
        param_list(p, Params::Fn);
    } else {
        p.error("parameters expected");
    }
    if p.at(THIN_ARROW) {
        types::ret_type(p);
    }
    if p.at(WHERE_KW) {
        types::where_clause(p);
    }
    if p.at(L_BRACE) {
        exprs::block(p);
    } else {
        p.expect(SEMICOLON);
    }
    FN
}

/// Which kind of parameter list.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Params {
    /// Of a function: patterns with types, and `self` first.
    Fn,
    /// Of a function pointer type: types, with optional names.
    FnPtr,
}

pub(super) fn param_list(p: &mut P<'_, '_>, kind: Params) {
    let m = p.start();
    let mut first = true;
    p.comma_list(L_PAREN, R_PAREN, |p| {
        let param = p.start();
        attrs::outer_attrs(p);
        let is_self = first && kind == Params::Fn && at_self_param(p);
        first = false;
        if is_self {
            self_param(p);
            param.complete(p, SELF_PARAM);
        } else {
            if p.at(DOT3) {
                p.bump();
            } else if kind == Params::FnPtr {
                if matches!(p.current(), IDENT | UNDERSCORE) && p.nth_at(1, COLON) && !p.nth_at(2, COLON) {
                    p.bump_node(NAME);
                    p.bump();
                }
                types::type_(p);
            } else {
                patterns::pattern_single(p);
                if p.expect(COLON) {
                    if p.at(DOT3) {
                        p.bump();
                    } else {
                        types::type_(p);
                    }
                }
            }
            param.complete(p, PARAM);
        }
        true
    });
    m.complete(p, PARAM_LIST);
}

fn at_self_param(p: &P<'_, '_>) -> bool {
    let not_path = |n| !p.nth_at(n, COLON2);
    match p.current() {
        SELF_KW => not_path(1),
        MUT_KW => p.nth_at(1, SELF_KW) && not_path(2),
        AMP => match p.nth(1) {
            SELF_KW => not_path(2),
            MUT_KW => p.nth_at(2, SELF_KW) && not_path(3),
            LIFETIME => p.nth_at(2, SELF_KW) || (p.nth_at(2, MUT_KW) && p.nth_at(3, SELF_KW)),
            _ => false,
        },
        _ => false,
    }
}

fn self_param(p: &mut P<'_, '_>) {
    if p.eat(AMP) {
        p.eat(LIFETIME);
    }
    p.eat(MUT_KW);
    name(p);
    if p.eat(COLON) {
        types::type_(p);
    }
}

fn struct_(p: &mut P<'_, '_>, kind: SyntaxKind) -> SyntaxKind {
    p.bump();
    name(p);
    if p.at(LT) {
        types::generic_params(p);
    }
    if p.at(WHERE_KW) {
        types::where_clause(p);
    }
    match p.current() {
        L_BRACE => record_fields(p),
        L_PAREN if kind == STRUCT => {
            tuple_fields(p);
            if p.at(WHERE_KW) {
                types::where_clause(p);
            }
            p.expect(SEMICOLON);
        }
        _ => {
            p.expect(SEMICOLON);
        }
    }
    kind
}

fn record_fields(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(L_BRACE, R_BRACE, |p| {
        let f = p.start();
        attrs::outer_attrs(p);
        attrs::visibility(p);
        p.eat(UNSAFE_KW);
        name(p);
        if p.expect(COLON) {
            types::type_(p);
        }
        if p.eat(EQ) {
            exprs::expr(p);
        }
        f.complete(p, RECORD_FIELD);
        true
    });
    m.complete(p, RECORD_FIELD_LIST);
}

fn tuple_fields(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(L_PAREN, R_PAREN, |p| {
        let f = p.start();
        attrs::outer_attrs(p);
        attrs::visibility(p);
        types::type_(p);
        f.complete(p, TUPLE_FIELD);
        true
    });
    m.complete(p, TUPLE_FIELD_LIST);
}

fn enum_(p: &mut P<'_, '_>) -> SyntaxKind {
    p.bump();
    name(p);
    if p.at(LT) {
        types::generic_params(p);
    }
    if p.at(WHERE_KW) {
        types::where_clause(p);
    }
    let m = p.start();
    p.comma_list(L_BRACE, R_BRACE, |p| {
        let v = p.start();
        attrs::outer_attrs(p);
        attrs::visibility(p);
        name(p);
        match p.current() {
            L_BRACE => record_fields(p),
            L_PAREN => tuple_fields(p),
            _ => {}
        }
        if p.eat(EQ) {
            exprs::expr(p);
        }
        v.complete(p, VARIANT);
        true
    });
    m.complete(p, VARIANT_LIST);
    ENUM
}

fn trait_(p: &mut P<'_, '_>) -> SyntaxKind {
    p.eat(UNSAFE_KW);
    if p.at_word(b"auto") {
        p.bump();
    }
    p.expect(TRAIT_KW);
    name(p);
    if p.at(LT) {
        types::generic_params(p);
    }
    if p.eat(EQ) {
        // A trait alias.
        types::bounds(p);
        if p.at(WHERE_KW) {
            types::where_clause(p);
        }
        p.expect(SEMICOLON);
        return TRAIT;
    }
    if p.eat(COLON) {
        types::bounds(p);
    }
    if p.at(WHERE_KW) {
        types::where_clause(p);
    }
    assoc_items(p);
    TRAIT
}

fn impl_(p: &mut P<'_, '_>) -> SyntaxKind {
    if p.at_word(b"default") {
        p.bump();
    }
    p.eat(UNSAFE_KW);
    p.expect(IMPL_KW);
    let params = match p.nth(1) {
        LIFETIME | CONST_KW | GT | POUND => true,
        IDENT => matches!(p.nth(2), COLON | COMMA | GT | EQ),
        _ => false,
    };
    if p.at(LT) && params {
        types::generic_params(p);
    }
    p.eat(CONST_KW);
    p.eat(BANG);
    types::type_(p);
    if p.eat(FOR_KW) {
        types::type_(p);
    }
    if p.at(WHERE_KW) {
        types::where_clause(p);
    }
    assoc_items(p);
    IMPL
}

/// `{ items }` of a trait or an implementation.
fn assoc_items(p: &mut P<'_, '_>) {
    if !p.at(L_BRACE) {
        p.error("`{` expected");
        return;
    }
    let m = p.start();
    p.bump();
    attrs::inner_attrs(p);
    items_until(p, R_BRACE);
    p.expect(R_BRACE);
    m.complete(p, ASSOC_ITEM_LIST);
}

fn module(p: &mut P<'_, '_>) -> SyntaxKind {
    p.eat(UNSAFE_KW);
    p.bump();
    name(p);
    if p.at(L_BRACE) {
        item_list(p);
    } else {
        p.expect(SEMICOLON);
    }
    MODULE
}

fn item_list(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    attrs::inner_attrs(p);
    items_until(p, R_BRACE);
    p.expect(R_BRACE);
    m.complete(p, ITEM_LIST);
}

fn use_(p: &mut P<'_, '_>) -> SyntaxKind {
    p.bump();
    use_tree(p);
    p.expect(SEMICOLON);
    USE
}

fn use_tree(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    match p.current() {
        L_BRACE => use_tree_list(p),
        STAR => p.bump(),
        COLON2 if p.nth_at(1, L_BRACE) || p.nth_at(1, STAR) => {
            p.bump();
            if !p.eat(STAR) {
                use_tree_list(p);
            }
        }
        _ if paths::at_path_start(p) => {
            paths::path(p, Mode::Plain);
            if p.at(COLON2) && (p.nth_at(1, L_BRACE) || p.nth_at(1, STAR)) {
                p.bump();
                if !p.eat(STAR) {
                    use_tree_list(p);
                }
            } else if p.eat(AS_KW) {
                name_or_underscore(p);
            }
        }
        _ => p.error("path expected"),
    }
    m.complete(p, USE_TREE);
    p.leave();
}

fn use_tree_list(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(L_BRACE, R_BRACE, |p| {
        use_tree(p);
        true
    });
    m.complete(p, USE_TREE_LIST);
}

fn type_alias(p: &mut P<'_, '_>) -> SyntaxKind {
    p.bump();
    name(p);
    if p.at(LT) {
        types::generic_params(p);
    }
    if p.eat(COLON) {
        types::bounds(p);
    }
    if p.at(WHERE_KW) {
        types::where_clause(p);
    }
    if p.eat(EQ) {
        types::type_(p);
    }
    if p.at(WHERE_KW) {
        types::where_clause(p);
    }
    p.expect(SEMICOLON);
    TYPE_ALIAS
}

fn const_(p: &mut P<'_, '_>) -> SyntaxKind {
    p.bump();
    name_or_underscore(p);
    if p.at(LT) {
        types::generic_params(p);
    }
    if p.eat(COLON) {
        types::type_(p);
    }
    if p.eat(EQ) {
        exprs::expr(p);
    }
    if p.at(WHERE_KW) {
        types::where_clause(p);
    }
    p.expect(SEMICOLON);
    CONST
}

fn static_(p: &mut P<'_, '_>) -> SyntaxKind {
    p.bump();
    p.eat(MUT_KW);
    name(p);
    if p.eat(COLON) {
        types::type_(p);
    }
    if p.eat(EQ) {
        exprs::expr(p);
    }
    p.expect(SEMICOLON);
    STATIC
}

fn extern_crate(p: &mut P<'_, '_>) -> SyntaxKind {
    p.bump_n(2);
    name(p);
    if p.eat(AS_KW) {
        name_or_underscore(p);
    }
    p.expect(SEMICOLON);
    EXTERN_CRATE
}

fn extern_block(p: &mut P<'_, '_>) -> SyntaxKind {
    p.eat(UNSAFE_KW);
    abi(p);
    if p.at(L_BRACE) {
        item_list(p);
    } else {
        p.error("`{` expected");
    }
    EXTERN_BLOCK
}

fn macro_rules(p: &mut P<'_, '_>) -> SyntaxKind {
    let path = p.start();
    p.bump();
    path.complete(p, PATH);
    p.bump();
    name(p);
    let braces = p.at(L_BRACE);
    if p.at_set(TokenSet::new(&[L_PAREN, L_BRACK, L_BRACE])) {
        attrs::token_tree(p);
    } else {
        p.error("macro rules expected");
    }
    if !braces {
        p.expect(SEMICOLON);
    }
    MACRO_RULES
}

fn macro_def(p: &mut P<'_, '_>) -> SyntaxKind {
    p.bump();
    name(p);
    if p.at(L_PAREN) {
        attrs::token_tree(p);
    }
    if p.at(L_BRACE) {
        attrs::token_tree(p);
    } else {
        p.error("macro body expected");
    }
    MACRO_DEF
}
