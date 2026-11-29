//! The Dockerfile grammar: a list of instructions, each up to its line break.

use tx0_syntax::{Parser, SyntaxKind};

use crate::kind::*;

pub(crate) fn dockerfile(p: &mut Parser<'_>) {
    while !p.at_eof() {
        if p.at(KEYWORD) {
            statement(p, true);
        } else {
            let m = p.start();
            p.error("expected an instruction");
            while !p.at_eof() && !p.at(KEYWORD) {
                p.bump();
            }
            m.complete(p, SyntaxKind::ERROR);
        }
    }
}

fn statement(p: &mut Parser<'_>, top: bool) {
    let m = p.start();
    let kind = instruction(p.current_text());
    p.bump();
    if kind == ONBUILD_INSTR && p.at(KEYWORD) {
        statement(p, false);
    } else {
        flags(p);
        match kind {
            FROM_INSTR => from(p),
            ENV_INSTR | LABEL_INSTR | ARG_INSTR => key_values(p),
            HEALTHCHECK_INSTR => healthcheck(p),
            _ => arguments(p),
        }
    }
    if top {
        if !p.eat(NEWLINE) {
            p.error("expected the end of the line");
        }
        while p.eat(HEREDOC_BODY) {}
    }
    m.complete(p, kind);
}

fn at_end(p: &Parser<'_>) -> bool {
    p.at(NEWLINE) || p.at_eof()
}

fn flags(p: &mut Parser<'_>) {
    while p.at(WORD) && p.current_text().starts_with(b"--") {
        let m = p.start();
        p.bump();
        m.complete(p, FLAG);
    }
}

fn from(p: &mut Parser<'_>) {
    if p.at(WORD) {
        let m = p.start();
        p.bump();
        m.complete(p, IMAGE);
    } else if !at_end(p) {
        p.error("expected an image");
    }
    if p.at(WORD) && p.current_text().eq_ignore_ascii_case(b"AS") {
        let m = p.start();
        p.bump();
        if !p.eat(WORD) {
            p.error("expected a stage name");
        }
        m.complete(p, ALIAS);
    }
    rest(p);
}

fn key_values(p: &mut Parser<'_>) {
    while p.at(WORD) {
        if p.current_text().contains(&b'=') {
            let m = p.start();
            p.bump();
            m.complete(p, KEY_VALUE);
        } else {
            p.bump();
        }
    }
    rest(p);
}

fn healthcheck(p: &mut Parser<'_>) {
    if p.at(WORD) && p.current_text().eq_ignore_ascii_case(b"NONE") {
        p.bump();
    } else if p.at(WORD) && p.current_text().eq_ignore_ascii_case(b"CMD") {
        p.bump();
        arguments(p);
    }
    rest(p);
}

fn arguments(p: &mut Parser<'_>) {
    if p.at(L_BRACK) {
        let m = p.start();
        p.bump();
        while !at_end(p) && !p.at(R_BRACK) {
            p.bump();
        }
        p.expect(R_BRACK);
        m.complete(p, EXEC_FORM);
    } else if p.at(WORD) {
        let m = p.start();
        while p.at(WORD) {
            p.bump();
        }
        m.complete(p, SHELL_FORM);
    }
    rest(p);
}

/// Whatever is left before the end of the line, which the grammar did not expect.
fn rest(p: &mut Parser<'_>) {
    if at_end(p) {
        return;
    }
    let m = p.start();
    p.error("unexpected text in the instruction");
    while !at_end(p) {
        p.bump();
    }
    m.complete(p, SyntaxKind::ERROR);
}
