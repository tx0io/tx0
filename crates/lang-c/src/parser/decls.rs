//! The translation unit, declarations and function definitions, macro invocations,
//! static assertions and initializers.

use tx0_syntax::{SyntaxKind, TokenSet};

use super::lookahead::{self, SPECIFIER_START};
use super::types::{self, Mode};
use super::{P, exprs, stmts};
use crate::kind::*;

pub(super) fn translation_unit(p: &mut P<'_, '_>) {
    while !p.at_eof() {
        let before = p.pos();
        external_declaration(p);
        if p.pos() == before {
            p.skip_into_error();
        }
    }
    p.flush();
}

fn external_declaration(p: &mut P<'_, '_>) {
    match p.current() {
        SEMICOLON => p.bump(),
        ASM_KW => stmts::asm_stmt(p),
        STATIC_ASSERT_KW => static_assert(p),
        IDENT if macro_invocation_ahead(p) => macro_invocation(p),
        kind if SPECIFIER_START.contains(kind) || matches!(kind, IDENT | ATOMIC_KW) => {
            declaration(p, Place::File);
        }
        L_BRACK if p.nth_at(1, L_BRACK) => declaration(p, Place::File),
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
        if p.at_eof() || matches!(kind, SEMICOLON | R_BRACE) {
            break;
        }
        let next = p.current();
        if p.line_start(p.pos())
            && (SPECIFIER_START.contains(next) || matches!(next, IDENT | STATIC_ASSERT_KW))
        {
            break;
        }
    }
    m.complete(p, SyntaxKind::ERROR);
}

/// Where a declaration stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    File,
    Block,
    /// The first clause of a `for` loop, which holds no function definition.
    For,
}

/// A declaration, or a function definition where one can stand.
pub(super) fn declaration(p: &mut P<'_, '_>, place: Place) {
    let m = p.start();
    let specs = types::specifiers(p, false);
    if p.at(SEMICOLON) && specs.any {
        p.bump();
        m.complete(p, DECLARATION);
        return;
    }
    let d = p.start();
    p.macro_params = !specs.typed;
    let info = types::declarator(p, Mode::Named);
    p.macro_params = false;
    if specs.typedef
        && let Some(name) = info.name
    {
        p.add_typedef(name);
    }
    if info.kr && place != Place::For && lookahead::kr_declarations_ahead(p, p.pos()) {
        d.abandon(p);
        while !p.at(L_BRACE) && !p.at_eof() {
            let before = p.pos();
            declaration(p, Place::Block);
            if p.pos() == before {
                break;
            }
        }
        stmts::compound_stmt(p);
        m.complete(p, FUNCTION_DEF);
        return;
    }
    types::post_declarator(p);
    if info.function && place != Place::For && p.at(L_BRACE) {
        d.abandon(p);
        stmts::compound_stmt(p);
        m.complete(p, FUNCTION_DEF);
        return;
    }
    if p.eat(EQ) {
        initializer(p);
    }
    d.complete(p, INIT_DECLARATOR);
    while p.eat(COMMA) {
        init_declarator(p, specs.typedef);
    }
    end_declaration(p);
    m.complete(p, DECLARATION);
}

fn init_declarator(p: &mut P<'_, '_>, typedef: bool) {
    let m = p.start();
    let info = types::declarator(p, Mode::Named);
    if typedef && let Some(name) = info.name {
        p.add_typedef(name);
    }
    types::post_declarator(p);
    if p.eat(EQ) {
        initializer(p);
    }
    m.complete(p, INIT_DECLARATOR);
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
/// line break before what is not the rest of a declaration.
pub(super) fn macro_invocation_ahead(p: &P<'_, '_>) -> bool {
    let at = p.pos();
    if lookahead::is_type_name(p, at) {
        return false;
    }
    let after = match p.kind_at(at + 1) {
        L_PAREN => match p.closer(at + 1) {
            Some(closer) => closer + 1,
            None => return false,
        },
        SEMICOLON | R_BRACE => return true,
        kind if kind == SyntaxKind::EOF => return true,
        // A name alone on its line before another declaration or the end of a list.
        _ => return p.newline_before(at + 1) && declaration_start_at(p, at + 1),
    };
    match p.kind_at(after) {
        SEMICOLON | R_BRACE => true,
        kind if kind == SyntaxKind::EOF => true,
        COMMA | EQ | L_BRACK | L_PAREN | L_BRACE | ATTRIBUTE_KW | ASM_KW | COLON => false,
        _ => p.newline_before(after) && !lookahead::kr_declarations_ahead(p, after),
    }
}

/// Whether a new declaration, or the end of the list, plainly starts at `at`: a specifier
/// keyword, `}`, or a name followed by a name or a star.
fn declaration_start_at(p: &P<'_, '_>, at: usize) -> bool {
    match p.kind_at(at) {
        IDENT => matches!(p.kind_at(at + 1), IDENT | STAR) && !matches!(p.kind_at(at + 2), L_PAREN),
        R_BRACE | STATIC_ASSERT_KW => true,
        kind => SPECIFIER_START.contains(kind) && kind != ATTRIBUTE_KW,
    }
}

pub(super) fn macro_invocation(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.at(L_PAREN) {
        p.token_tree();
    }
    if !p.eat(SEMICOLON) && p.at(DOT) && p.nth_at(1, IDENT) {
        // A macro that opens an initializer, closed by another at the start of a line, as
        // in `DT_MACHINE_START(name, "text")\n\t.field = value,\nMACHINE_END`.
        while !p.at_eof() && (!p.at(IDENT) || !p.line_start(p.pos())) && !p.at_set(STATEMENT_ENDS) {
            let before = p.pos();
            init_item(p);
            if !p.eat(COMMA) && p.pos() == before {
                p.skip_into_error();
            }
        }
        if p.at(IDENT) {
            p.bump();
            p.eat(SEMICOLON);
        }
    }
    m.complete(p, MACRO_INVOCATION);
}

/// Tokens after which a macro's initializer items cannot go on.
const STATEMENT_ENDS: TokenSet = TokenSet::new(&[SEMICOLON, R_BRACE, L_BRACE]);

pub(super) fn static_assert(p: &mut P<'_, '_>) {
    let m = p.start();
    p.bump();
    if p.expect(L_PAREN) {
        if exprs::assign_expr(p).is_none() {
            p.error("condition expected");
        }
        if p.eat(COMMA) && exprs::assign_expr(p).is_none() {
            p.error("message expected");
        }
        p.expect(R_PAREN);
    }
    end_declaration(p);
    m.complete(p, STATIC_ASSERT);
}

pub(super) fn initializer(p: &mut P<'_, '_>) {
    if p.at(L_BRACE) {
        initializer_list(p);
    } else if exprs::assign_expr(p).is_none() {
        p.error("initializer expected");
    }
}

pub(super) fn initializer_list(p: &mut P<'_, '_>) {
    if !p.enter() {
        return;
    }
    let m = p.start();
    let indent = p.indent(p.pos());
    p.bump();
    while !p.at(R_BRACE) && !p.at_eof() && !p.at_block_end(indent) {
        let before = p.pos();
        init_item(p);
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
    p.expect(R_BRACE);
    m.complete(p, INITIALIZER_LIST);
    p.leave();
}

fn init_item(p: &mut P<'_, '_>) {
    let designated = match p.current() {
        DOT => p.nth_at(1, IDENT),
        L_BRACK => true,
        IDENT => p.nth_at(1, COLON),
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
        p.eat(EQ);
    }
    initializer(p);
    m.complete(p, DESIGNATED_INIT);
}
