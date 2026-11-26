//! A tiny language for testing the shared machinery: atoms and parenthesized lists, with
//! `;` comments and `;!` directives. Top-level lists are items.

#![allow(dead_code)]

use tx0_syntax::{Language, Lexed, Parser, SyntaxKind, SyntaxTree, TokenSet, TriviaClass};

tx0_syntax::kinds! {
    names: NAMES, descriptions: DESCRIPTIONS;
    L_PAREN: "`(`",
    R_PAREN: "`)`",
    ATOM: "atom",
    WHITESPACE: "whitespace",
    COMMENT: "comment",
    FILE: "file",
    LIST: "list",
}

pub(crate) static TOY: Language = Language {
    name: "toy",
    version: 1,
    kind_names: NAMES,
    kind_descriptions: DESCRIPTIONS,
    text_kinds: TokenSet::new(&[ATOM, SyntaxKind::UNKNOWN]),
    is_item: |kind, parent| kind == LIST && parent == FILE,
};

pub(crate) fn lex(text: &[u8]) -> Lexed {
    let mut lexed = Lexed::new(text);
    let mut i = 0;
    while i < text.len() {
        let start = i;
        match text[i] {
            b' ' | b'\n' | b'\t' => {
                while i < text.len() && matches!(text[i], b' ' | b'\n' | b'\t') {
                    i += 1;
                }
                lexed.trivia(WHITESPACE, TriviaClass::Whitespace, start);
            }
            b';' => {
                while i < text.len() && text[i] != b'\n' {
                    i += 1;
                }
                let class = if text.get(start + 1) == Some(&b'!') {
                    TriviaClass::Directive
                } else {
                    TriviaClass::Comment
                };
                lexed.trivia(COMMENT, class, start);
            }
            b'(' => {
                i += 1;
                lexed.token(L_PAREN, start);
            }
            b')' => {
                i += 1;
                lexed.token(R_PAREN, start);
            }
            c if c.is_ascii_alphanumeric() => {
                while i < text.len() && text[i].is_ascii_alphanumeric() {
                    i += 1;
                }
                lexed.token(ATOM, start);
            }
            _ => {
                i += 1;
                lexed.token(SyntaxKind::UNKNOWN, start);
                lexed.error(start, i, "unknown character");
            }
        }
    }
    lexed.finish(text.len());
    lexed
}

pub(crate) fn parse(text: &[u8]) -> SyntaxTree {
    parse_with(text, file)
}

pub(crate) fn parse_with(text: &[u8], grammar: fn(&mut Parser<'_>)) -> SyntaxTree {
    SyntaxTree::parse(&TOY, text, lex(text), FILE, grammar)
}

fn file(p: &mut Parser<'_>) {
    while !p.at_eof() {
        element(p);
    }
}

fn element(p: &mut Parser<'_>) {
    if p.at(L_PAREN) {
        list(p);
    } else if p.at(ATOM) {
        p.bump();
    } else {
        p.error_and_bump("expected atom or list", TokenSet::EMPTY);
    }
}

fn list(p: &mut Parser<'_>) {
    let m = p.start();
    p.bump();
    if p.enter(64) {
        while !p.at_eof() && !p.at(R_PAREN) {
            element(p);
        }
        p.leave();
    } else {
        p.error("nesting too deep");
    }
    p.expect(R_PAREN);
    m.complete(p, LIST);
}
