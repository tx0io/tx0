//! Tokens, trivia, logical lines, indentation, string forms and lexical errors.

mod support;

use tx0_python::PYTHON;
use tx0_syntax::TriviaClass;

/// Significant tokens as `KIND text`, or just `KIND` for empty tokens, without EOF.
fn tokens(text: &str) -> Vec<String> {
    let tree = support::check(text.as_bytes());
    let mut out: Vec<String> = tree
        .root()
        .tokens()
        .map(|token| format!("{} {}", PYTHON.kind_name(token.kind()), String::from_utf8_lossy(token.text())))
        .map(|line| line.trim_end().to_owned())
        .collect();
    out.pop();
    out
}

/// Token kinds only, without EOF.
fn kinds(text: &str) -> String {
    tokens(text).iter().map(|token| token.split(' ').next().unwrap()).collect::<Vec<_>>().join(" ")
}

fn errors(text: &str) -> Vec<String> {
    tx0_python::parse(text.as_bytes()).errors().iter().map(|error| error.message.clone()).collect()
}

#[test]
fn operators_and_delimiters() {
    let all = "+ - * ** / // % @ << >> & | ^ ~ := < > <= >= == != ( ) [ ] { } , : . ... ; = -> \
        += -= *= **= /= //= %= @= &= |= ^= <<= >>=";
    let expected = "PLUS MINUS STAR STAR_STAR SLASH SLASH_SLASH PERCENT AT SHL SHR AMP PIPE CARET TILDE \
        COLON_EQ LT GT LT_EQ GT_EQ EQ_EQ BANG_EQ L_PAREN R_PAREN L_BRACK R_BRACK L_BRACE R_BRACE COMMA COLON \
        DOT ELLIPSIS SEMICOLON EQ ARROW PLUS_EQ MINUS_EQ STAR_EQ STAR_STAR_EQ SLASH_EQ SLASH_SLASH_EQ \
        PERCENT_EQ AT_EQ AMP_EQ PIPE_EQ CARET_EQ SHL_EQ SHR_EQ NEWLINE";
    assert_eq!(kinds(all), expected);
}

#[test]
fn longest_match_wins() {
    assert_eq!(kinds("a**=b"), "IDENT STAR_STAR_EQ IDENT NEWLINE");
    assert_eq!(kinds("a//=b"), "IDENT SLASH_SLASH_EQ IDENT NEWLINE");
    assert_eq!(kinds("a->b"), "IDENT ARROW IDENT NEWLINE");
    assert_eq!(kinds("x....y"), "IDENT ELLIPSIS DOT IDENT NEWLINE");
    assert_eq!(kinds("a<>b"), "IDENT LT GT IDENT NEWLINE");
}

#[test]
fn keywords_and_soft_keywords() {
    let keywords = "False None True and as assert async await break class continue def del elif else \
        except finally for from global if import in is lambda nonlocal not or pass raise return try while \
        with yield";
    for keyword in keywords.split_whitespace() {
        assert_eq!(tokens(keyword)[0], format!("{}_KW {keyword}", keyword.to_uppercase()), "{keyword}");
    }
    for soft in ["match", "case", "type", "_", "print", "self"] {
        assert_eq!(tokens(soft)[0], format!("IDENT {soft}"));
    }
    assert_eq!(tokens("_x9 Ünïcödé δ")[..3], ["IDENT _x9", "IDENT Ünïcödé", "IDENT δ"]);
    assert_eq!(tokens("classes Nonetheless")[..2], ["IDENT classes", "IDENT Nonetheless"]);
}

#[test]
fn number_literals() {
    let cases = [
        ("0", "INT"),
        ("00", "INT"),
        ("0_0", "INT"),
        ("42", "INT"),
        ("1_000_000", "INT"),
        ("0x_dead_BEEF", "INT"),
        ("0O777", "INT"),
        ("0b1010", "INT"),
        ("0b_1", "INT"),
        ("1.5", "FLOAT"),
        ("1.", "FLOAT"),
        (".5", "FLOAT"),
        ("09.5", "FLOAT"),
        ("1e10", "FLOAT"),
        ("1E-5", "FLOAT"),
        ("1.e5", "FLOAT"),
        ("1_0.0_1e+1_0", "FLOAT"),
        ("2j", "IMAG"),
        ("1.5J", "IMAG"),
        ("1e3j", "IMAG"),
        (".5j", "IMAG"),
        ("0777j", "IMAG"),
    ];
    for (literal, kind) in cases {
        assert_eq!(tokens(literal), [format!("{kind} {literal}"), "NEWLINE".into()], "{literal}");
        assert!(errors(literal).is_empty(), "{literal}: {:?}", errors(literal));
    }
}

/// A number may touch a keyword that can follow an operand, but no other letters.
#[test]
fn numbers_followed_by_keywords() {
    assert_eq!(kinds("1if x else 2"), "INT IF_KW IDENT ELSE_KW INT NEWLINE");
    assert_eq!(kinds("[0o1for x in y]"), "L_BRACK INT FOR_KW IDENT IN_KW IDENT R_BRACK NEWLINE");
    // As in `CPython`, hexadecimal digits come first.
    assert_eq!(kinds("0x1for"), "INT OR_KW NEWLINE");
    assert!(errors("1if x else 2").is_empty());
}

#[test]
fn malformed_numbers_stay_one_token() {
    let cases = [
        ("1abc", "invalid decimal literal"),
        ("0x", "invalid hexadecimal literal"),
        ("0xg", "invalid hexadecimal literal"),
        ("0o", "invalid octal literal"),
        ("0b102", "invalid digit '2' in binary literal"),
        ("0o8", "invalid digit '8' in octal literal"),
        ("1__0", "invalid decimal literal"),
        ("1_", "invalid decimal literal"),
        ("1_e5", "invalid decimal literal"),
        ("1e", "invalid decimal literal"),
        ("1.real", "invalid decimal literal"),
        ("1._1", "invalid decimal literal"),
        (
            "01",
            "leading zeros in decimal integer literals are not permitted; use an 0o prefix for octal integers",
        ),
    ];
    for (literal, message) in cases {
        assert_eq!(tokens(literal).len(), 2, "{literal} is one token: {:?}", tokens(literal));
        assert_eq!(errors(literal), [message], "{literal}");
    }
    assert_eq!(errors("1e-_5")[0], "invalid decimal literal");
}

#[test]
fn string_literals() {
    let valid = [
        "''",
        "\"\"",
        "'''a\n'b'\n\"c\"'''",
        "\"\"\"\"\"\"",
        "r'\\d+'",
        "R'\\''",
        "b'\\x00'",
        "rb'raw'",
        "Rb'a'",
        "bR'a'",
        "BR'a'",
        "u'text'",
        "'\\N{BULLET} \\u00e9 \\U0001F600 \\x41 \\777 \\q'",
        "'line \\\ncontinued'",
        "'\\ud800'",
        "b'\\u1234 \\N'",
        "'日本語'",
    ];
    for literal in valid {
        assert_eq!(tokens(literal), [format!("STRING {literal}").trim_end().to_owned(), "NEWLINE".into()]);
        assert!(errors(literal).is_empty(), "{literal}: {:?}", errors(literal));
    }
}

#[test]
fn only_valid_prefixes_start_strings() {
    assert_eq!(kinds("ur'x'"), "IDENT STRING NEWLINE");
    assert_eq!(kinds("bu'x'"), "IDENT STRING NEWLINE");
    assert_eq!(kinds("tb'x'"), "IDENT STRING NEWLINE");
    assert_eq!(kinds("rr'x'"), "IDENT STRING NEWLINE");
    assert_eq!(kinds("print'x'"), "IDENT STRING NEWLINE");
}

#[test]
fn malformed_strings() {
    let cases = [
        ("'\\x4'", "truncated \\xXX escape"),
        ("'\\u12'", "truncated \\uXXXX escape"),
        ("'\\U0001F6'", "truncated \\UXXXXXXXX escape"),
        ("'\\U00110000'", "illegal Unicode character"),
        ("'\\N{BULLET'", "malformed \\N character escape"),
        ("'\\N{}'", "malformed \\N character escape"),
        ("'\\N'", "malformed \\N character escape"),
        ("b'\\x'", "truncated \\xXX escape"),
        ("b'caf\u{e9}'", "bytes can only contain ASCII literal characters"),
        ("'open", "unterminated string literal"),
        ("'''open", "unterminated triple-quoted string literal"),
        ("f'open", "unterminated f-string literal"),
        ("t'''open", "unterminated triple-quoted t-string literal"),
    ];
    for (literal, message) in cases {
        assert!(errors(literal).contains(&message.to_owned()), "{literal}: {:?}", errors(literal));
    }
    assert_eq!(tokens("'abc\nx"), ["STRING 'abc", "NEWLINE", "IDENT x", "NEWLINE"]);
}

#[test]
fn fstrings_are_split_into_parts() {
    assert_eq!(
        tokens("f'a{x!r:>{w}}b'"),
        [
            "FSTRING_START f'",
            "FSTRING_MIDDLE a",
            "L_BRACE {",
            "IDENT x",
            "BANG !",
            "IDENT r",
            "COLON :",
            "FSTRING_MIDDLE >",
            "L_BRACE {",
            "IDENT w",
            "R_BRACE }",
            "R_BRACE }",
            "FSTRING_MIDDLE b",
            "FSTRING_END '",
            "NEWLINE",
        ]
    );
    assert_eq!(kinds("t'{x}'"), "TSTRING_START L_BRACE IDENT R_BRACE TSTRING_END NEWLINE");
    assert_eq!(kinds("rf\"\"\"{x}\"\"\""), "FSTRING_START L_BRACE IDENT R_BRACE FSTRING_END NEWLINE");
}

#[test]
fn fstring_text_rules() {
    // Doubled braces are text, and so is a named escape with its braces.
    assert_eq!(kinds("f'{{x}} \\N{BULLET}'"), "FSTRING_START FSTRING_MIDDLE FSTRING_END NEWLINE");
    // In a raw f-string the braces after `\N` open a field.
    assert_eq!(kinds("rf'\\N{x}'"), "FSTRING_START FSTRING_MIDDLE L_BRACE IDENT R_BRACE FSTRING_END NEWLINE");
    // The same quotes may be used inside a field, as in PEP 701.
    assert_eq!(kinds("f'{'a'}'"), "FSTRING_START L_BRACE STRING R_BRACE FSTRING_END NEWLINE");
    // `:` starts the format specification only outside brackets in the field.
    assert_eq!(
        kinds("f'{a[1:2]}'"),
        "FSTRING_START L_BRACE IDENT L_BRACK INT COLON INT R_BRACK R_BRACE FSTRING_END NEWLINE"
    );
    assert_eq!(
        kinds("f'{x:=10}'"),
        "FSTRING_START L_BRACE IDENT COLON FSTRING_MIDDLE R_BRACE FSTRING_END NEWLINE"
    );
    // `!=` is a comparison, `!` before a name a conversion.
    assert_eq!(kinds("f'{a!=b}'"), "FSTRING_START L_BRACE IDENT BANG_EQ IDENT R_BRACE FSTRING_END NEWLINE");
    // In a format specification `{` always opens a field.
    assert_eq!(
        kinds("f'{x:{{}}}'"),
        "FSTRING_START L_BRACE IDENT COLON L_BRACE L_BRACE R_BRACE R_BRACE R_BRACE FSTRING_END NEWLINE"
    );
    assert_eq!(errors("f'}'"), ["f-string: single '}' is not allowed"]);
    assert!(errors("f'{x:\n}'").iter().any(|error| error.contains("newlines are not allowed")));
    assert!(errors("f'''{x:\n}'''").is_empty());
    assert!(errors("f'{1 +\n 2}'").is_empty());
    assert_eq!(errors("f'{x:{y:{z:{w}}}}'"), ["f-string: expressions nested too deeply"]);
}

#[test]
fn logical_lines_and_indentation() {
    let text = "if x:\n    if y:\n        a\n\n    # comment\n    b\nc\n";
    assert_eq!(
        kinds(text),
        "IF_KW IDENT COLON NEWLINE INDENT IF_KW IDENT COLON NEWLINE INDENT IDENT NEWLINE DEDENT IDENT NEWLINE \
         DEDENT IDENT NEWLINE"
    );
    // Brackets suppress line breaks, a backslash joins lines, and the last line needs no
    // line break.
    assert_eq!(
        kinds("x = (1,\n 2)\ny = 1 + \\\n 2"),
        "IDENT EQ L_PAREN INT COMMA INT R_PAREN NEWLINE IDENT EQ INT PLUS INT NEWLINE"
    );
    // Blocks still open at the end of the file are closed there.
    assert_eq!(
        kinds("def f():\n  if x:\n    pass"),
        "DEF_KW IDENT L_PAREN R_PAREN COLON NEWLINE INDENT IF_KW IDENT COLON NEWLINE INDENT PASS_KW NEWLINE DEDENT DEDENT"
    );
    assert_eq!(kinds("\n\n  # only comments\n"), "");
}

/// Empty tokens sit right after the last token of the line, so the line break and the
/// indentation lead the next real token.
#[test]
fn empty_tokens_follow_the_line() {
    let tree = support::check(b"if x:  # note\n    y\n");
    let starts: Vec<(String, u32)> = tree
        .root()
        .tokens()
        .map(|token| (PYTHON.kind_name(token.kind()).to_owned(), token.text_range().start))
        .collect();
    assert_eq!(starts[3], ("NEWLINE".to_owned(), 5));
    assert_eq!(starts[4], ("INDENT".to_owned(), 5));
    assert_eq!(starts[5], ("IDENT".to_owned(), 18));
}

#[test]
fn tabs_count_to_the_next_multiple_of_eight() {
    assert!(errors("if x:\n\tif y:\n\t\tpass\n\tpass\n").is_empty());
    assert!(
        errors("if x:\n        a\n\tb\n")
            .iter()
            .any(|e| e == "inconsistent use of tabs and spaces in indentation")
    );
    assert!(
        errors("if x:\n\ta\n        b\n")
            .iter()
            .any(|e| e == "inconsistent use of tabs and spaces in indentation")
    );
    assert!(
        errors("if x:\n  a\n b\n").iter().any(|e| e == "unindent does not match any outer indentation level")
    );
}

/// Indentation continued over a backslash follows `CPython`: the column of the first
/// backslash counts, or the sum of the lines when it is in the first column.
#[test]
fn indentation_over_line_continuations() {
    assert!(errors("if x:\n  a\n  \\\ny\n").is_empty());
    assert!(errors("if x:\n  a\n\\\n  y\n").is_empty());
    assert_eq!(errors("\\\n e\n"), ["unexpected indent"]);
    assert!(errors("if x:\n  a\n    \\\n  y\n").contains(&"unexpected indent".to_owned()));
    assert_eq!(errors("x = 1 \\\n"), ["unexpected end of file after line continuation"]);
    assert!(errors("x = 1 \\\n\n").is_empty());
}

#[test]
fn nesting_limits_of_cpython() {
    let parens = |n: usize| format!("x = {}1{}", "(".repeat(n), ")".repeat(n));
    assert!(errors(&parens(200)).is_empty());
    assert_eq!(errors(&parens(201)), ["too many nested parentheses"]);
    let blocks = |n: usize| {
        let mut text = String::new();
        for depth in 0..=n {
            text.push_str(&" ".repeat(depth));
            text.push_str(if depth < n { "if x:\n" } else { "pass\n" });
        }
        text
    };
    assert!(errors(&blocks(99)).is_empty());
    assert_eq!(errors(&blocks(100)), ["too many levels of indentation"]);
}

#[test]
fn trivia_and_directives() {
    let tree =
        support::check(b"# type: ignore\nx = 1  #type:ignore[misc]\ny = 2  # type: int\nz = 3  # noqa\n");
    let comments: Vec<(String, TriviaClass)> = tree
        .root()
        .tokens()
        .flat_map(|token| token.leading_trivia().collect::<Vec<_>>())
        .filter(|piece| piece.class() != TriviaClass::Whitespace)
        .map(|piece| (String::from_utf8_lossy(piece.text()).into_owned(), piece.class()))
        .collect();
    assert_eq!(
        comments,
        [
            ("# type: ignore".to_owned(), TriviaClass::Directive),
            ("#type:ignore[misc]".to_owned(), TriviaClass::Directive),
            ("# type: int".to_owned(), TriviaClass::Comment),
            ("# noqa".to_owned(), TriviaClass::Comment),
        ]
    );
}

#[test]
fn encodings_and_line_ends() {
    assert_eq!(kinds("\u{feff}x"), "IDENT NEWLINE");
    assert_eq!(
        kinds("if x:\r\n  y\r\nz"),
        "IF_KW IDENT COLON NEWLINE INDENT IDENT NEWLINE DEDENT IDENT NEWLINE"
    );
    assert_eq!(kinds("if x:\r  y\rz"), "IF_KW IDENT COLON NEWLINE INDENT IDENT NEWLINE DEDENT IDENT NEWLINE");
    assert!(errors("x = 1\n\x0cdef f(): pass\n").is_empty());
    assert_eq!(errors("x = '\u{0}'"), ["source code cannot contain null bytes"]);
    let tree = support::check(b"x = '\xff'\n# \xfe\n");
    assert_eq!(tree.errors().len(), 2);
    assert!(tree.errors().iter().all(|error| error.message == "invalid UTF-8 encoding"));
}

#[test]
fn invalid_characters() {
    assert_eq!(errors("x = $"), ["invalid character '$'"]);
    assert_eq!(errors("x = 1 \\ 2"), ["unexpected character after line continuation character"]);
    assert_eq!(errors("x\u{a0}= 1"), ["invalid non-printable character U+00A0"]);
    assert_eq!(errors("x = €"), ["invalid character '€' (U+20AC)"]);
}
