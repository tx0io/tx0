//! Tokens, trivia, unicode escapes and lexical errors.

mod support;

use tx0_java::JAVA;

/// Significant tokens as `KIND text`, without the final EOF.
fn tokens(text: &str) -> Vec<String> {
    let tree = support::check(text.as_bytes());
    let mut out: Vec<String> = tree
        .root()
        .tokens()
        .map(|token| format!("{} {}", JAVA.kind_name(token.kind()), String::from_utf8_lossy(token.text())))
        .map(|line| line.trim_end().to_owned())
        .collect();
    out.pop();
    out
}

fn kinds(text: &str) -> String {
    tokens(text).iter().map(|token| token.split(' ').next().unwrap().to_owned()).collect::<Vec<_>>().join(" ")
}

fn errors(text: &str) -> Vec<String> {
    tx0_java::parse(text.as_bytes()).errors().iter().map(|error| error.message.clone()).collect()
}

/// Errors of a literal in a field initializer, which parses if the literal is valid.
fn literal_errors(literal: &str) -> Vec<String> {
    errors(&format!("class A {{ Object x = {literal}; }}"))
}

#[test]
fn operators_and_punctuation() {
    let all = "( ) { } [ ] ; , . ... @ :: = > < ! ~ ? : -> == <= != && || ++ -- + - * / & | ^ % << += -= *= /= &= |= ^= %= <<=";
    let expected = "L_PAREN R_PAREN L_BRACE R_BRACE L_BRACK R_BRACK SEMICOLON COMMA DOT DOT3 AT COLON2 EQ GT LT \
        BANG TILDE QUESTION COLON ARROW EQ2 LT_EQ NEQ AMP2 PIPE2 PLUS2 MINUS2 PLUS MINUS STAR SLASH AMP PIPE \
        CARET PERCENT LT2 PLUS_EQ MINUS_EQ STAR_EQ SLASH_EQ AMP_EQ PIPE_EQ CARET_EQ PERCENT_EQ LT2_EQ";
    assert_eq!(kinds(all), expected);
}

/// `>` is always one token, so that `>>` can close two lists of type arguments; shifts and
/// comparisons are adjacent `>` and `=` tokens.
#[test]
fn greater_than_is_always_single() {
    assert_eq!(kinds(">> >>> >= >>= >>>="), "GT GT GT GT GT GT EQ GT GT EQ GT GT GT EQ");
}

#[test]
fn keywords_and_identifiers() {
    let reserved = "abstract assert boolean break byte case catch char class const continue default do double \
        else enum extends final finally float for goto if implements import instanceof int interface long native \
        new package private protected public return short static strictfp super switch synchronized this throw \
        throws transient try void volatile while true false null";
    let contextual = "exports module open opens permits provides record requires sealed to transitive uses var when \
        with yield";
    for keyword in reserved.split_whitespace().chain(contextual.split_whitespace()) {
        assert_eq!(tokens(keyword)[0], format!("{}_KW {keyword}", keyword.to_uppercase()));
    }
    assert_eq!(tokens("_"), ["UNDERSCORE _"]);
    assert_eq!(
        tokens("_x9 $a Ünïcödé δ π€ a\u{0}b"),
        ["IDENT _x9", "IDENT $a", "IDENT Ünïcödé", "IDENT δ", "IDENT π€", "IDENT a\0b"]
    );
    assert_eq!(kinds("classes Var VAR"), "IDENT IDENT IDENT");
    assert_eq!(kinds("non-sealed"), "IDENT MINUS SEALED_KW");
}

#[test]
fn number_literals() {
    let cases = [
        ("42", "INT_LITERAL"),
        ("0", "INT_LITERAL"),
        ("0755", "INT_LITERAL"),
        ("0b1010", "INT_LITERAL"),
        ("0xCafe_Babe", "INT_LITERAL"),
        ("1_000_000L", "INT_LITERAL"),
        ("0x7fffffffffffffffl", "INT_LITERAL"),
        ("1.5", "FLOAT_LITERAL"),
        ("1.", "FLOAT_LITERAL"),
        (".5", "FLOAT_LITERAL"),
        ("1e10", "FLOAT_LITERAL"),
        ("1E-3d", "FLOAT_LITERAL"),
        ("2f", "FLOAT_LITERAL"),
        ("0x1p-2", "FLOAT_LITERAL"),
        ("0x1.8P+3f", "FLOAT_LITERAL"),
        ("09.5", "FLOAT_LITERAL"),
    ];
    for (text, kind) in cases {
        assert_eq!(tokens(text), [format!("{kind} {text}")], "{text}");
        assert!(literal_errors(text).is_empty(), "{text}: {:?}", literal_errors(text));
    }
    // A `.` after digits belongs to the number, as in the compiler.
    assert_eq!(tokens("1.x"), ["FLOAT_LITERAL 1.", "IDENT x"]);
    assert_eq!(tokens("1.foo"), ["FLOAT_LITERAL 1.f", "IDENT oo"]);
}

#[test]
fn malformed_numbers() {
    for (text, message) in [
        ("09", "illegal digit in an octal literal"),
        ("1_", "illegal underscore"),
        ("0x_1", "illegal underscore"),
        ("1._5", "illegal underscore"),
        ("0x", "hexadecimal numbers must contain at least one hexadecimal digit"),
        ("0b", "binary numbers must contain at least one binary digit"),
        ("0b102", "illegal digit in a binary literal"),
        ("1e", "malformed floating-point literal"),
        ("0x1.8", "malformed floating-point literal"),
        ("2147483648", "integer number too large"),
        ("0x1_0000_0000", "integer number too large"),
        ("9223372036854775808L", "integer number too large"),
        ("1e999", "floating-point number too large"),
        ("1e-999", "floating-point number too small"),
        ("1e39f", "floating-point number too large"),
    ] {
        assert_eq!(literal_errors(text).first().map(String::as_str), Some(message), "{text}");
    }
    // The most negative values are written with a minus before their magnitude.
    assert!(literal_errors("-2147483648").is_empty());
    assert!(literal_errors("-9223372036854775808L").is_empty());
    assert!(!literal_errors("-(2147483648)").is_empty());
    assert!(literal_errors("0xFFFFFFFF").is_empty());
    assert!(literal_errors("0.0").is_empty());
}

#[test]
fn strings_characters_and_text_blocks() {
    assert_eq!(
        tokens(r#""" "a\tb\"c\\" "\0\377\s""#),
        [r#"STRING_LITERAL """#, r#"STRING_LITERAL "a\tb\"c\\""#, r#"STRING_LITERAL "\0\377\s""#]
    );
    assert_eq!(
        tokens(r"'a' '\n' '\'' 'é'"),
        ["CHAR_LITERAL 'a'", r"CHAR_LITERAL '\n'", r"CHAR_LITERAL '\''", "CHAR_LITERAL 'é'"]
    );
    let block = "\"\"\"\n  text \"quoted\" \"\"\n  more \\\n  \"\"\"";
    assert_eq!(tokens(block), [format!("TEXT_BLOCK {block}")]);
    assert!(literal_errors(block).is_empty());
    assert_eq!(kinds("\"\"\"   \n\"\"\" x"), "TEXT_BLOCK IDENT");
}

#[test]
fn malformed_literals() {
    for (text, message) in [
        ("\"abc", "unclosed string literal"),
        ("\"a\nb\"", "unclosed string literal"),
        ("\"\\q\"", "illegal escape character"),
        ("''", "empty character literal"),
        ("'ab'", "unclosed character literal"),
        ("'\n'", "illegal line end in character literal"),
        ("'😀'", "character literals hold one UTF-16 code unit"),
        ("\"\"\"text\"\"\"", "illegal text block open delimiter sequence, missing line terminator"),
        ("\"\"\"\nabc", "unclosed text block"),
    ] {
        assert_eq!(literal_errors(text).first().map(String::as_str), Some(message), "{text:?}");
    }
}

#[test]
fn comments_are_trivia() {
    let tree = support::check(b"/** Doc. */ /* block */ // line\nclass /**/ A {}");
    let comments: Vec<String> = tree
        .tokens()
        .iter()
        .enumerate()
        .flat_map(|(index, _)| {
            tree.token(tx0_syntax::TokenId(u32::try_from(index).unwrap()))
                .leading_trivia()
                .map(|piece| JAVA.kind_name(piece.kind()).to_owned())
                .collect::<Vec<_>>()
        })
        .filter(|kind| kind != "WHITESPACE")
        .collect();
    assert_eq!(comments, ["DOC_COMMENT", "BLOCK_COMMENT", "LINE_COMMENT", "BLOCK_COMMENT"]);
    assert_eq!(errors("class A {} /* open"), ["unclosed comment"]);
}

/// Unicode escapes are translated before tokens are formed, so they can spell keywords,
/// operators and line breaks. Tokens keep the text as written.
#[test]
fn unicode_escapes() {
    assert_eq!(tokens("\\u0063lass"), ["CLASS_KW \\u0063lass"]);
    assert_eq!(tokens("a \\u003d\\u003D b"), ["IDENT a", "EQ2 \\u003d\\u003D", "IDENT b"]);
    assert_eq!(tokens("\\uuuu0041"), ["IDENT \\uuuu0041"]);
    // A line comment ends at an escaped line feed.
    assert_eq!(tokens("// comment \\u000a int x"), ["INT_KW int", "IDENT x"]);
    // An even number of backslashes before `u` makes no escape.
    assert_eq!(tokens(r#""\\u0041""#), [r#"STRING_LITERAL "\\u0041""#]);
    assert!(literal_errors(r#""\\u0041""#).is_empty());
    // An escaped backslash pairs with a written one after it, as in the compiler.
    assert!(literal_errors(r#""\u005C\\u005C\]""#).is_empty());
    assert!(literal_errors(r#""\u005C\u005C""#).is_empty());
    // A surrogate pair of escapes is one character.
    assert!(literal_errors(r"'\uD83D\uDE00'").first().is_some_and(|e| e.contains("one UTF-16 code unit")));
    assert!(literal_errors(r"'\uD800'").is_empty());
    assert!(literal_errors(r#""\uD800\uDC00 \uDFFF""#).is_empty());
    assert!(literal_errors(r"'\u00G0'").contains(&"illegal unicode escape".to_owned()));
    assert!(literal_errors(r"'\u004'").contains(&"illegal unicode escape".to_owned()));
}

#[test]
fn byte_order_mark_and_end_of_file() {
    assert_eq!(tokens("\u{feff}class"), ["CLASS_KW class"]);
    assert_eq!(tokens("class A {}\u{1a}"), ["CLASS_KW class", "IDENT A", "L_BRACE {", "R_BRACE }"]);
    assert_eq!(errors("class A {}\u{1a} "), ["illegal character"]);
}

#[test]
fn unknown_characters() {
    assert_eq!(tokens("# ` \\"), ["UNKNOWN #", "UNKNOWN `", "UNKNOWN \\"]);
    assert_eq!(tokens("§"), ["UNKNOWN §"]);
    let invalid = b"class A { \xff }";
    let tree = support::check(invalid);
    assert_eq!(tree.errors()[0].message, "invalid UTF-8");
}
