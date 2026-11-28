//! Tokens, trivia and lexical errors.

mod support;

use tx0_rust::RUST;

/// Significant tokens as `KIND text`, without the final EOF.
fn tokens(text: &str) -> Vec<String> {
    let tree = support::check(text.as_bytes());
    let mut out: Vec<String> = tree
        .root()
        .tokens()
        .map(|token| format!("{} {}", RUST.kind_name(token.kind()), String::from_utf8_lossy(token.text())))
        .map(|line| line.trim_end().to_owned())
        .collect();
    out.pop();
    out
}

fn kinds(text: &str) -> String {
    tokens(text).iter().map(|token| token.split(' ').next().unwrap().to_owned()).collect::<Vec<_>>().join(" ")
}

fn lex_errors(text: &str) -> Vec<String> {
    let lexed = tx0_rust::lex(text.as_bytes());
    lexed.errors().iter().map(|error| error.message.clone()).collect()
}

/// Trivia kinds in order, whitespace left out.
fn comments(text: &str) -> Vec<String> {
    let tree = support::check(text.as_bytes());
    tree.root()
        .tokens()
        .flat_map(|token| token.leading_trivia().collect::<Vec<_>>())
        .filter(|piece| RUST.kind_name(piece.kind()) != "WHITESPACE")
        .map(|piece| format!("{} {}", RUST.kind_name(piece.kind()), String::from_utf8_lossy(piece.text())))
        .collect()
}

#[test]
fn operators_and_punctuation() {
    let all = "( ) { } [ ] ; , . .. ... ..= @ # ~ ? : :: $ = == => ! != < <= << <<= - -> & && | || + * / ^ % \
        += -= *= /= %= ^= &= |= _";
    let expected = "L_PAREN R_PAREN L_BRACE R_BRACE L_BRACK R_BRACK SEMICOLON COMMA DOT DOT2 DOT3 DOT2_EQ AT POUND \
        TILDE QUESTION COLON COLON2 DOLLAR EQ EQ2 FAT_ARROW BANG NEQ LT LT_EQ SHL SHL_EQ MINUS THIN_ARROW AMP AMP2 \
        PIPE PIPE2 PLUS STAR SLASH CARET PERCENT PLUS_EQ MINUS_EQ STAR_EQ SLASH_EQ PERCENT_EQ CARET_EQ AMP_EQ \
        PIPE_EQ UNDERSCORE";
    assert_eq!(kinds(all), expected);
}

/// `>` is always one token, so that `>>` can close two lists of generic arguments.
#[test]
fn greater_than_is_always_single() {
    assert_eq!(kinds(">> >= >>="), "GT GT GT EQ GT GT EQ");
}

#[test]
fn keywords_and_identifiers() {
    let strict = "as async await break const continue crate dyn else enum extern false fn for if impl in let loop \
        match mod move mut pub ref return self static struct super trait true type unsafe use where while";
    for keyword in strict.split_whitespace() {
        assert_eq!(tokens(keyword)[0], format!("{}_KW {keyword}", keyword.to_uppercase()));
    }
    assert_eq!(tokens("Self"), ["SELF_TYPE_KW Self"]);
    // Contextual and reserved words that old code uses as names stay identifiers.
    assert_eq!(kinds("union auto default macro_rules raw safe gen try yield box"), ["IDENT"; 10].join(" "));
    assert_eq!(
        tokens("_x9 Ünïcödé δ r#type r#match"),
        ["IDENT _x9", "IDENT Ünïcödé", "IDENT δ", "IDENT r#type", "IDENT r#match"]
    );
    assert_eq!(kinds("_ __"), "UNDERSCORE IDENT");
}

#[test]
fn number_literals() {
    let cases = [
        ("42", "INT"),
        ("1_000_000u64", "INT"),
        ("0xff_u8", "INT"),
        ("0o777", "INT"),
        ("0b1010_1010", "INT"),
        ("1f32", "INT"),
        ("1.5", "FLOAT"),
        ("1.", "FLOAT"),
        ("1e9", "FLOAT"),
        ("2.5E-3f64", "FLOAT"),
        ("1_0.0_1", "FLOAT"),
    ];
    for (text, kind) in cases {
        assert_eq!(tokens(text), [format!("{kind} {text}")], "{text}");
    }
    // A dot followed by a dot or a name is not a fraction.
    assert_eq!(kinds("1..2"), "INT DOT2 INT");
    assert_eq!(kinds("1.max(2)"), "INT DOT IDENT L_PAREN INT R_PAREN");
    // Tuple fields: a number after `.` is an integer.
    assert_eq!(kinds("t.0.1"), "IDENT DOT INT DOT INT");
    assert_eq!(kinds("1e"), "INT");
}

#[test]
fn character_and_string_literals() {
    let cases = [
        ("'a'", "CHAR"),
        ("'\\n'", "CHAR"),
        ("'\\''", "CHAR"),
        ("'\\u{1F600}'", "CHAR"),
        ("'é'", "CHAR"),
        ("b'x'", "BYTE"),
        ("b'\\x7f'", "BYTE"),
        ("\"a\\\"b\"", "STRING"),
        ("\"multi\nline\"", "STRING"),
        ("\"suffixed\"foo", "STRING"),
        ("r\"raw\\\"", "RAW_STRING"),
        ("r#\"has \"quotes\"\"#", "RAW_STRING"),
        ("r##\"a \"# b\"##", "RAW_STRING"),
        ("b\"bytes\"", "BYTE_STRING"),
        ("br#\"raw\"#", "RAW_BYTE_STRING"),
        ("c\"c string\"", "C_STRING"),
        ("cr\"raw c\"", "RAW_C_STRING"),
    ];
    for (text, kind) in cases {
        assert_eq!(tokens(text), [format!("{kind} {text}")], "{text}");
    }
}

#[test]
fn lifetimes_and_labels() {
    assert_eq!(
        tokens("'a 'static '_ 'r#fn"),
        ["LIFETIME 'a", "LIFETIME 'static", "LIFETIME '_", "LIFETIME 'r#fn"]
    );
    assert_eq!(kinds("'outer: loop {}"), "LIFETIME COLON LOOP_KW L_BRACE R_BRACE");
    assert_eq!(kinds("&'a T"), "AMP LIFETIME IDENT");
}

#[test]
fn comments_and_trivia() {
    let text = "#!/usr/bin/env run\n// line\n/// doc\n//! inner doc\n//// not doc\n/* a /* nested */ b */\n\
        /** doc block */\n/*! inner block */\n/**/\nfn f() {}";
    assert_eq!(
        comments(text),
        [
            "SHEBANG #!/usr/bin/env run",
            "LINE_COMMENT // line",
            "DOC_COMMENT /// doc",
            "DOC_COMMENT //! inner doc",
            "LINE_COMMENT //// not doc",
            "BLOCK_COMMENT /* a /* nested */ b */",
            "DOC_COMMENT /** doc block */",
            "DOC_COMMENT /*! inner block */",
            "BLOCK_COMMENT /**/",
        ]
    );
    // `#![` starts an inner attribute, not a shebang.
    assert_eq!(kinds("#![allow(x)]"), "POUND BANG L_BRACK IDENT L_PAREN IDENT R_PAREN R_BRACK");
}

#[test]
fn lexical_errors() {
    assert_eq!(lex_errors("\"open"), ["unclosed string literal"]);
    assert_eq!(lex_errors("r#\"open\""), ["unclosed raw string literal"]);
    assert_eq!(lex_errors("/* open /* nested */"), ["unclosed comment"]);
    assert_eq!(lex_errors("'ab'"), ["a character literal holds one character"]);
    assert_eq!(lex_errors("0x"), ["a number needs digits after its base"]);
    assert_eq!(lex_errors("\u{7f}"), ["unknown character"]);
    assert_eq!(lex_errors("a\u{ff}b").len(), 0);
    assert_eq!(lex_errors("\u{0}"), ["unknown character"]);
}

#[test]
fn invalid_utf8_is_one_unknown_token() {
    let text = b"fn \xff\xfe f";
    let tree = support::check(text);
    assert!(!tree.errors().is_empty());
}
