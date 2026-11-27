//! Tokens, trivia and directives, as the parser receives them.

mod support;

use tx0_csharp::CSHARP;
use tx0_syntax::SyntaxTree;

/// The significant tokens of a text as `KIND text` pairs, EOF left out.
fn tokens(text: &str) -> Vec<String> {
    let tree = support::check(text.as_bytes());
    token_list(&tree)
}

fn token_list(tree: &SyntaxTree) -> Vec<String> {
    let count = tree.tokens().len() - 1;
    (0..count)
        .map(|i| {
            let token = tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap()));
            format!("{} {}", CSHARP.kind_name(token.kind()), String::from_utf8_lossy(token.text()))
        })
        .collect()
}

/// The trivia pieces of a text as `KIND text` pairs.
fn trivia(text: &str) -> Vec<String> {
    let tree = support::check(text.as_bytes());
    (0..tree.tokens().len())
        .flat_map(|i| {
            tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap())).leading_trivia().collect::<Vec<_>>()
        })
        .map(|piece| format!("{} {}", CSHARP.kind_name(piece.kind()), String::from_utf8_lossy(piece.text())))
        .collect()
}

#[test]
fn literals() {
    assert_eq!(
        tokens("1 0x1F_u 0b1010L 1.5e-3f 2m .5 1.ToString 'a' '\\n' '\\u0041'"),
        [
            "INT_LITERAL 1",
            "INT_LITERAL 0x1F_u",
            "INT_LITERAL 0b1010L",
            "REAL_LITERAL 1.5e-3f",
            "REAL_LITERAL 2m",
            "REAL_LITERAL .5",
            "INT_LITERAL 1",
            "DOT .",
            "IDENT ToString",
            "CHAR_LITERAL 'a'",
            "CHAR_LITERAL '\\n'",
            "CHAR_LITERAL '\\u0041'",
        ]
    );
}

#[test]
fn strings() {
    assert_eq!(
        tokens(r#""a\"b" @"c""d" """raw "" text""" "x"u8"#),
        [
            "STRING_LITERAL \"a\\\"b\"",
            "STRING_LITERAL @\"c\"\"d\"",
            "STRING_LITERAL \"\"\"raw \"\" text\"\"\"",
            "STRING_LITERAL \"x\"u8"
        ]
    );
}

#[test]
fn interpolated_strings_have_holes() {
    assert_eq!(
        tokens(r#"$"a{b,3:F2}c{{d}}{$"{e}"}""#),
        [
            "INTERP_START $\"",
            "INTERP_TEXT a",
            "INTERP_OPEN {",
            "IDENT b",
            "COMMA ,",
            "INT_LITERAL 3",
            "COLON :",
            "INTERP_FORMAT F2",
            "INTERP_CLOSE }",
            "INTERP_TEXT c{{d}}",
            "INTERP_OPEN {",
            "INTERP_START $\"",
            "INTERP_OPEN {",
            "IDENT e",
            "INTERP_CLOSE }",
            "INTERP_END \"",
            "INTERP_CLOSE }",
            "INTERP_END \"",
        ]
    );
    assert_eq!(
        tokens("$$\"\"\"{x} {{y}}\"\"\""),
        [
            "INTERP_START $$\"\"\"",
            "INTERP_TEXT {x} ",
            "INTERP_OPEN {{",
            "IDENT y",
            "INTERP_CLOSE }}",
            "INTERP_END \"\"\"",
        ]
    );
    // A conditional in a hole needs parentheses; their colon is not a format.
    assert_eq!(tokens("$\"{(a ? b : c)}\"").iter().filter(|t| t.starts_with("INTERP_FORMAT")).count(), 0);
}

#[test]
fn contextual_keywords_and_verbatim_names_are_identifiers() {
    assert_eq!(tokens("var async @class await"), ["IDENT var", "IDENT async", "IDENT @class", "IDENT await"]);
    assert_eq!(tokens("class"), ["CLASS_KW class"]);
}

#[test]
fn greater_than_is_always_one_token() {
    assert_eq!(tokens(">>= >="), ["GT >", "GT >", "EQ =", "GT >", "EQ ="]);
    assert_eq!(
        tokens("?? ??= ?. => -> .. ::"),
        [
            "QUESTION2 ??",
            "QUESTION2_EQ ??=",
            "QUESTION ?",
            "DOT .",
            "FAT_ARROW =>",
            "ARROW ->",
            "DOT2 ..",
            "COLON2 ::",
        ]
    );
}

#[test]
fn directives_and_inactive_text_are_trivia() {
    let text = "#if false\nint a;\n#elif X\nint b;\n#else\nint c;\n#endif\n";
    assert_eq!(
        tokens(text),
        ["IDENT int", "IDENT b", "SEMICOLON ;"].map(|t| t.replace("IDENT int", "INT_KW int"))
    );
    let pieces = trivia(text);
    assert!(pieces.contains(&"INACTIVE int a;\n".to_owned()), "{pieces:?}");
    assert!(pieces.contains(&"INACTIVE int c;\n".to_owned()), "{pieces:?}");
    assert!(pieces.contains(&"DIRECTIVE #elif X".to_owned()), "{pieces:?}");
    // Defined symbols are known, and nested groups in inactive text are followed.
    let defined = "#define A\n#if !A\n#if B\nx\n#endif\ny\n#else\nz\n#endif\n";
    assert_eq!(tokens(defined), ["IDENT z"]);
}

#[test]
fn a_hash_inside_a_line_is_not_a_directive() {
    assert_eq!(tokens("a #if"), ["IDENT a", "UNKNOWN #", "IF_KW if"]);
}

#[test]
fn comments() {
    assert_eq!(
        trivia("/// doc\n//// plain\n/** doc */ /**/ x"),
        [
            "DOC_COMMENT /// doc",
            "WHITESPACE \n",
            "LINE_COMMENT //// plain",
            "WHITESPACE \n",
            "DOC_COMMENT /** doc */",
            "WHITESPACE  ",
            "BLOCK_COMMENT /**/",
            "WHITESPACE  ",
        ]
    );
}
