//! Syntax highlighting from tx0's own lexers: the tokens and trivia of a file's syntax
//! tree, classified by the names of their kinds.

use tx0_rule::LanguagePack;
use tx0_syntax::{SyntaxKind, TriviaClass};

/// What a piece of source text is, as far as colors go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    Plain,
    Keyword,
    Function,
    Str,
    Number,
    Comment,
    Directive,
    Punct,
}

/// The class of a token kind, from its name. Names follow the same conventions in every
/// language: keywords end in `_KW`, literals and comments say what they are.
fn classify(name: &str) -> Class {
    if name.ends_with("_KW") {
        Class::Keyword
    } else if name.contains("COMMENT") || name == "HASHBANG" || name == "INACTIVE" {
        Class::Comment
    } else if name.contains("STRING")
        || name.contains("TEMPLATE")
        || name.contains("CHAR_LITERAL")
        || matches!(name, "RUNE" | "TEXT_BLOCK" | "REGEX" | "HEADER_NAME" | "JSX_TEXT")
    {
        Class::Str
    } else if matches!(name, "INT" | "FLOAT" | "IMAG" | "NUMBER" | "BIGINT" | "INT_LITERAL" | "FLOAT_LITERAL")
    {
        Class::Number
    } else if matches!(name, "IDENT" | "PRIVATE_NAME" | "UNKNOWN" | "EOF" | "WHITESPACE" | "NEWLINE")
        || name.contains("INDENT")
    {
        Class::Plain
    } else if name.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') {
        Class::Punct
    } else {
        Class::Plain
    }
}

/// Classified pieces of a text: start offset and class, in order. Each piece ends where
/// the next begins.
#[derive(Clone, Debug, Default)]
pub(crate) struct Highlighted {
    pub(crate) pieces: Vec<(u32, Class)>,
}

impl Highlighted {
    /// The pieces that overlap `start..end`, clipped to it.
    pub(crate) fn within(
        &self,
        start: u32,
        end: u32,
        text_len: u32,
    ) -> impl Iterator<Item = (u32, u32, Class)> + '_ {
        let first = self.pieces.partition_point(|&(s, _)| s <= start).saturating_sub(1);
        let pieces = &self.pieces;
        (first..pieces.len()).map_while(move |i| {
            let (s, class) = pieces[i];
            if s >= end {
                return None;
            }
            let e = pieces.get(i + 1).map_or(text_len, |&(n, _)| n);
            Some((s.max(start), e.min(end), class))
        })
    }
}

pub(crate) fn highlight(pack: &LanguagePack, text: &str) -> Highlighted {
    let tree = (pack.parse)(text.as_bytes());
    let language = pack.language;
    let tokens = tree.tokens();
    let mut pieces: Vec<(u32, Class)> = Vec::with_capacity(tokens.len() + tree.trivia().len());
    for trivia in tree.trivia() {
        let class = match trivia.class {
            TriviaClass::Whitespace => Class::Plain,
            TriviaClass::Comment => Class::Comment,
            TriviaClass::Directive => Class::Directive,
        };
        let class = if class == Class::Plain { classify(language.kind_name(trivia.kind)) } else { class };
        pieces.push((trivia.start, class));
    }
    let significant: Vec<usize> = (0..tokens.len()).filter(|&i| tokens[i].kind != SyntaxKind::EOF).collect();
    for (n, &i) in significant.iter().enumerate() {
        let token = tokens[i];
        let name = language.kind_name(token.kind);
        let mut class = classify(name);
        // An identifier before an opening parenthesis is called or declared: a function.
        if name == "IDENT"
            && significant.get(n + 1).is_some_and(|&j| language.kind_name(tokens[j].kind) == "L_PAREN")
        {
            class = Class::Function;
        }
        pieces.push((token.start, class));
    }
    // Inserted tokens have no text; a stable sort keeps the piece that follows them.
    pieces.sort_by_key(|&(start, _)| start);
    pieces.dedup_by(|later, earlier| {
        if later.0 == earlier.0 {
            *earlier = *later;
            true
        } else {
            false
        }
    });
    Highlighted { pieces }
}

#[cfg(test)]
mod tests {
    use super::{Class, classify, highlight};

    #[test]
    fn kind_names_become_classes() {
        assert_eq!(classify("FUNC_KW"), Class::Keyword);
        assert_eq!(classify("LINE_COMMENT"), Class::Comment);
        assert_eq!(classify("STRING_LITERAL"), Class::Str);
        assert_eq!(classify("TEMPLATE_HEAD"), Class::Str);
        assert_eq!(classify("INT"), Class::Number);
        assert_eq!(classify("IDENT"), Class::Plain);
        assert_eq!(classify("L_PAREN"), Class::Punct);
    }

    #[test]
    fn go_source_is_classified() {
        let packs = crate::check::checker();
        let pack = packs.packs().iter().find(|p| p.handles("a.go")).unwrap();
        let text = "package main\n\n// hi\nfunc f() { return \"x\" + 1 }\n";
        let h = highlight(pack, text);
        let class_at = |needle: &str| {
            let at = u32::try_from(text.find(needle).unwrap()).unwrap();
            h.within(at, at + 1, u32::try_from(text.len()).unwrap()).next().unwrap().2
        };
        assert_eq!(class_at("package"), Class::Keyword);
        assert_eq!(class_at("// hi"), Class::Comment);
        assert_eq!(class_at("f()"), Class::Function);
        assert_eq!(class_at("\"x\""), Class::Str);
        assert_eq!(class_at("1 }"), Class::Number);
        assert_eq!(class_at("+ 1"), Class::Punct);
        assert_eq!(class_at("main"), Class::Plain);
    }
}
