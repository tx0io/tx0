//! Tokens, trivia, semicolon insertion and lexical errors.

mod support;

use tx0_go::GO;
use tx0_syntax::{SyntaxTree, TriviaClass};

/// Significant tokens as `KIND text`, without the final EOF.
fn tokens(text: &str) -> Vec<String> {
    let tree = support::check(text.as_bytes());
    let mut out: Vec<String> = tree
        .root()
        .tokens()
        .map(|token| format!("{} {}", GO.kind_name(token.kind()), String::from_utf8_lossy(token.text())))
        .map(|line| line.trim_end().to_owned())
        .collect();
    out.pop();
    out
}

fn errors(text: &str) -> Vec<String> {
    tx0_go::parse(text.as_bytes()).errors().iter().map(|error| error.message.clone()).collect()
}

/// Lexical errors only: the text is wrapped in a statement that parses.
fn literal_errors(literal: &str) -> Vec<String> {
    errors(&format!("package p\nvar _ = {literal}\n"))
}

#[test]
fn operators_and_punctuation() {
    let all = "+ - * / % & | ^ << >> &^ += -= *= /= %= &= |= ^= <<= >>= &^= && || <- ++ -- == != < <= > >= = := ! ~ ... ( ) [ ] { } , . ; :";
    let kinds: Vec<String> =
        tokens(all).into_iter().map(|t| t.split(' ').next().unwrap().to_owned()).collect();
    let expected = "PLUS MINUS STAR SLASH PERCENT AMP PIPE CARET SHL SHR AMP_CARET PLUS_EQ MINUS_EQ STAR_EQ \
        SLASH_EQ PERCENT_EQ AMP_EQ PIPE_EQ CARET_EQ SHL_EQ SHR_EQ AMP_CARET_EQ AMP_AMP PIPE_PIPE ARROW \
        PLUS_PLUS MINUS_MINUS EQ_EQ BANG_EQ LT LT_EQ GT GT_EQ EQ COLON_EQ BANG TILDE ELLIPSIS L_PAREN \
        R_PAREN L_BRACK R_BRACK L_BRACE R_BRACE COMMA DOT SEMICOLON COLON";
    assert_eq!(kinds.join(" "), expected);
}

#[test]
fn longest_match_wins() {
    assert_eq!(tokens("a<<=b"), ["IDENT a", "SHL_EQ <<=", "IDENT b", "SEMICOLON"]);
    assert_eq!(tokens("a&^=b"), ["IDENT a", "AMP_CARET_EQ &^=", "IDENT b", "SEMICOLON"]);
    assert_eq!(tokens("a<-b"), ["IDENT a", "ARROW <-", "IDENT b", "SEMICOLON"]);
    assert_eq!(tokens("a..b"), ["IDENT a", "DOT .", "DOT .", "IDENT b", "SEMICOLON"]);
    assert_eq!(tokens("x...)"), ["IDENT x", "ELLIPSIS ...", "R_PAREN )", "SEMICOLON"]);
}

#[test]
fn keywords_and_identifiers() {
    let keywords = "break case chan const continue default defer else fallthrough for func go goto if \
        import interface map package range return select struct switch type var";
    for keyword in keywords.split_whitespace() {
        let token = &tokens(keyword)[0];
        assert_eq!(token, &format!("{}_KW {keyword}", keyword.to_uppercase()));
    }
    assert_eq!(tokens("_x9 Ünïcödé δ"), ["IDENT _x9", "IDENT Ünïcödé", "IDENT δ", "SEMICOLON"]);
    assert_eq!(tokens("types functional")[..2], ["IDENT types", "IDENT functional"]);
}

#[test]
fn number_literals() {
    let cases = [
        ("42", "INT"),
        ("0", "INT"),
        ("0755", "INT"),
        ("0o755", "INT"),
        ("0O7", "INT"),
        ("0b1010", "INT"),
        ("0xBadFace", "INT"),
        ("1_000_000", "INT"),
        ("0x_1f", "INT"),
        ("1.5", "FLOAT"),
        ("1.", "FLOAT"),
        (".5", "FLOAT"),
        ("1e10", "FLOAT"),
        ("1E-3", "FLOAT"),
        ("0x1p-2", "FLOAT"),
        ("0x1.8p+1", "FLOAT"),
        ("0X.8P0", "FLOAT"),
        ("2i", "IMAG"),
        ("0i", "IMAG"),
        ("0123i", "IMAG"),
        ("1.5e3i", "IMAG"),
        ("0x1p4i", "IMAG"),
        ("0b11i", "IMAG"),
    ];
    for (literal, kind) in cases {
        assert_eq!(tokens(literal), [format!("{kind} {literal}"), "SEMICOLON".into()], "{literal}");
        assert!(literal_errors(literal).is_empty(), "{literal}: {:?}", literal_errors(literal));
    }
}

#[test]
fn malformed_numbers_stay_one_token() {
    let cases = [
        ("09", "invalid digit '9' in octal literal"),
        ("0b102", "invalid digit '2' in binary literal"),
        ("0o8", "invalid digit '8' in octal literal"),
        ("0x", "hexadecimal literal has no digits"),
        ("0b", "binary literal has no digits"),
        ("1e", "exponent has no digits"),
        ("0x1.5", "hexadecimal mantissa requires a 'p' exponent"),
        ("0b1.0", "invalid radix point in binary literal"),
        ("1p4", "'p' exponent requires hexadecimal mantissa"),
        ("1__0", "'_' must separate successive digits"),
        ("1_", "'_' must separate successive digits"),
    ];
    for (literal, message) in cases {
        let found = literal_errors(literal);
        assert_eq!(tokens(literal).len(), 2, "{literal} is one token");
        assert_eq!(found, [message], "{literal}");
    }
}

#[test]
fn string_and_rune_literals() {
    let valid = [
        r#""""#,
        r#""hello, world\n""#,
        r#""\a\b\f\n\r\t\v\\\"""#,
        r#""\000\377\x41é\U0001F600""#,
        "\"日本語\"",
        "`raw \\n with \"quotes\"`",
        "`spans\nlines`",
        "'a'",
        "'\\''",
        "'\\x00'",
        "'\\u12e4'",
        "'\\377'",
        "'本'",
    ];
    for literal in valid {
        assert!(literal_errors(literal).is_empty(), "{literal}: {:?}", literal_errors(literal));
        assert_eq!(tokens(literal).len(), 2, "{literal} is one token");
    }
}

#[test]
fn malformed_strings_and_runes() {
    let cases = [
        (r#""\q""#, "unknown escape sequence"),
        (r#""\'""#, "unknown escape sequence"),
        (r#"'\"'"#, "unknown escape sequence"),
        (r#""\400""#, "escape sequence is invalid Unicode code point"),
        (r#""\uD800""#, "escape sequence is invalid Unicode code point"),
        (r#""\U00110000""#, "escape sequence is invalid Unicode code point"),
        (r#""\x4g""#, "invalid character in escape sequence"),
        ("''", "invalid rune literal"),
        ("'ab'", "invalid rune literal"),
    ];
    for (literal, message) in cases {
        assert_eq!(literal_errors(literal), [message], "{literal}");
    }
    assert!(errors("package p\nvar _ = \"open\n").contains(&"string literal not terminated".to_owned()));
    assert!(errors("package p\nvar _ = 'x\n").contains(&"rune literal not terminated".to_owned()));
    assert!(errors("package p\nvar _ = `open").contains(&"raw string literal not terminated".to_owned()));
    assert!(errors("package p /* open").contains(&"comment not terminated".to_owned()));
}

#[test]
fn unterminated_string_stops_at_the_line_end() {
    assert_eq!(tokens("\"abc\nx"), ["STRING \"abc", "SEMICOLON", "IDENT x", "SEMICOLON"]);
}

/// The specification's rule: a newline after an identifier, a literal, one of four
/// keywords, `++`, `--`, or a closing bracket ends the statement.
#[test]
fn semicolons_are_inserted_at_line_ends() {
    for word in [
        "x",
        "1",
        "1.5",
        "1i",
        "'a'",
        "\"s\"",
        "`r`",
        "break",
        "continue",
        "fallthrough",
        "return",
        "++",
        "--",
        ")",
        "]",
        "}",
    ] {
        let lexed = tokens(&format!("{word}\nnext"));
        assert_eq!(lexed[1], "SEMICOLON", "after {word}");
    }
    for word in ["+", "(", "[", "{", ",", ".", "func", "if", ":=", "=", "&&"] {
        let lexed = tokens(&format!("{word}\nnext"));
        assert_ne!(lexed[1], "SEMICOLON", "after {word}");
    }
}

#[test]
fn inserted_semicolons_are_empty_and_follow_the_token() {
    let tree = support::check(b"x // c\ny");
    let semicolon = tree.root().tokens().nth(1).unwrap();
    assert_eq!(semicolon.text(), b"");
    assert_eq!(semicolon.text_range().to_range(), 1..1);
    let next = semicolon.next_token().unwrap();
    let trivia: Vec<_> = next.leading_trivia().map(|piece| piece.text().to_vec()).collect();
    assert_eq!(trivia, [b" ".to_vec(), b"// c".to_vec(), b"\n".to_vec()]);
}

#[test]
fn comments_and_end_of_file_insert_semicolons() {
    assert_eq!(tokens("x /* one line */ y"), ["IDENT x", "IDENT y", "SEMICOLON"]);
    assert_eq!(tokens("x /* two\nlines */ y"), ["IDENT x", "SEMICOLON", "IDENT y", "SEMICOLON"]);
    assert_eq!(tokens("x // to the end"), ["IDENT x", "SEMICOLON"]);
    assert_eq!(tokens("return"), ["RETURN_KW return", "SEMICOLON"]);
    assert_eq!(tokens("x;\ny"), ["IDENT x", "SEMICOLON ;", "IDENT y", "SEMICOLON"]);
}

fn trivia(text: &str) -> Vec<(String, TriviaClass)> {
    let tree: SyntaxTree = support::check(text.as_bytes());
    tree.root()
        .tokens()
        .flat_map(|token| token.leading_trivia().collect::<Vec<_>>())
        .filter(|piece| piece.class() != TriviaClass::Whitespace)
        .map(|piece| (String::from_utf8_lossy(piece.text()).into_owned(), piece.class()))
        .collect()
}

#[test]
fn directives_are_meaningful_trivia() {
    use TriviaClass::{Comment, Directive};
    let text = "//go:build linux\n// +build linux\n\n// Package p does things.\npackage p\n\n//go:noinline\n\
        //line foo.go:10\n/*line bar.go:1:1*/\n//export F\n// go:not-a-directive\nfunc F() {}\n";
    let classes: Vec<_> = trivia(text).into_iter().map(|(_, class)| class).collect();
    assert_eq!(classes, [Directive, Directive, Comment, Directive, Directive, Directive, Directive, Comment]);
}

#[test]
fn byte_order_mark_only_at_the_start() {
    assert!(errors("\u{feff}package p").is_empty());
    assert_eq!(tokens("\u{feff}package p")[0], "PACKAGE_KW package");
    assert_eq!(errors("package p\nvar _ = \u{feff}1"), ["invalid byte order mark"]);
}

#[test]
fn invalid_bytes_become_unknown_tokens() {
    assert_eq!(tokens("a @ b")[1], "UNKNOWN @");
    assert_eq!(tokens("a € b")[1], "UNKNOWN €");
    let invalid = support::check(b"package p\nvar _ = \xff\xfe");
    assert!(invalid.errors().iter().any(|error| error.message == "invalid UTF-8 encoding"));
    let in_string = support::check(b"package p\nvar _ = \"\xff\"\n");
    assert_eq!(in_string.errors().len(), 1);
    assert_eq!(in_string.errors()[0].message, "invalid UTF-8 encoding");
    let nul = support::check(b"package p\n// a\0b\nvar _ = \x00");
    assert_eq!(nul.errors().iter().filter(|error| error.message == "invalid character NUL").count(), 2);
}

/// Comments and raw strings are searched several bytes at a time, so their ends must be
/// found at every length and alignment.
#[test]
fn long_comments_and_raw_strings_end_where_they_should() {
    for len in 0..40 {
        let body = "x".repeat(len);
        assert_eq!(tokens(&format!("a // {body}\nb")), ["IDENT a", "SEMICOLON", "IDENT b", "SEMICOLON"]);
        assert_eq!(tokens(&format!("a /* {body} * / ** */ b")), ["IDENT a", "IDENT b", "SEMICOLON"]);
        let raw = format!("`{body}`");
        assert_eq!(
            tokens(&format!("{raw} b")),
            [format!("STRING {raw}"), "IDENT b".into(), "SEMICOLON".into()]
        );
    }
}
