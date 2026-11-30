//! Whether a header is written in C++, for headers named `.h`, which C and C++ share.
//!
//! The extension does not say which language a `.h` header is in, and most trees hold
//! headers of only one. The checker gives such a header to the language with more files of
//! its own in the tree, which is wrong for the C++ headers of a library vendored into a C
//! project, and for the C headers of a C++ one. [`written_in_cpp`] reads the text for what
//! only C++ has, so that the C++ headers of a C tree are parsed as C++.
//!
//! What counts is written in the code outside comments, strings and directives, and outside
//! conditional groups whose condition names `__cplusplus`, or a macro with `CXX` in its
//! name, which C headers use to declare themselves to C++ (`extern "C" {`, C++ overloads
//! of their functions, or C++ classes for the structures of a C interface). Each of these is
//! enough on its own:
//!
//! - `namespace` followed by a name, `{` or `=`, and `using namespace`;
//! - `template <`;
//! - `extern` followed by a string, a linkage specification as `extern "C" {`;
//! - `class` with a name and `{`, `:` or `final`, which is a class definition;
//! - `struct` with a name and `:` and a name, which is a base class;
//! - an access specifier `public:`, `private:` or `protected:` where a member may start;
//! - `using` with a name and `=` or `::`, an alias or a using declaration;
//! - `operator` followed by an operator or `(`.
//!
//! Two qualified names, a name `::` a name, are also enough; C has `::` only in attributes,
//! inside `[[` and `]]`, which do not count.
//!
//! A header with Objective-C in it, `@interface`, `@implementation`, `@protocol` or `@end`
//! at the start of a line, or an `#import`, is never taken for C++: Objective-C++ headers
//! hold both, and neither parser reads them.

/// Whether the text of a header is evidently C++ rather than C (see the module).
#[must_use]
pub fn written_in_cpp(text: &[u8]) -> bool {
    // Most headers of a C tree hold none of what could be C++, which bytes show without
    // reading the header token by token.
    if !may_be_cpp(text) {
        return false;
    }
    let scan = scan(text);
    !scan.objective_c && evident(&scan.tokens)
}

/// Whether the text could hold anything that [`evident`] takes for C++, judged from its
/// bytes alone and erring towards yes: a `::`, or one of the words it looks at followed by
/// what it needs there. Comments, strings and conditional groups are not told apart here,
/// and a comment or a line continuation right after a word counts as maybe.
fn may_be_cpp(text: &[u8]) -> bool {
    // A name, then spaces, then what `then` accepts.
    let named = |rest: &[u8], then: &dyn Fn(&[u8]) -> bool| {
        let len = rest.iter().take_while(|&&b| ident(b)).count();
        if len == 0 {
            return false;
        }
        let after = skip_space(&rest[len..]);
        unsure(after) || then(after)
    };
    let colon = |r: &[u8]| r.first() == Some(&b':');
    // The bytes are walked as [`scan`] walks them, without making tokens, and directive
    // lines, which give no tokens, are passed by looking for their line breaks eight bytes
    // at a time: in large headers of register definitions they are almost all of the text.
    let mut pos = 0;
    let mut line_start = true;
    while pos < text.len() {
        let byte = text[pos];
        if byte == b'\n' {
            line_start = true;
            pos += 1;
            continue;
        }
        if byte.is_ascii_whitespace() || (byte == b'\\' && text.get(pos + 1) == Some(&b'\n')) {
            pos += 1;
            continue;
        }
        if byte == b'/' && text.get(pos + 1) == Some(&b'/') {
            pos = line_end_fast(text, pos);
            continue;
        }
        if byte == b'/' && text.get(pos + 1) == Some(&b'*') {
            pos = find(text, pos + 2, b"*/").map_or(text.len(), |end| end + 2);
            continue;
        }
        if line_start && byte == b'#' {
            pos = line_end_fast(text, pos);
            continue;
        }
        line_start = false;
        if byte == b'"' || (byte == b'\'' && !text[..pos].last().is_some_and(u8::is_ascii_alphanumeric)) {
            pos = literal_end(text, pos);
            continue;
        }
        if byte == b':' && text.get(pos + 1) == Some(&b':') {
            return true;
        }
        if !ident(byte) {
            pos += 1;
            continue;
        }
        let len = text[pos..].iter().take_while(|&&b| ident(b)).count();
        let word = &text[pos..pos + len];
        pos += len;
        if byte.is_ascii_digit() || !(5..=9).contains(&len) {
            continue;
        }
        let rest = skip_space(&text[pos..]);
        let cpp = match word {
            // `namespace` with `{`, or with a name and `{` or `=`; `::` is found apart.
            b"namespace" => {
                unsure(rest)
                    || rest.first() == Some(&b'{')
                    || named(rest, &|r| matches!(r.first(), Some(b'{' | b'=')))
            }
            b"template" => unsure(rest) || rest.first() == Some(&b'<'),
            b"extern" => unsure(rest) || rest.first() == Some(&b'"'),
            b"class" => {
                unsure(rest)
                    || named(rest, &|r| matches!(r.first(), Some(b'{' | b':')) || r.starts_with(b"final"))
            }
            b"struct" => unsure(rest) || named(rest, &colon),
            b"public" | b"private" | b"protected" => unsure(rest) || colon(rest),
            b"using" => {
                unsure(rest) || rest.starts_with(b"namespace") || named(rest, &|r| r.first() == Some(&b'='))
            }
            // `operator` and a punctuator other than those that end an expression, or `==`
            // or `=(`.
            b"operator" => {
                unsure(rest)
                    || match rest.first() {
                        Some(b'=') => {
                            let after = skip_space(&rest[1..]);
                            unsure(after) || matches!(after.first(), Some(b'=' | b'('))
                        }
                        Some(&c) => !ident(c) && !matches!(c, b';' | b',' | b')' | b']' | b'}' | b'"'),
                        None => true,
                    }
            }
            _ => false,
        };
        if cpp {
            return true;
        }
    }
    false
}

/// [`line_end`], looking for line breaks eight bytes at a time.
fn line_end_fast(text: &[u8], mut pos: usize) -> usize {
    const ONES: u64 = 0x0101_0101_0101_0101;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    loop {
        // The next line break from `pos`.
        let mut at = pos;
        let found = loop {
            if let Some(chunk) = text.get(at..at + 8) {
                let word =
                    u64::from_le_bytes(chunk.try_into().expect("eight bytes")) ^ (ONES * u64::from(b'\n'));
                let zero = word.wrapping_sub(ONES) & !word & HIGH;
                if zero != 0 {
                    break Some(at + (zero.trailing_zeros() / 8) as usize);
                }
                at += 8;
            } else {
                break text[at.min(text.len())..].iter().position(|&b| b == b'\n').map(|i| at + i);
            }
        };
        let Some(newline) = found else { return text.len() };
        // A backslash right before the line break, or before `\r\n`, continues the line.
        let continued = (newline > pos && text[newline - 1] == b'\\')
            || (newline > pos + 1 && text[newline - 1] == b'\r' && text[newline - 2] == b'\\');
        if !continued {
            return newline;
        }
        pos = newline + 1;
    }
}

/// Whether the tokens that [`scan`] reads at the start of `rest` cannot be told from its
/// first byte: a comment, a directive, a line continuation, the end of the text, or a
/// number or character literal, which give no token at all.
fn unsure(rest: &[u8]) -> bool {
    match rest.first() {
        None => true,
        Some(&b) => matches!(b, b'/' | b'\\' | b'#' | b'\'') || b.is_ascii_digit(),
    }
}

/// Whether a byte belongs to a name as [`name_at`] reads one.
fn ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

/// The text after the spaces and line breaks at its start.
fn skip_space(text: &[u8]) -> &[u8] {
    let n = text.iter().take_while(|b| b.is_ascii_whitespace()).count();
    &text[n..]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token<'a> {
    Name(&'a [u8]),
    Punct(&'a [u8]),
    /// A string literal.
    Str,
}

struct Scan<'a> {
    tokens: Vec<Token<'a>>,
    objective_c: bool,
}

/// How many tokens are read at most. A header shows its language in its first
/// declarations; the rest of a long file would only cost time.
const MAX_TOKENS: usize = 1 << 16;

fn scan(text: &[u8]) -> Scan<'_> {
    let mut tokens = Vec::new();
    let mut objective_c = false;
    // For each open conditional group: whether its condition, or one around it, names
    // `__cplusplus`.
    let mut groups: Vec<bool> = Vec::new();
    let mut pos = 0;
    let mut line_start = true;
    while pos < text.len() && tokens.len() < MAX_TOKENS {
        let byte = text[pos];
        if byte == b'\n' {
            line_start = true;
            pos += 1;
            continue;
        }
        if byte.is_ascii_whitespace() || (byte == b'\\' && text.get(pos + 1) == Some(&b'\n')) {
            pos += 1;
            continue;
        }
        if byte == b'/' && text.get(pos + 1) == Some(&b'/') {
            pos = line_end(text, pos);
            continue;
        }
        if byte == b'/' && text.get(pos + 1) == Some(&b'*') {
            pos = find(text, pos + 2, b"*/").map_or(text.len(), |end| end + 2);
            continue;
        }
        if line_start && byte == b'#' {
            let end = line_end(text, pos);
            directive(&text[pos + 1..end], &mut groups, &mut objective_c);
            pos = end;
            continue;
        }
        if line_start && byte == b'@' {
            let word = name_at(text, pos + 1);
            objective_c |= matches!(word, b"interface" | b"implementation" | b"protocol" | b"end");
        }
        line_start = false;
        let skipped = groups.last().copied().unwrap_or(false);
        if byte == b'"' || (byte == b'\'' && !text[..pos].last().is_some_and(u8::is_ascii_alphanumeric)) {
            if byte == b'"' && !skipped {
                tokens.push(Token::Str);
            }
            pos = literal_end(text, pos);
            continue;
        }
        if byte.is_ascii_alphabetic() || byte == b'_' || byte >= 0x80 {
            let word = name_at(text, pos);
            pos += word.len();
            if !skipped {
                tokens.push(Token::Name(word));
            }
            continue;
        }
        if byte.is_ascii_digit() {
            pos += name_at(text, pos).len().max(1);
            continue;
        }
        let len = if matches!(&text[pos..], [b':', b':', ..] | [b'[', b'[', ..] | [b']', b']', ..]) {
            2
        } else {
            1
        };
        if !skipped {
            tokens.push(Token::Punct(&text[pos..pos + len]));
        }
        pos += len;
    }
    Scan { tokens, objective_c }
}

/// Follows the conditional groups through a directive, without its `#`.
fn directive(body: &[u8], groups: &mut Vec<bool>, objective_c: &mut bool) {
    let start = body.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(body.len());
    let name = name_at(body, start);
    let around = groups.last().copied().unwrap_or(false);
    match name {
        b"if" | b"ifdef" | b"ifndef" => groups.push(around || names_cpp(body)),
        b"elif" | b"elifdef" | b"elifndef" => {
            if let Some(top) = groups.last_mut() {
                *top |= names_cpp(body);
            }
        }
        b"endif" => drop(groups.pop()),
        b"import" => *objective_c = true,
        _ => {}
    }
}

/// Whether the condition of a directive names `__cplusplus`, or a macro with `CXX` in its
/// name, as `WINPR_COM_CXX`, which headers for both languages use alike.
fn names_cpp(body: &[u8]) -> bool {
    find(body, 0, b"__cplusplus").is_some() || body.windows(3).any(|w| w.eq_ignore_ascii_case(b"cxx"))
}

/// Whether the tokens hold something only C++ has (see the module).
fn evident(tokens: &[Token<'_>]) -> bool {
    use Token::{Name, Punct, Str};
    let mut qualified = 0;
    let mut attribute = 0usize;
    for (i, token) in tokens.iter().enumerate() {
        let at = |k: usize| tokens.get(i + k).copied();
        let name = |k: usize| matches!(at(k), Some(Name(_)));
        let punct = |k: usize, p: &[u8]| at(k) == Some(Punct(p));
        let strong = match *token {
            Punct(b"[[") => {
                attribute += 1;
                false
            }
            Punct(b"]]") => {
                attribute = attribute.saturating_sub(1);
                false
            }
            Punct(b"::") if attribute == 0 && i > 0 && matches!(tokens[i - 1], Name(_)) && name(1) => {
                qualified += 1;
                qualified >= 2
            }
            Name(b"namespace") => {
                (name(1) && (punct(2, b"{") || punct(2, b"=") || punct(2, b"::")))
                    || punct(1, b"{")
                    || (i > 0 && tokens[i - 1] == Name(b"using") && name(1))
            }
            Name(b"template") => punct(1, b"<"),
            Name(b"extern") => at(1) == Some(Str),
            Name(b"class") => name(1) && (punct(2, b"{") || punct(2, b":") || at(2) == Some(Name(b"final"))),
            Name(b"struct") => name(1) && punct(2, b":") && name(3),
            Name(b"public" | b"private" | b"protected") => {
                punct(1, b":") && i > 0 && matches!(tokens[i - 1], Punct(b"{" | b";" | b"}" | b":"))
            }
            Name(b"using") => name(1) && (punct(2, b"=") || punct(2, b"::")),
            Name(b"operator") => {
                (matches!(at(1), Some(Punct(p)) if !matches!(p, b";" | b"," | b")" | b"]" | b"}" | b"="))
                    || (punct(1, b"=") && (punct(2, b"=") || punct(2, b"("))))
                    && i > 0
                    && matches!(tokens[i - 1], Name(_) | Punct(b"::" | b"&" | b"*"))
            }
            _ => false,
        };
        if strong {
            return true;
        }
    }
    false
}

/// The identifier or number at `pos`: letters, digits, `_` and bytes from 0x80 on.
fn name_at(text: &[u8], pos: usize) -> &[u8] {
    let len = text
        .get(pos..)
        .unwrap_or_default()
        .iter()
        .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_' || **b >= 0x80)
        .count();
    &text[pos.min(text.len())..pos.min(text.len()) + len]
}

/// Where the line at `pos` ends, past backslash continuations; comments do not end it.
fn line_end(text: &[u8], mut pos: usize) -> usize {
    while pos < text.len() {
        match text[pos] {
            b'\\' if text.get(pos + 1) == Some(&b'\n') => pos += 2,
            b'\\' if text.get(pos + 1) == Some(&b'\r') && text.get(pos + 2) == Some(&b'\n') => pos += 3,
            b'\n' => return pos,
            _ => pos += 1,
        }
    }
    pos
}

/// Where the string or character literal that starts at `pos` ends: after its closing
/// quote, or at the end of the line if it has none.
fn literal_end(text: &[u8], pos: usize) -> usize {
    let quote = text[pos];
    let mut at = pos + 1;
    while at < text.len() {
        match text[at] {
            b'\\' => at += 2,
            b'\n' => return at,
            b if b == quote => return at + 1,
            _ => at += 1,
        }
    }
    text.len()
}

fn find(text: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    text.get(from..)?.windows(needle.len()).position(|w| w == needle).map(|at| at + from)
}

#[cfg(test)]
mod tests {
    use super::written_in_cpp;

    #[test]
    fn cpp_headers_are_told_from_c_headers() {
        let cpp = [
            "namespace tvg { struct A; }",
            "template <typename T> struct Array { T* data; };",
            "class Shape { int x; };",
            "class Shape final : public Paint {};",
            "struct SceneIterator : Iterator { int n; };",
            "struct S {\npublic:\n int x;\n};",
            "using std::list;",
            "extern \"C\" {\nint f(void);\n}\n",
            "using Callback = void (*)(int);",
            "bool operator==(const A& a, const A& b);",
            "int f() { return a::b + c::d; }",
        ];
        for text in cpp {
            assert!(written_in_cpp(text.as_bytes()), "{text}");
        }
        let c = [
            "#ifdef __cplusplus\nextern \"C\" {\n#endif\nint f(void);\n#ifdef __cplusplus\n}\n#endif\n",
            "#if defined(__cplusplus)\nnamespace x { int y; }\n#else\nint y;\n#endif\n",
            "#ifdef WINPR_COM_CXX\nstruct I : public wIUnknown { virtual int f() = 0; };\n#endif\n",
            "struct device_class *class; int private;",
            "/* namespace x { */ int f(void);",
            "const char *s = \"template <x>\";",
            "struct s { unsigned a : 3; struct t b : 2; };",
            "[[gnu::always_inline]] static inline int f(void) { return 0; }",
            "int one = a::b;",
            "#define CLASS(x) class x {\nint z;",
            "int x = 1'000; int y = 'a';",
            "int operator = 3; s.operator = 4;",
        ];
        for text in c {
            assert!(!written_in_cpp(text.as_bytes()), "{text}");
        }
    }

    /// The bytes that are looked at first never say no where reading the tokens says yes.
    #[test]
    fn the_quick_look_at_the_bytes_agrees_with_the_tokens() {
        const PIECES: &[&str] = &[
            "class",
            "struct",
            "namespace",
            "template",
            "extern",
            "public",
            "private",
            "protected",
            "using",
            "operator",
            "final",
            "A",
            "b2",
            "3",
            "'x'",
            "\"C\"",
            ":",
            "::",
            "=",
            "{",
            "}",
            "<",
            ";",
            " ",
            "\n",
            "/* c */",
            "// c\n",
            "#if __cplusplus\n",
            "#endif\n",
            "#define X\n",
            "\\\n",
            "@interface",
            "[[",
            "]]",
            "&",
            "(",
            "\u{e9}",
        ];
        tx0_testkit::check("quick look agrees", 20_000, |g| {
            let n = g.int_in(0..=12usize);
            let text: String = (0..n).map(|_| PIECES[g.index(PIECES.len())]).collect();
            let scan = super::scan(text.as_bytes());
            let full = !scan.objective_c && super::evident(&scan.tokens);
            assert_eq!(written_in_cpp(text.as_bytes()), full, "{text:?}");
        });
    }

    #[test]
    fn objective_c_headers_are_not_cpp() {
        let objc = "#import <Foundation/Foundation.h>\nnamespace x {}\n@interface A : NSObject\n@end\n";
        assert!(!written_in_cpp(objc.as_bytes()));
        let objc = "@interface A : NSObject {\n@public\n int x;\n}\n@end\nclass B {};\n";
        assert!(!written_in_cpp(objc.as_bytes()));
    }
}
