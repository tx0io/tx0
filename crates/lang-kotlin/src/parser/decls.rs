//! Files, declarations, modifiers, annotations and parameters.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::{DECL_KEYWORDS, Done, Marker, P, exprs, stmts, types};
use crate::kind::*;

/// Where a declaration is: at the top of a file, in a class body or in a block. Property
/// accessors are only read outside blocks, where `get(...)` on the next line is a call.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    File,
    Class,
    Block,
}

pub(super) fn source_file(p: &mut P<'_, '_>) {
    while p.at(AT) && p.nth_at(1, FILE_KW) && p.nth_at(2, COLON) {
        annotation(p);
    }
    if p.at(PACKAGE_KW) || p.at(AT) && p.kind_at(p.skip_modifiers(p.pos())) == PACKAGE_KW {
        let m = p.start();
        modifiers(p);
        p.bump();
        qualified_name(p);
        p.eat(SEMICOLON);
        m.complete(p, PACKAGE_HEADER);
    }
    while p.at(IMPORT_KW) {
        import(p);
        while p.eat(SEMICOLON) {}
    }
    stmts::statements(p, SyntaxKind::EOF, Place::File);
}

fn import(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    qualified_name(p);
    if p.at(DOT) && p.nth_at(1, STAR) {
        p.bump_n(2);
    } else if p.at(AS_KW) {
        let alias = p.start();
        p.bump();
        p.name();
        alias.complete(p, IMPORT_ALIAS);
    }
    p.eat(SEMICOLON);
    m.complete(p, IMPORT_DIRECTIVE);
}

/// `a.b.c`, stopping before `.*`.
fn qualified_name(p: &mut P<'_, '_>) {
    let m = p.start();
    if p.at_name() {
        p.bump();
    } else {
        p.error("name expected");
    }
    while p.at(DOT) && p.nth_at_set(1, NAME_TOKENS) {
        p.bump_n(2);
    }
    m.complete(p, QUALIFIED_NAME);
}

/// Whether a declaration starts at the current token, after any modifiers.
pub(super) fn at_declaration(p: &P<'_, '_>) -> bool {
    let start = p.pos();
    let at = p.skip_modifiers(start);
    let kind = p.kind_at(at);
    match kind {
        VAL_KW | VAR_KW | CLASS_KW | INTERFACE_KW | TYPEALIAS_KW => true,
        FUN_KW => match p.kind_at(at + 1) {
            L_PAREN => p.closer(at + 1).is_some_and(|c| p.kind_at(c + 1) == DOT),
            _ => anonymous_receiver_end(p, at + 1).is_none(),
        },
        OBJECT_KW => at > start || NAME_TOKENS.contains(p.kind_at(at + 1)),
        _ => false,
    }
}

/// Whether a secondary constructor starts at the current token, after any modifiers.
fn at_constructor(p: &P<'_, '_>) -> bool {
    let at = p.skip_modifiers(p.pos());
    p.kind_at(at) == CONSTRUCTOR_KW && p.kind_at(at + 1) == L_PAREN
}

/// What the modifiers of a declaration say about how to parse it.
#[derive(Clone, Copy, Default)]
struct Modifiers {
    enumeration: bool,
}

/// Modifiers and annotations, grouped in a `MODIFIERS` node if there are any.
fn modifiers(p: &mut P<'_, '_>) -> Modifiers {
    let mut found = Modifiers::default();
    if !(p.at(AT) || p.at(CONTEXT_KW) && p.nth_at(1, L_PAREN) || p.modifier_at(p.pos())) {
        return found;
    }
    let m = p.start();
    loop {
        if p.at(AT) {
            annotation(p);
        } else if p.at(CONTEXT_KW) && p.nth_at(1, L_PAREN) {
            context_params(p);
        } else if p.modifier_at(p.pos()) {
            found.enumeration |= p.at(ENUM_KW);
            p.bump();
        } else {
            break;
        }
    }
    m.complete(p, MODIFIERS);
    found
}

/// Modifiers of a type: annotations, `suspend` and context parameters, grouped as for
/// declarations.
pub(super) fn type_modifiers(p: &mut P<'_, '_>) -> bool {
    let at_modifier = |p: &P<'_, '_>| {
        p.at(AT)
            || p.at(SUSPEND_KW) && !p.nth_at_set(1, TokenSet::new(&[DOT, LT, SAFE_DOT, QUESTION]))
            || p.at(CONTEXT_KW) && p.nth_at(1, L_PAREN)
    };
    if !at_modifier(p) {
        return false;
    }
    let m = p.start();
    while at_modifier(p) {
        if p.at(AT) {
            annotation(p);
        } else if p.at(CONTEXT_KW) {
            context_params(p);
        } else {
            p.bump();
        }
    }
    m.complete(p, MODIFIERS);
    true
}

/// `@Name`, `@Name(args)`, `@target:Name`, `@[A B]` and `@target:[A B]`.
pub(super) fn annotation(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    if p.at_name() && p.nth_at(1, COLON) && p.joined(1) {
        p.bump_n(2);
    }
    if p.at(L_BRACK) {
        p.bump();
        while p.at_name() {
            annotation_entry(p, true);
        }
        p.expect(R_BRACK);
    } else {
        annotation_body(p);
    }
    m.complete(p, ANNOTATION)
}

fn annotation_entry(p: &mut P<'_, '_>, wrapped: bool) {
    let m = p.start();
    annotation_body(p);
    if wrapped {
        m.complete(p, ANNOTATION_ENTRY);
    } else {
        m.abandon(p);
    }
}

/// The type and arguments of an annotation.
fn annotation_body(p: &mut P<'_, '_>) {
    if !p.at_name() {
        p.error("annotation name expected");
        return;
    }
    types::user_type(p);
    if p.at(L_PAREN) && p.joined(0) {
        exprs::arg_list(p);
    }
}

/// `context(a: A, B)`.
fn context_params(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    p.comma_list(L_PAREN, R_PAREN, |p| {
        if p.at_name() && p.nth_at(1, COLON) {
            let param = p.start();
            p.name();
            p.bump();
            types::type_ref(p);
            param.complete(p, PARAM);
            true
        } else {
            types::type_ref(p).is_some()
        }
    });
    m.complete(p, CONTEXT_PARAMS);
}

/// A declaration with its modifiers, at a place where [`at_declaration`] or
/// [`at_constructor`] said one starts.
pub(super) fn declaration(p: &mut P<'_, '_>, place: Place) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    let mods = modifiers(p);
    match p.current() {
        CLASS_KW | INTERFACE_KW => class_decl(p, m, mods),
        FUN_KW if p.nth_at(1, INTERFACE_KW) => class_decl(p, m, mods),
        FUN_KW => fun_decl(p, m),
        VAL_KW | VAR_KW => property_decl(p, m, place),
        OBJECT_KW => object_decl(p, m),
        TYPEALIAS_KW => typealias_decl(p, m),
        CONSTRUCTOR_KW => secondary_constructor(p, m),
        _ => {
            p.error("declaration expected");
            m.complete(p, SyntaxKind::ERROR);
        }
    }
    p.leave();
}

fn class_decl(p: &mut P<'_, '_>, m: Marker, mods: Modifiers) {
    p.eat(FUN_KW);
    p.bump();
    p.name();
    if p.at(LT) {
        type_params(p);
    }
    let at = p.skip_modifiers(p.pos());
    if p.kind_at(at) == CONSTRUCTOR_KW || p.at(L_PAREN) && !p.newline_before(0) {
        let ctor = p.start();
        if p.kind_at(at) == CONSTRUCTOR_KW {
            modifiers(p);
            p.bump();
        }
        param_list(p, true);
        ctor.complete(p, PRIMARY_CONSTRUCTOR);
    }
    if p.at(COLON) {
        p.bump();
        supertype_list(p);
    }
    if p.at(WHERE_KW) {
        type_constraints(p);
    }
    if p.at(L_BRACE) {
        class_body(p, mods.enumeration);
    }
    m.complete(p, CLASS_DECL);
}

fn object_decl(p: &mut P<'_, '_>, m: Marker) {
    p.bump();
    if p.at_name() {
        p.name();
    }
    if p.at(COLON) {
        p.bump();
        supertype_list(p);
    }
    if p.at(L_BRACE) {
        class_body(p, false);
    }
    m.complete(p, OBJECT_DECL);
}

/// Supertypes after `:`, also of object expressions.
pub(super) fn supertype_list(p: &mut P<'_, '_>) {
    let list = p.start();
    loop {
        let m = p.start();
        if types::type_ref(p).is_none() {
            m.abandon(p);
            break;
        }
        if p.at(L_PAREN) && !p.newline_before(0) {
            exprs::arg_list(p);
            m.complete(p, SUPERTYPE_CALL);
        } else if p.at(BY_KW) {
            p.bump();
            let saved = p.no_lambda;
            p.no_lambda = true;
            exprs::expr(p);
            p.no_lambda = saved;
            m.complete(p, DELEGATED_SUPERTYPE);
        } else {
            m.complete(p, SUPERTYPE);
        }
        if !p.eat(COMMA) {
            break;
        }
    }
    list.complete(p, SUPERTYPE_LIST);
}

/// The body of a class, interface or object, with the entries first in an enum class.
pub(super) fn class_body(p: &mut P<'_, '_>, enumeration: bool) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    let indent = p.line_indent();
    let saved = std::mem::replace(&mut p.newlines, true);
    p.bump();
    if enumeration {
        enum_entries(p);
    }
    let mut indented = false;
    loop {
        while p.eat(SEMICOLON) {}
        if p.at(R_BRACE) || p.at_eof() || p.at(TEMPLATE_END) || p.at_block_end(indent, &mut indented) {
            break;
        }
        member(p);
    }
    p.expect(R_BRACE);
    p.newlines = saved;
    m.complete(p, CLASS_BODY);
    p.leave();
}

/// One member of a class body, or an ERROR node.
fn member(p: &mut P<'_, '_>) {
    if p.at(INIT_KW) && p.nth_at(1, L_BRACE) {
        let m = p.start();
        p.bump();
        stmts::block(p);
        m.complete(p, INIT_BLOCK);
    } else if at_declaration(p) || at_constructor(p) {
        declaration(p, Place::Class);
    } else if !p.at(R_BRACE) {
        // Modifiers without a declaration go into one ERROR node, so that each is looked
        // at once.
        p.error("declaration expected");
        let end = p.skip_modifiers(p.pos());
        let m = p.start();
        p.skip_balanced();
        while p.pos() < end && !p.at_eof() && !p.at(R_BRACE) {
            p.skip_balanced();
        }
        m.complete(p, SyntaxKind::ERROR);
    }
}

/// Entries of an enum class, up to the `;` after them or the end of the body.
fn enum_entries(p: &mut P<'_, '_>) {
    loop {
        let at = p.skip_modifiers(p.pos());
        let kind = p.kind_at(at);
        let next = p.kind_at(at + 1);
        let entry = NAME_TOKENS.contains(kind)
            && !DECL_KEYWORDS.contains(kind)
            && (matches!(next, COMMA | L_PAREN | L_BRACE | SEMICOLON | R_BRACE) || p.newline_at(at + 1));
        if !entry {
            break;
        }
        let m = p.start();
        modifiers(p);
        p.name();
        if p.at(L_PAREN) {
            exprs::arg_list(p);
        }
        if p.at(L_BRACE) {
            class_body(p, false);
        }
        m.complete(p, ENUM_ENTRY);
        if !p.eat(COMMA) {
            break;
        }
    }
    p.eat(SEMICOLON);
}

fn secondary_constructor(p: &mut P<'_, '_>, m: Marker) {
    p.bump();
    param_list(p, false);
    if p.at(COLON) {
        p.bump();
        let delegation = p.start();
        if p.at(THIS_KW) || p.at(SUPER_KW) {
            p.bump();
        } else {
            p.error("`this` or `super` expected");
        }
        if p.at(L_PAREN) {
            exprs::arg_list(p);
        }
        delegation.complete(p, CONSTRUCTOR_DELEGATION);
    }
    if p.at(L_BRACE) {
        stmts::block(p);
    }
    m.complete(p, SECONDARY_CONSTRUCTOR);
}

fn typealias_decl(p: &mut P<'_, '_>, m: Marker) {
    p.bump();
    p.name();
    if p.at(LT) {
        type_params(p);
    }
    if p.expect(EQ) {
        types::type_ref(p);
    }
    m.complete(p, TYPEALIAS_DECL);
}

/// The index of the `.` that ends a receiver type after `fun` or `val`, if there is a
/// receiver: the last `.` at the top level before the declared name, which is followed by
/// `(` in a function and by `:`, `=`, `by` or the end of the declaration in a property.
fn receiver_end(p: &P<'_, '_>, function: bool) -> Option<usize> {
    let start = p.pos();
    let mut i = start;
    let mut last_dot = None;
    loop {
        let kind = p.kind_at(i);
        match kind {
            _ if i > start && p.newline_at(i) => break,
            L_PAREN if function && i > start && NAME_TOKENS.contains(p.kind_at(i - 1)) => break,
            L_PAREN if i == start => i = p.closer(i)?,
            LT if i > start => i = p.closer(i)?,
            DOT | SAFE_DOT => last_dot = Some(i),
            QUESTION => {}
            BY_KW | WHERE_KW if !function => break,
            GET_KW | SET_KW if !function && NAME_TOKENS.contains(p.kind_at(i - 1)) => break,
            _ if NAME_TOKENS.contains(kind) => {}
            _ => break,
        }
        i += 1;
    }
    // The name after the last dot ends the scan: it is followed by the parameters of a
    // function or by what follows the name of a property.
    last_dot.filter(|&dot| dot > start && NAME_TOKENS.contains(p.kind_at(dot + 1)) && dot + 2 == i)
}

/// A receiver type that ends at the `.` at `end`.
fn receiver_type(p: &mut P<'_, '_>, end: usize) {
    let m = p.start();
    let saved = p.type_end.replace(end);
    types::type_ref(p);
    p.type_end = saved;
    m.complete(p, RECEIVER_TYPE);
    if !p.eat(SAFE_DOT) {
        p.expect(DOT);
    }
}

fn fun_decl(p: &mut P<'_, '_>, m: Marker) {
    p.bump();
    if p.at(LT) {
        type_params(p);
    }
    if let Some(end) = receiver_end(p, true) {
        receiver_type(p, end);
    }
    p.name();
    function_rest(p);
    m.complete(p, FUN_DECL);
}

/// Parameters, result type, constraints and body of a function, named or anonymous.
pub(super) fn function_rest(p: &mut P<'_, '_>) {
    if p.at(L_PAREN) {
        param_list(p, false);
    } else {
        p.error("`(` expected");
    }
    if p.at(COLON) {
        p.bump();
        types::type_ref(p);
    }
    if p.at(WHERE_KW) {
        type_constraints(p);
    }
    if p.at(L_BRACE) {
        stmts::block(p);
    } else if p.at(EQ) {
        p.bump();
        exprs::expr(p);
    }
}

/// A function expression: `fun(x: Int) = x`, or with a receiver, `fun Int.() = this`.
pub(super) fn anonymous_function(p: &mut P<'_, '_>) -> Done {
    let m = p.start();
    p.bump();
    if !p.at(L_PAREN)
        && let Some(end) = anonymous_receiver_end(p, p.pos())
    {
        receiver_type(p, end);
    }
    function_rest(p);
    m.complete(p, ANON_FUN)
}

/// For `fun T.(...)`, with `T` starting at `index`: the `.` before the parameters.
fn anonymous_receiver_end(p: &P<'_, '_>, index: usize) -> Option<usize> {
    let mut i = index;
    loop {
        match p.kind_at(i) {
            DOT | SAFE_DOT if p.kind_at(i + 1) == L_PAREN => return Some(i),
            LT | L_PAREN => i = p.closer(i)?,
            DOT | QUESTION => {}
            kind if NAME_TOKENS.contains(kind) => {}
            _ => return None,
        }
        i += 1;
    }
}

/// A property, or a local variable in a block.
pub(super) fn property_decl(p: &mut P<'_, '_>, m: Marker, place: Place) {
    p.bump();
    if p.at(LT) {
        type_params(p);
    }
    let receiver_in_parens = p.closer(p.pos()).is_some_and(|c| matches!(p.kind_at(c + 1), DOT | SAFE_DOT));
    if p.at(L_PAREN) && !receiver_in_parens {
        destructuring(p);
    } else {
        if let Some(end) = receiver_end(p, false) {
            receiver_type(p, end);
        }
        p.name();
    }
    if p.at(COLON) {
        p.bump();
        types::type_ref(p);
    }
    if p.at(WHERE_KW) {
        type_constraints(p);
    }
    if p.at(EQ) {
        p.bump();
        exprs::expr(p);
    } else if p.at(BY_KW) {
        let delegate = p.start();
        p.bump();
        exprs::expr(p);
        delegate.complete(p, PROPERTY_DELEGATE);
    }
    if place != Place::Block {
        if p.at(SEMICOLON) && at_accessor(p, p.pos() + 1, place) {
            p.bump();
        }
        for _ in 0..2 {
            if !at_accessor(p, p.pos(), place) {
                break;
            }
            accessor(p);
        }
    }
    m.complete(p, PROPERTY_DECL);
}

/// Whether a getter or setter starts at `index`: `get` or `set` after any modifiers,
/// followed by parameters and then `=`, `{` or `:`, or without parameters after modifiers
/// or in a class body, where nothing else could follow a property.
fn at_accessor(p: &P<'_, '_>, index: usize, place: Place) -> bool {
    let at = p.skip_modifiers(index);
    if p.kind_at(at) == FIELD_KW {
        // An explicit backing field: `field: T = value`.
        return matches!(p.kind_at(at + 1), COLON | EQ);
    }
    if !matches!(p.kind_at(at), GET_KW | SET_KW) {
        return false;
    }
    match p.kind_at(at + 1) {
        L_PAREN => p.closer(at + 1).is_some_and(|c| matches!(p.kind_at(c + 1), EQ | L_BRACE | COLON)),
        EQ | L_BRACE => true,
        _ => {
            let ends =
                matches!(p.kind_at(at + 1), SEMICOLON | R_BRACE | SyntaxKind::EOF) || p.newline_at(at + 1);
            ends && (at > index || place == Place::Class)
        }
    }
}

fn accessor(p: &mut P<'_, '_>) {
    let m = p.start();
    modifiers(p);
    let field = p.at(FIELD_KW);
    p.bump();
    if field {
        if p.eat(COLON) {
            types::type_ref(p);
        }
        if p.eat(EQ) {
            exprs::expr(p);
        }
    } else if p.at(L_PAREN) {
        p.comma_list(L_PAREN, R_PAREN, |p| {
            param(p, false);
            true
        });
        if p.at(COLON) {
            p.bump();
            types::type_ref(p);
        }
    }
    if p.at(L_BRACE) {
        stmts::block(p);
    } else if p.at(EQ) {
        p.bump();
        exprs::expr(p);
    }
    m.complete(p, PROPERTY_ACCESSOR);
}

/// `(a, b: T, _)` after `val`, in `for` and in lambda parameters.
pub(super) fn destructuring(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(L_PAREN, R_PAREN, |p| {
        let entry = p.start();
        modifiers(p);
        let named = p.name();
        if p.at(COLON) {
            p.bump();
            types::type_ref(p);
        }
        entry.complete(p, DESTRUCTURING_ENTRY);
        named
    });
    m.complete(p, DESTRUCTURING);
}

/// Parameters of a function or constructor; `class_params` allows `val` and `var`.
pub(super) fn param_list(p: &mut P<'_, '_>, class_params: bool) {
    let m = p.start();
    p.comma_list(L_PAREN, R_PAREN, |p| param(p, class_params));
    m.complete(p, PARAM_LIST);
}

fn param(p: &mut P<'_, '_>, class_params: bool) -> bool {
    let m = p.start();
    modifiers(p);
    if class_params && (p.at(VAL_KW) || p.at(VAR_KW)) {
        p.bump();
    }
    if !p.name() {
        m.abandon(p);
        return false;
    }
    if p.at(COLON) {
        p.bump();
        types::type_ref(p);
    }
    if p.at(EQ) {
        p.bump();
        exprs::expr(p);
    }
    m.complete(p, PARAM);
    true
}

/// A parameter of a lambda or `for`: a name or a destructuring, with an optional type.
pub(super) fn loop_param(p: &mut P<'_, '_>) -> bool {
    let m = p.start();
    modifiers(p);
    if p.at(L_PAREN) {
        destructuring(p);
    } else if !p.name() {
        m.abandon(p);
        return false;
    }
    if p.at(COLON) {
        p.bump();
        types::type_ref(p);
    }
    m.complete(p, PARAM);
    true
}

fn type_params(p: &mut P<'_, '_>) {
    let m = p.start();
    p.comma_list(LT, GT, |p| {
        let param = p.start();
        let mods = p.start();
        let mut any = false;
        loop {
            if p.at(AT) {
                annotation(p);
            } else if p.at(IN_KW)
                || p.at(OUT_KW) && p.nth_at_set(1, NAME_TOKENS)
                || p.at(REIFIED_KW) && p.nth_at_set(1, NAME_TOKENS)
            {
                p.bump();
            } else {
                break;
            }
            any = true;
        }
        if any {
            mods.complete(p, MODIFIERS);
        } else {
            mods.abandon(p);
        }
        let named = p.name();
        if p.at(COLON) {
            p.bump();
            types::type_ref(p);
        }
        param.complete(p, TYPE_PARAM);
        named
    });
    m.complete(p, TYPE_PARAMS);
}

fn type_constraints(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    loop {
        let constraint = p.start();
        while p.at(AT) {
            annotation(p);
        }
        if p.at_name() {
            p.bump();
        } else {
            p.error("name expected");
        }
        if p.expect(COLON) {
            types::type_ref(p);
        }
        constraint.complete(p, TYPE_CONSTRAINT);
        if !p.eat(COMMA) {
            break;
        }
    }
    m.complete(p, TYPE_CONSTRAINTS);
}
