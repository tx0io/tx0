//! Tokens, trivia, directives and lexical errors.

mod support;

use tx0_c::C;
use tx0_syntax::TriviaClass;

/// Significant tokens as `KIND text`, without the final EOF.
fn tokens(text: &str) -> Vec<String> {
    let tree = support::check(text.as_bytes());
    let mut out: Vec<String> = tree
        .root()
        .tokens()
        .map(|token| format!("{} {}", C.kind_name(token.kind()), String::from_utf8_lossy(token.text())))
        .map(|line| line.trim_end().to_owned())
        .collect();
    out.pop();
    out
}

fn kinds(text: &str) -> String {
    tokens(text).iter().map(|token| token.split(' ').next().unwrap().to_owned()).collect::<Vec<_>>().join(" ")
}

fn errors(text: &str) -> Vec<String> {
    tx0_c::parse(text.as_bytes()).errors().iter().map(|error| error.message.clone()).collect()
}

#[test]
fn operators_and_punctuation() {
    let all = "( ) { } [ ] ; , . ... -> ++ -- & * + - ~ ! / % << >> < > <= >= == != ^ | && || ? : = *= /= %= += -= \
        <<= >>= &= ^= |= ## #";
    let expected = "L_PAREN R_PAREN L_BRACE R_BRACE L_BRACK R_BRACK SEMICOLON COMMA DOT DOT3 ARROW PLUS2 MINUS2 AMP STAR \
        PLUS MINUS TILDE BANG SLASH PERCENT LT2 GT2 LT GT LT_EQ GT_EQ EQ2 NEQ CARET PIPE AMP2 PIPE2 QUESTION COLON EQ \
        STAR_EQ SLASH_EQ PERCENT_EQ PLUS_EQ MINUS_EQ LT2_EQ GT2_EQ AMP_EQ CARET_EQ PIPE_EQ HASH2 HASH";
    assert_eq!(kinds(&format!("x {all}")), format!("IDENT {expected}"));
}

#[test]
fn digraphs_are_their_punctuators() {
    assert_eq!(kinds("x <: :> <% %> %:%: %:"), "IDENT L_BRACK R_BRACK L_BRACE R_BRACE HASH2 HASH");
}

#[test]
fn keywords_and_their_spellings() {
    for (spelling, kind) in [
        ("inline", "INLINE_KW"),
        ("__inline", "INLINE_KW"),
        ("__inline__", "INLINE_KW"),
        ("_Bool", "BOOL_KW"),
        ("bool", "BOOL_KW"),
        ("__attribute", "ATTRIBUTE_KW"),
        ("__asm__", "ASM_KW"),
        ("_Static_assert", "STATIC_ASSERT_KW"),
        ("__thread", "THREAD_LOCAL_KW"),
        ("__typeof__", "TYPEOF_KW"),
        ("_Float128", "EXTENDED_FLOAT_KW"),
        ("__builtin_offsetof", "BUILTIN_KW"),
        ("__label__", "LABEL_KW"),
        ("_Atomic", "ATOMIC_KW"),
    ] {
        assert_eq!(tokens(spelling)[0], format!("{kind} {spelling}"));
    }
    assert_eq!(kinds("builtin_offsetof _inline Inline __int1288"), "IDENT IDENT IDENT IDENT");
}

#[test]
fn numbers_are_preprocessing_numbers() {
    assert_eq!(
        kinds("0 42 0x1F 017 0b101 10u 7LL 1'000 0xE+1 1e+5 .5 1. 0x1.8p-3 1.0f 1..2 08"),
        "INT_LITERAL INT_LITERAL INT_LITERAL INT_LITERAL INT_LITERAL INT_LITERAL INT_LITERAL INT_LITERAL INT_LITERAL \
         FLOAT_LITERAL FLOAT_LITERAL FLOAT_LITERAL FLOAT_LITERAL FLOAT_LITERAL FLOAT_LITERAL INT_LITERAL"
    );
}

#[test]
fn characters_and_strings_with_prefixes() {
    assert_eq!(
        tokens(r#"'a' L'b' u'c' U'd' u8'e' '\'' "s" L"t" u8"u" "a\"b" "\\""#),
        [
            "CHAR_LITERAL 'a'",
            "CHAR_LITERAL L'b'",
            "CHAR_LITERAL u'c'",
            "CHAR_LITERAL U'd'",
            "CHAR_LITERAL u8'e'",
            r"CHAR_LITERAL '\''",
            r#"STRING_LITERAL "s""#,
            r#"STRING_LITERAL L"t""#,
            r#"STRING_LITERAL u8"u""#,
            r#"STRING_LITERAL "a\"b""#,
            r#"STRING_LITERAL "\\""#,
        ]
    );
}

#[test]
fn unterminated_literals_end_at_the_line() {
    assert_eq!(kinds("x = \"abc\ny;"), "IDENT EQ STRING_LITERAL IDENT SEMICOLON");
    assert!(errors("char *x = \"abc\n;").contains(&"unterminated string".to_owned()));
    assert!(errors("char x = 'a\n;").contains(&"unterminated character literal".to_owned()));
    assert!(errors("char x = '';").contains(&"empty character literal".to_owned()));
    assert!(errors("int x; /* open").contains(&"unterminated comment".to_owned()));
}

#[test]
fn comments_and_continuations_are_trivia() {
    let tree = support::check(b"int /* a */ x; // b \\\n still b\nint \\\n y;");
    let trivia: Vec<String> = tree
        .root()
        .tokens()
        .flat_map(|token| token.leading_trivia().collect::<Vec<_>>())
        .filter(|piece| piece.class() != TriviaClass::Whitespace || C.kind_name(piece.kind()) != "WHITESPACE")
        .map(|piece| format!("{} {:?}", C.kind_name(piece.kind()), String::from_utf8_lossy(piece.text())))
        .collect();
    assert_eq!(
        trivia,
        [
            "BLOCK_COMMENT \"/* a */\"",
            "LINE_COMMENT \"// b \\\\\\n still b\"",
            "LINE_CONTINUATION \"\\\\\\n\""
        ]
    );
}

#[test]
fn identifiers_take_any_byte_from_0x80() {
    assert_eq!(kinds("größe $x \u{3bb}"), "IDENT IDENT IDENT");
    let tree = support::check(b"int \xff\xfe;");
    assert!(tree.errors().is_empty());
}

#[test]
fn stray_characters_are_unknown() {
    assert_eq!(kinds("@ ` \\"), "UNKNOWN UNKNOWN UNKNOWN");
    assert!(errors("int @x;").contains(&"unexpected character".to_owned()));
}

#[test]
fn a_directive_runs_to_the_end_of_its_line() {
    assert_eq!(
        kinds("#define A 1 \\\n + 2\nint x;"),
        "HASH IDENT IDENT INT_LITERAL PLUS INT_LITERAL INT_KW IDENT SEMICOLON"
    );
    // A comment spanning lines does not end it.
    let tree = support::check(b"#define A /* a\n b */ 1\nint x;");
    let define = tree.root().first_child().unwrap();
    assert_eq!(C.kind_name(define.kind()), "DEFINE_DIRECTIVE");
    assert_eq!(define.text(), b"#define A /* a\n b */ 1");
}

#[test]
fn hash_starts_a_directive_only_first_on_its_line() {
    let tree = support::check(b"  # define A\nint x; # y\n/* c */ #undef A\n");
    let kinds: Vec<_> = tree.root().children().map(|node| C.kind_name(node.kind())).collect();
    assert_eq!(kinds, ["DEFINE_DIRECTIVE", "DECLARATION", "ERROR", "UNDEF_DIRECTIVE"]);
    assert!(!tree.errors().is_empty(), "the `#` after `x;` is an error");
}

#[test]
fn header_names_after_include() {
    assert_eq!(tokens("#include <sys/types.h>")[2], "HEADER_NAME <sys/types.h>");
    assert_eq!(tokens("#if __has_include(<a.h>)")[4], "HEADER_NAME <a.h>");
    assert_eq!(kinds("#if a <b> c"), "HASH IF_KW IDENT LT IDENT GT IDENT");
}

#[test]
fn byte_order_mark_is_trivia() {
    assert_eq!(kinds("\u{feff}int x;"), "INT_KW IDENT SEMICOLON");
}
