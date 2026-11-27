//! JSX elements, fragments and attributes.

use tx0_syntax::TokenSet;

use super::{Done, P, exprs, types};
use crate::kind::*;

/// An element or fragment at a `<` that the lexer read as the start of JSX.
pub(super) fn element(p: &mut P<'_, '_>) -> Option<Done> {
    if !p.enter() {
        return None;
    }
    let m = p.start();
    let opening = p.start();
    p.bump();
    if p.eat(GT) {
        opening.complete(p, JSX_OPENING_FRAGMENT);
        children(p);
        closing_tag(p, None);
        p.leave();
        return Some(m.complete(p, JSX_FRAGMENT));
    }
    let name = tag_name(p);
    if p.at(LT) && p.dialect.typescript {
        types::type_args(p);
    }
    attributes(p);
    if p.eat(SLASH) {
        p.expect(GT);
        opening.abandon(p);
        p.leave();
        return Some(m.complete(p, JSX_SELF_CLOSING_ELEMENT));
    }
    p.expect(GT);
    opening.complete(p, JSX_OPENING_ELEMENT);
    children(p);
    closing_tag(p, Some(&name));
    p.leave();
    Some(m.complete(p, JSX_ELEMENT))
}

/// A tag name: `div`, `a:b` or `a.b.c`. Returns its text, for matching the closing tag.
fn tag_name(p: &mut P<'_, '_>) -> Vec<u8> {
    let mut text = Vec::new();
    if !p.at(IDENT) {
        p.error("identifier expected");
        return text;
    }
    let mut name = p.start();
    let part = |p: &mut P<'_, '_>, text: &mut Vec<u8>| {
        if p.at(IDENT) {
            text.extend_from_slice(p.current_text());
        }
        p.expect(IDENT);
    };
    part(p, &mut text);
    if p.at(COLON) {
        text.push(b':');
        p.bump();
        part(p, &mut text);
        name.complete(p, JSX_NAMESPACED_NAME);
        return text;
    }
    if !p.at(DOT) {
        name.abandon(p);
        return text;
    }
    loop {
        text.push(b'.');
        p.bump();
        part(p, &mut text);
        let done = name.complete(p, JSX_MEMBER_NAME);
        if !p.at(DOT) {
            return text;
        }
        name = done.precede(p);
    }
}

fn attributes(p: &mut P<'_, '_>) {
    while !p.at(SLASH) && !p.at(GT) && !p.at_eof() {
        if p.at(L_BRACE) {
            let m = p.start();
            p.bump();
            p.expect(DOT3);
            exprs::expr_allow_in(p);
            p.expect(R_BRACE);
            m.complete(p, JSX_SPREAD_ATTRIBUTE);
            continue;
        }
        if !p.at(IDENT) {
            p.error_and_skip("identifier expected", TokenSet::EMPTY);
            continue;
        }
        let m = p.start();
        let name = p.start();
        p.bump();
        if p.eat(COLON) {
            p.expect(IDENT);
            name.complete(p, JSX_NAMESPACED_NAME);
        } else {
            name.abandon(p);
        }
        if p.eat(EQ) {
            match p.current() {
                STRING => p.bump(),
                L_BRACE => {
                    let value = p.start();
                    p.bump();
                    // An empty expression is reported later.
                    if !p.at(R_BRACE) {
                        exprs::expr_allow_in(p);
                    }
                    p.expect(R_BRACE);
                    value.complete(p, JSX_EXPRESSION);
                }
                LT if p.at_jsx_start() => {
                    element(p);
                }
                _ => p.error("`{` expected"),
            }
        }
        m.complete(p, JSX_ATTRIBUTE);
    }
}

/// Text, expressions and elements up to the closing tag.
fn children(p: &mut P<'_, '_>) {
    loop {
        match p.current() {
            JSX_TEXT => p.bump(),
            L_BRACE => {
                let m = p.start();
                p.bump();
                if !p.at(R_BRACE) {
                    p.eat(DOT3);
                    exprs::expr_allow_in(p);
                }
                p.expect(R_BRACE);
                m.complete(p, JSX_EXPRESSION);
            }
            LT if p.nth_at(1, SLASH) => return,
            LT if p.at_jsx_start() => {
                element(p);
            }
            tx0_syntax::SyntaxKind::EOF => {
                p.error("JSX element has no corresponding closing tag");
                return;
            }
            _ => p.error_and_skip("unexpected token in JSX", TokenSet::EMPTY),
        }
    }
}

/// `</name>`, or `</>` when `opening` is `None`, for a fragment.
fn closing_tag(p: &mut P<'_, '_>, opening: Option<&[u8]>) {
    if !(p.at(LT) && p.nth_at(1, SLASH)) {
        return;
    }
    let m = p.start();
    p.bump();
    p.bump();
    let kind = match opening {
        None => JSX_CLOSING_FRAGMENT,
        Some(opening) => {
            if p.at(GT) {
                p.error("identifier expected");
            } else {
                let name = tag_name(p);
                if name != opening {
                    p.error(&format!(
                        "expected corresponding JSX closing tag for `{}`",
                        String::from_utf8_lossy(opening)
                    ));
                }
            }
            JSX_CLOSING_ELEMENT
        }
    };
    p.expect(GT);
    m.complete(p, kind);
}
