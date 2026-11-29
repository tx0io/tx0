//! Text of any kind as a syntax tree: one token per line, with the lines that look like
//! comments as trivia.
//!
//! The pack reads files whatever their language, so it cannot parse them. It still needs a
//! tree, for positions and for the suppression comments of files that no language pack
//! handles, such as `.env` or `.properties` files. A line whose first characters are a
//! common comment marker (`#`, `//`, `;`, `--`, `<!--`, `/*`, `*` or `%`) is a comment.
//! For files a language pack handles, that pack's own tree decides what is a comment.

use tx0_syntax::{Language, Lexed, SyntaxTree, TokenSet, TriviaClass};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    COMMENT: "comment",
    LINE: "line",
    TEXT_FILE: "text file",
}

pub(crate) static TEXT: Language = Language {
    name: "text",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: TokenSet::new(&[LINE]),
    is_item: |_, _| false,
};

const MARKERS: &[&[u8]] = &[b"#", b"//", b";", b"--", b"<!--", b"/*", b"*", b"%"];

pub(crate) fn parse(text: &[u8]) -> SyntaxTree {
    let mut lexed = Lexed::new(text);
    let mut at = 0;
    while at < text.len() {
        let line_end = text[at..].iter().position(|&b| b == b'\n').map_or(text.len(), |i| at + i);
        let indent = text[at..line_end].iter().take_while(|&&b| matches!(b, b' ' | b'\t' | b'\r')).count();
        if indent > 0 {
            lexed.trivia(WHITESPACE, TriviaClass::Whitespace, at);
        }
        let content = at + indent;
        let mut end = line_end;
        if end > content && text[end - 1] == b'\r' {
            end -= 1;
        }
        if content < end {
            let line = &text[content..end];
            if MARKERS.iter().any(|m| line.starts_with(m)) {
                lexed.trivia(COMMENT, TriviaClass::Comment, content);
            } else {
                lexed.token(LINE, content);
            }
        }
        if end < text.len() {
            // The carriage return and newline that end the line.
            lexed.trivia(WHITESPACE, TriviaClass::Whitespace, end);
        }
        at = line_end + 1;
    }
    lexed.finish(text.len());
    SyntaxTree::parse(&TEXT, text, lexed, TEXT_FILE, |p| {
        while !p.at_eof() {
            p.bump();
        }
    })
}

/// The text of a comment without its marker.
pub(crate) fn comment_body(comment: &str) -> &str {
    for marker in ["<!--", "//", "/*", "--", "#", ";", "*", "%"] {
        if let Some(body) = comment.strip_prefix(marker) {
            return body.strip_suffix("-->").or_else(|| body.strip_suffix("*/")).unwrap_or(body);
        }
    }
    comment
}

#[cfg(test)]
mod tests {
    use super::{COMMENT, LINE, parse};
    use tx0_testkit::{Rng, for_each_seed};

    #[test]
    fn lines_are_tokens_and_comment_lines_trivia() {
        let text = "a=1\n  # note\r\n\nb = 2";
        let tree = parse(text.as_bytes());
        assert_eq!(tree.print(), text.as_bytes());
        let kinds: Vec<_> = tree.tokens().iter().map(|t| t.kind).filter(|k| *k == LINE).collect();
        assert_eq!(kinds.len(), 2);
        assert_eq!(tree.trivia().iter().filter(|t| t.kind == COMMENT).count(), 1);
        assert!(tree.validate().is_ok());
    }

    #[test]
    fn any_bytes_give_a_lossless_tree() {
        for_each_seed(500, |seed| {
            let mut rng = Rng::new(seed);
            let len = rng.index(200);
            let text: Vec<u8> = (0..len).map(|_| *rng.pick(b"ab #/\n\r\t;-*%<!")).collect();
            let tree = parse(&text);
            assert_eq!(tree.print(), text);
            assert!(tree.validate().is_ok());
        });
    }
}
