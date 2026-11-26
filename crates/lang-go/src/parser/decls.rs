//! Source files and declarations.

use tx0_syntax::{Parser, SyntaxKind, TokenSet};

use super::{
    DECL_START, at_item_start, at_outdented_decl, error_bump, exprs, separator, skip_balanced, stmts, types,
};
use crate::kind::*;

pub(crate) fn source_file(p: &mut Parser<'_>) {
    if p.at(PACKAGE_KW) {
        let m = p.start();
        p.bump();
        p.expect(IDENT);
        m.complete(p, PACKAGE_CLAUSE);
        separator(p, TokenSet::EMPTY);
    } else {
        p.error("expected package clause");
    }
    let mut imports_done = false;
    while !p.at_eof() {
        match p.current() {
            IMPORT_KW => {
                if imports_done {
                    p.error("imports must come before other declarations");
                }
                decl(p);
            }
            CONST_KW | VAR_KW | TYPE_KW => {
                imports_done = true;
                decl(p);
            }
            FUNC_KW => {
                imports_done = true;
                func_decl(p);
            }
            SEMICOLON => {
                p.error("unexpected `;`");
                p.bump();
                continue;
            }
            _ => {
                p.error("expected declaration");
                let m = p.start();
                while !p.at_eof() && !p.at_set(DECL_START) {
                    skip_balanced(p);
                }
                m.complete(p, SyntaxKind::ERROR);
                continue;
            }
        }
        separator(p, TokenSet::EMPTY);
    }
}

/// An import, constant, variable or type declaration, at the top level or in a block.
pub(super) fn decl(p: &mut Parser<'_>) {
    let (kind, spec): (_, fn(&mut Parser<'_>)) = match p.current() {
        IMPORT_KW => (IMPORT_DECL, import_spec),
        CONST_KW => (CONST_DECL, |p| value_spec(p, CONST_SPEC)),
        VAR_KW => (VAR_DECL, |p| value_spec(p, VAR_SPEC)),
        _ => (TYPE_DECL, type_spec),
    };
    let m = p.start();
    p.bump();
    if p.at(L_PAREN) {
        p.bump();
        let mut indented = false;
        while !p.at(R_PAREN)
            && !p.at(R_BRACE)
            && !p.at_eof()
            && !at_item_start(p)
            && !at_outdented_decl(p, &mut indented)
        {
            let before = p.position();
            spec(p);
            if p.position() == before {
                error_bump(p, "expected specification", TokenSet::new(&[R_PAREN, R_BRACE, SEMICOLON]));
            }
            separator(p, TokenSet::new(&[R_PAREN]));
        }
        p.expect(R_PAREN);
    } else {
        spec(p);
    }
    m.complete(p, kind);
}

fn import_spec(p: &mut Parser<'_>) {
    if !p.at(IDENT) && !p.at(DOT) && !p.at(STRING) {
        p.error("expected import path");
        return;
    }
    let m = p.start();
    if p.at(IDENT) || p.at(DOT) {
        p.bump();
    }
    p.expect(STRING);
    m.complete(p, IMPORT_SPEC);
}

fn value_spec(p: &mut Parser<'_>, kind: SyntaxKind) {
    if !p.at(IDENT) {
        p.error("expected name");
        return;
    }
    let m = p.start();
    names(p);
    let typed = !p.at(EQ) && types::at_type_start(p);
    if typed {
        types::type_(p);
    }
    if p.eat(EQ) {
        exprs::expr_list(p, exprs::Restriction::None);
    } else if kind == VAR_SPEC && !typed {
        p.error("expected type or `=`");
    }
    m.complete(p, kind);
}

/// `IDENT {',' IDENT}`, where the first identifier is known to be there.
pub(super) fn names(p: &mut Parser<'_>) {
    p.bump();
    while p.at(COMMA) && p.nth_at(1, IDENT) {
        p.bump();
        p.bump();
    }
}

fn type_spec(p: &mut Parser<'_>) {
    if !p.at(IDENT) {
        p.error("expected type name");
        return;
    }
    let m = p.start();
    p.bump();
    if p.at(L_BRACK) && types::at_type_params(p) {
        types::type_params(p);
    }
    let alias = p.eat(EQ);
    types::type_(p);
    m.complete(p, if alias { ALIAS_SPEC } else { TYPE_SPEC });
}

fn func_decl(p: &mut Parser<'_>) {
    let m = p.start();
    p.bump();
    if p.at(L_PAREN) {
        types::params(p, RECEIVER);
    }
    p.expect(IDENT);
    if p.at(L_BRACK) {
        types::type_params(p);
    }
    types::signature(p);
    if p.at(L_BRACE) {
        stmts::block(p);
    }
    m.complete(p, FUNC_DECL);
}
