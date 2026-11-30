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
    let scan = scan(text);
    !scan.objective_c && evident(&scan.tokens)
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

    #[test]
    fn objective_c_headers_are_not_cpp() {
        let objc = "#import <Foundation/Foundation.h>\nnamespace x {}\n@interface A : NSObject\n@end\n";
        assert!(!written_in_cpp(objc.as_bytes()));
        let objc = "@interface A : NSObject {\n@public\n int x;\n}\n@end\nclass B {};\n";
        assert!(!written_in_cpp(objc.as_bytes()));
    }
}
