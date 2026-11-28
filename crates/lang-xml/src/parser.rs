//! The XML grammar: elements, attributes and the prolog, with recovery from the mistakes
//! of hand-edited files.
//!
//! An end tag that does not match the open element closes it if it matches an element
//! further out, reporting the inner one as unclosed; otherwise it is an ERROR node.
//! Nesting deeper than [`MAX_DEPTH`] stays flat, so deep input cannot exhaust the stack.

use tx0_syntax::{Parser, SyntaxKind};

use crate::kind::*;

const MAX_DEPTH: u32 = 1024;

pub(crate) fn document(p: &mut Parser<'_>) {
    let mut open: Vec<Vec<u8>> = Vec::new();
    while !p.at_eof() {
        content(p, &mut open);
    }
}

fn name_after(p: &Parser<'_>) -> Vec<u8> {
    if p.nth_at(1, NAME) { p.nth_text(1).to_vec() } else { Vec::new() }
}

/// One piece of content. Returns false, having consumed nothing, at an end tag of an
/// element further out.
fn content(p: &mut Parser<'_>, open: &mut Vec<Vec<u8>>) -> bool {
    match p.current() {
        TEXT | CDATA | PI | DOCTYPE => p.bump(),
        L_ANGLE => element(p, open),
        LT_SLASH => {
            let name = name_after(p);
            if open.contains(&name) {
                return false;
            }
            p.error(format!("`</{}>` closes no open element", String::from_utf8_lossy(&name)));
            let error = p.start();
            end_tag(p);
            error.complete(p, SyntaxKind::ERROR);
        }
        _ => {
            p.error("unexpected text");
            let error = p.start();
            p.bump();
            error.complete(p, SyntaxKind::ERROR);
        }
    }
    true
}

fn element(p: &mut Parser<'_>, open: &mut Vec<Vec<u8>>) {
    let element = p.start();
    let name = name_after(p);
    let empty = start_tag(p);
    if empty || p.at_eof() {
        if !empty {
            p.error(format!("`<{}>` is not closed", String::from_utf8_lossy(&name)));
        }
        element.complete(p, ELEMENT);
        return;
    }
    if !p.enter(MAX_DEPTH) {
        p.error("nesting is too deep");
        element.complete(p, ELEMENT);
        return;
    }
    open.push(name);
    let mine = open.len();
    let mut closed = false;
    while !p.at_eof() {
        if p.at(LT_SLASH) && name_after(p) == open[mine - 1] {
            end_tag(p);
            closed = true;
            break;
        }
        if !content(p, open) {
            break;
        }
    }
    if !closed {
        p.error(format!("`<{}>` is not closed", String::from_utf8_lossy(&open[mine - 1])));
    }
    open.truncate(mine - 1);
    p.leave();
    element.complete(p, ELEMENT);
}

/// A start tag; returns whether it ends with `/>`.
fn start_tag(p: &mut Parser<'_>) -> bool {
    let tag = p.start();
    p.bump();
    p.expect(NAME);
    let empty = attributes(p);
    tag.complete(p, START_TAG);
    empty
}

fn end_tag(p: &mut Parser<'_>) {
    let tag = p.start();
    p.bump();
    p.expect(NAME);
    attributes(p);
    tag.complete(p, END_TAG);
}

fn attributes(p: &mut Parser<'_>) -> bool {
    loop {
        match p.current() {
            NAME => {
                let attribute = p.start();
                p.bump();
                if p.expect(EQ) {
                    p.expect(STRING);
                }
                attribute.complete(p, ATTRIBUTE);
            }
            R_ANGLE => {
                p.bump();
                return false;
            }
            SLASH_R_ANGLE => {
                p.bump();
                return true;
            }
            EQ | STRING | SyntaxKind::UNKNOWN => {
                p.error("expected an attribute name");
                let error = p.start();
                p.bump();
                error.complete(p, SyntaxKind::ERROR);
            }
            _ => {
                p.error("expected `>`");
                return false;
            }
        }
    }
}
