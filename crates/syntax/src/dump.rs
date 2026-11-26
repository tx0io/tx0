use std::fmt::Write;

use crate::{SyntaxTree, TriviaClass, WalkEvent};

impl SyntaxTree {
    /// An indented listing of the tree for snapshot tests: one line per node, token and
    /// comment, with kind, byte range and, for tokens and comments, the text. Whitespace is
    /// left out. Errors follow at the end.
    ///
    /// ```text
    /// SOURCE_FILE 0..13
    ///   PACKAGE_CLAUSE 0..12
    ///     PACKAGE_KW 0..7 "package"
    ///     IDENT 8..12 "main"
    ///   SEMICOLON 12..12 ""
    ///   EOF 13..13 ""
    /// ```
    #[must_use]
    pub fn dump(&self) -> String {
        let mut out = String::new();
        let mut depth = 0;
        for event in self.root().preorder() {
            match event {
                WalkEvent::Enter(node) => {
                    line(&mut out, depth, format_args!("{node:?}"));
                    depth += 1;
                }
                WalkEvent::Leave(_) => depth -= 1,
                WalkEvent::Token(token) => {
                    for piece in
                        token.leading_trivia().filter(|piece| piece.class() != TriviaClass::Whitespace)
                    {
                        let class = if piece.class() == TriviaClass::Directive { " directive" } else { "" };
                        line(&mut out, depth, format_args!("{piece:?} {}{class}", quote(piece.text())));
                    }
                    line(&mut out, depth, format_args!("{token:?} {}", quote(token.text())));
                }
            }
        }
        for error in &self.errors {
            line(&mut out, 0, format_args!("error {error}"));
        }
        out
    }
}

fn line(out: &mut String, depth: usize, content: std::fmt::Arguments<'_>) {
    for _ in 0..depth {
        out.push_str("  ");
    }
    writeln!(out, "{content}").expect("writing to a String cannot fail");
}

fn quote(text: &[u8]) -> String {
    match std::str::from_utf8(text) {
        Ok(text) => format!("{text:?}"),
        Err(_) => format!("b\"{}\"", text.escape_ascii()),
    }
}
