//! Tokens of the cases where Kotlin's lexing is not obvious.

mod support;

use tx0_kotlin::KOTLIN;

/// The significant tokens of `text` as `KIND:text`, EOF left out.
fn tokens(text: &str) -> Vec<String> {
    let tree = support::check(text.as_bytes());
    let mut out = Vec::new();
    for token in tree
        .tokens()
        .iter()
        .enumerate()
        .map(|(i, _)| tree.token(tx0_syntax::TokenId(u32::try_from(i).expect("few tokens"))))
    {
        if token.kind() == tx0_syntax::SyntaxKind::EOF {
            break;
        }
        out.push(format!("{}:{}", KOTLIN.kind_name(token.kind()), String::from_utf8_lossy(token.text())));
    }
    out
}

fn assert_tokens(text: &str, expected: &[&str]) {
    assert_eq!(tokens(text), expected, "{text}");
}

#[test]
fn operators_made_of_several_characters() {
    assert_tokens("a !in b", &["IDENT:a", "NOT_IN:!in", "IDENT:b"]);
    assert_tokens("a !is B", &["IDENT:a", "NOT_IS:!is", "IDENT:B"]);
    assert_tokens("!isEmpty", &["BANG:!", "IDENT:isEmpty"]);
    assert_tokens("a as? B", &["IDENT:a", "AS_SAFE:as?", "IDENT:B"]);
    assert_tokens("a?.b ?: c!!", &["IDENT:a", "SAFE_DOT:?.", "IDENT:b", "ELVIS:?:", "IDENT:c", "BANG2:!!"]);
    assert_tokens("T?::f", &["IDENT:T", "QUESTION:?", "COLON2:::", "IDENT:f"]);
    assert_tokens("0..<n", &["INT_LITERAL:0", "RANGE_UNTIL:..<", "IDENT:n"]);
    assert_tokens("a === b !== c", &["IDENT:a", "EQ3:===", "IDENT:b", "NEQ2:!==", "IDENT:c"]);
    assert_tokens("a >= b", &["IDENT:a", "GT_EQ:>=", "IDENT:b"]);
}

#[test]
fn numbers() {
    for number in ["1", "1_000", "0xFF", "0b101", "1L", "2u", "3uL", "0xFFu"] {
        assert_tokens(number, &[&format!("INT_LITERAL:{number}")]);
    }
    for number in ["1.5", "1e10", "2.5f", ".5", "1.0E-3F", "1f"] {
        assert_tokens(number, &[&format!("FLOAT_LITERAL:{number}")]);
    }
    assert_tokens("1.toString()", &["INT_LITERAL:1", "DOT:.", "IDENT:toString", "L_PAREN:(", "R_PAREN:)"]);
    assert_tokens("1..2", &["INT_LITERAL:1", "RANGE:..", "INT_LITERAL:2"]);
}

#[test]
fn strings_and_templates() {
    assert_tokens(r#""plain \"x\"""#, &[r#"STRING_LITERAL:"plain \"x\"""#]);
    assert_tokens(
        r#""a$b${c}""#,
        &[
            "STRING_START:\"",
            "STRING_CONTENT:a",
            "DOLLAR:$",
            "IDENT:b",
            "TEMPLATE_START:${",
            "IDENT:c",
            "TEMPLATE_END:}",
            "STRING_END:\"",
        ],
    );
    assert_tokens(
        r#""${"in${x}"}""#,
        &[
            "STRING_START:\"",
            "TEMPLATE_START:${",
            "STRING_START:\"",
            "STRING_CONTENT:in",
            "TEMPLATE_START:${",
            "IDENT:x",
            "TEMPLATE_END:}",
            "STRING_END:\"",
            "TEMPLATE_END:}",
            "STRING_END:\"",
        ],
    );
    assert_tokens(
        r#""${ {} }""#,
        &[
            "STRING_START:\"",
            "TEMPLATE_START:${",
            "L_BRACE:{",
            "R_BRACE:}",
            "TEMPLATE_END:}",
            "STRING_END:\"",
        ],
    );
    assert_tokens("\"\"\"a\"\"\"\"", &["STRING_LITERAL:\"\"\"a\"\"\"\""]);
    assert_tokens(r#""\$x""#, &[r#"STRING_LITERAL:"\$x""#]);
    assert_tokens(
        r#"$$"$x $$y""#,
        &["STRING_START:$$\"", "STRING_CONTENT:$x ", "DOLLAR:$$", "IDENT:y", "STRING_END:\""],
    );
    assert_tokens(r#""$this""#, &["STRING_START:\"", "DOLLAR:$", "THIS_KW:this", "STRING_END:\""]);
}

#[test]
fn names_comments_and_shebang() {
    assert_tokens("`a b` élan", &["IDENT:`a b`", "IDENT:élan"]);
    assert_tokens("value data get", &["VALUE_KW:value", "DATA_KW:data", "GET_KW:get"]);
    assert_tokens("a /* x /* nested */ y */ b", &["IDENT:a", "IDENT:b"]);
    assert_tokens("#!/usr/bin/env kotlin\nval x", &["VAL_KW:val", "IDENT:x"]);
    assert_tokens(
        "'a' '\\n' '\\u0041'",
        &["CHAR_LITERAL:'a'", "CHAR_LITERAL:'\\n'", "CHAR_LITERAL:'\\u0041'"],
    );
}
