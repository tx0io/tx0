//! Tokens, trivia and lexical errors, including the context-dependent parts: regular
//! expressions against division, template literals and JSX.

mod support;

use tx0_syntax::TriviaClass;
use tx0_ts::{Dialect, TYPESCRIPT};

/// Significant tokens as `KIND text`, without the final EOF.
fn tokens_in(text: &str, dialect: Dialect) -> Vec<String> {
    let tree = support::check(text.as_bytes(), dialect);
    let mut out: Vec<String> = tree
        .root()
        .tokens()
        .map(|token| {
            format!("{} {}", TYPESCRIPT.kind_name(token.kind()), String::from_utf8_lossy(token.text()))
        })
        .map(|line| line.trim_end().to_owned())
        .collect();
    out.pop();
    out
}

fn tokens(text: &str) -> Vec<String> {
    tokens_in(text, Dialect::TYPESCRIPT)
}

fn kinds(text: &str, dialect: Dialect) -> String {
    tokens_in(text, dialect)
        .iter()
        .map(|token| token.split(' ').next().unwrap())
        .collect::<Vec<_>>()
        .join(" ")
}

fn errors(text: &str) -> Vec<String> {
    tx0_ts::parse(text.as_bytes(), Dialect::TYPESCRIPT)
        .errors()
        .iter()
        .map(|error| error.message.clone())
        .collect()
}

/// Lexical errors of a literal, inside a statement that parses.
fn literal_errors(literal: &str) -> Vec<String> {
    errors(&format!("x = {literal};\n"))
}

#[test]
fn punctuation() {
    // Division needs an operand before it, or it would start a regular expression.
    let all = "{ } ( ) [ ] . ... ; , < > = == === != !== => + - * ** % ++ -- & | ^ ! ~ && || ? ?? ?. : @ \
        += -= *= **= %= &= |= ^= &&= ||= ??=";
    let expected = "L_BRACE R_BRACE L_PAREN R_PAREN L_BRACK R_BRACK DOT DOT3 SEMICOLON COMMA LT GT EQ EQ2 EQ3 \
        NEQ NEQ2 ARROW PLUS MINUS STAR STAR2 PERCENT PLUS2 MINUS2 AMP PIPE CARET BANG TILDE AMP2 PIPE2 \
        QUESTION QUESTION2 QUESTION_DOT COLON AT PLUS_EQ MINUS_EQ STAR_EQ STAR2_EQ PERCENT_EQ AMP_EQ PIPE_EQ \
        CARET_EQ AMP2_EQ PIPE2_EQ QUESTION2_EQ";
    // A statement around the operators would not parse; the tokens are what matters.
    let tree = tx0_ts::parse(all.as_bytes(), Dialect::TYPESCRIPT);
    let found: Vec<&str> = tree.tokens().iter().map(|token| TYPESCRIPT.kind_name(token.kind)).collect();
    assert_eq!(found[..found.len() - 1].join(" "), expected);
    assert_eq!(
        kinds("x = a / b; x /= c;", Dialect::TYPESCRIPT),
        "IDENT EQ IDENT SLASH IDENT SEMICOLON IDENT SLASH_EQ IDENT SEMICOLON"
    );
}

/// `<` and `>` are single tokens; the parser composes shifts and comparisons from adjacent
/// ones, so that `>>` can also close two type argument lists.
#[test]
fn angle_brackets_are_single_tokens() {
    assert_eq!(
        kinds("a >>>= b >> c >= d << e <= f;", Dialect::TYPESCRIPT),
        "IDENT GT GT GT EQ IDENT GT GT IDENT GT EQ IDENT LT LT IDENT LT EQ IDENT SEMICOLON"
    );
    assert_eq!(
        kinds("let x: A<B<C>>= y;", Dialect::TYPESCRIPT),
        "LET_KW IDENT COLON IDENT LT IDENT LT IDENT GT GT EQ IDENT SEMICOLON"
    );
}

#[test]
fn keywords_and_names() {
    assert_eq!(
        tokens("class Foo extends Bar {}")[..4],
        ["CLASS_KW class", "IDENT Foo", "EXTENDS_KW extends", "IDENT Bar"]
    );
    assert_eq!(
        tokens("let async = of + type;"),
        ["LET_KW let", "ASYNC_KW async", "EQ =", "OF_KW of", "PLUS +", "TYPE_KW type", "SEMICOLON ;"]
    );
    assert_eq!(
        tokens("x = café + π + $_ + \\u0061;")[..8],
        ["IDENT x", "EQ =", "IDENT café", "PLUS +", "IDENT π", "PLUS +", "IDENT $_", "PLUS +"]
    );
    assert_eq!(tokens("o.#secret")[2], "PRIVATE_NAME #secret");
    assert_eq!(errors("\\u0076ar x = 1;")[0], "keywords cannot contain escape characters");
}

#[test]
fn regular_expressions_and_division() {
    let js = Dialect::JAVASCRIPT;
    assert_eq!(kinds("a = b / c / d", js), "IDENT EQ IDENT SLASH IDENT SLASH IDENT");
    assert_eq!(kinds("a = /b/g.test(c)", js), "IDENT EQ REGEX DOT IDENT L_PAREN IDENT R_PAREN");
    assert_eq!(
        kinds("if (a) /b/.exec(c)", js),
        "IF_KW L_PAREN IDENT R_PAREN REGEX DOT IDENT L_PAREN IDENT R_PAREN"
    );
    assert_eq!(kinds("f(a) / 2", js), "IDENT L_PAREN IDENT R_PAREN SLASH NUMBER");
    assert_eq!(kinds("{} /a/g", js), "L_BRACE R_BRACE REGEX");
    assert_eq!(kinds("x = {} / 2", js), "IDENT EQ L_BRACE R_BRACE SLASH NUMBER");
    assert_eq!(kinds("return /=/", js), "RETURN_KW REGEX");
    assert_eq!(kinds("a /= 2", js), "IDENT SLASH_EQ NUMBER");
    assert_eq!(kinds("x = a++ / 2", js), "IDENT EQ IDENT PLUS2 SLASH NUMBER");
    assert_eq!(kinds("x = a! / 2", Dialect::TYPESCRIPT), "IDENT EQ IDENT BANG SLASH NUMBER");
    assert_eq!(kinds("x = /[/]\\//", js), "IDENT EQ REGEX");
    assert_eq!(literal_errors("/unterminated"), ["unterminated regular expression literal"]);
}

/// Where the lexer's guess is wrong, the parser has the file lexed again.
#[test]
fn the_parser_corrects_the_lexer() {
    let js = Dialect::JAVASCRIPT;
    // A function expression ends an operand, though its body looks like a block.
    assert_eq!(
        kinds("x = function () {} / 2", js),
        "IDENT EQ FUNCTION_KW L_PAREN R_PAREN L_BRACE R_BRACE SLASH NUMBER"
    );
    // `yield` outside a generator is a name.
    assert_eq!(kinds("yield / 2", js), "YIELD_KW SLASH NUMBER");
    assert_eq!(kinds("x = class {} < y", js), "IDENT EQ CLASS_KW L_BRACE R_BRACE LT IDENT");
}

#[test]
fn template_literals() {
    assert_eq!(
        tokens("`a${b}c${`d${e}`}f`"),
        [
            "TEMPLATE_HEAD `a${",
            "IDENT b",
            "TEMPLATE_MIDDLE }c${",
            "TEMPLATE_HEAD `d${",
            "IDENT e",
            "TEMPLATE_TAIL }`",
            "TEMPLATE_TAIL }f`"
        ]
    );
    assert_eq!(tokens("`${ {a: 1} }`")[..4], ["TEMPLATE_HEAD `${", "L_BRACE {", "IDENT a", "COLON :"]);
    assert_eq!(tokens("`multi\nline \\` \\${}`"), ["NO_SUBST_TEMPLATE `multi\nline \\` \\${}`"]);
    assert_eq!(literal_errors("`\\unicode`"), ["invalid escape sequence in template literal"]);
    assert!(literal_errors("tag`\\unicode`").is_empty());
    assert_eq!(literal_errors("`open"), ["unterminated template literal"]);
}

#[test]
fn jsx() {
    let tsx = Dialect::TSX;
    assert_eq!(
        kinds("<a b-c=\"d\\\" {...e}>text {f} more</a>", tsx),
        "LT IDENT IDENT EQ STRING L_BRACE DOT3 IDENT R_BRACE GT JSX_TEXT L_BRACE IDENT R_BRACE JSX_TEXT LT SLASH IDENT GT"
    );
    // Whitespace with a line break between elements has no meaning; it is trivia.
    assert_eq!(kinds("<a>\n  <b />\n</a>", tsx), "LT IDENT GT LT IDENT SLASH GT LT SLASH IDENT GT");
    assert_eq!(kinds("x = a < b", tsx), "IDENT EQ IDENT LT IDENT");
    assert_eq!(
        kinds("x = <T,>(y: T) => y", tsx),
        "IDENT EQ LT IDENT COMMA GT L_PAREN IDENT COLON IDENT R_PAREN ARROW IDENT"
    );
    // In TypeScript without JSX, `<T>x` is a type assertion.
    assert_eq!(kinds("x = <T>y", Dialect::TYPESCRIPT), "IDENT EQ LT IDENT GT IDENT");
    let tree = tx0_ts::parse(b"x = <a>}</a>", tsx);
    assert!(tree.errors()[0].message.starts_with("unexpected token; did you mean"));
}

#[test]
fn numbers() {
    for literal in ["0", "42", "1.5", ".5", "5.", "1e10", "1E-5", "0x1F", "0o17", "0b101", "1_000", "0.0_1"] {
        assert_eq!(tokens(literal), [format!("NUMBER {literal}")], "{literal}");
        assert!(literal_errors(literal).is_empty(), "{literal}");
    }
    for literal in ["1n", "0x1Fn", "0b1n", "1_000n"] {
        assert_eq!(tokens(literal), [format!("BIGINT {literal}")]);
    }
    assert_eq!(literal_errors("07"), ["octal literals are not allowed; use the syntax `0o`"]);
    assert_eq!(literal_errors("08"), ["decimals with leading zeros are not allowed"]);
    assert_eq!(literal_errors("1__0"), ["multiple consecutive numeric separators are not permitted"]);
    assert_eq!(literal_errors("1_"), ["numeric separators are not allowed here"]);
    assert_eq!(literal_errors("1.5n"), ["a bigint literal must be an integer"]);
    assert_eq!(literal_errors("1e"), ["digit expected"]);
    assert_eq!(literal_errors("0x"), ["hexadecimal digit expected"]);
    assert!(
        literal_errors("3in x")
            .contains(&"an identifier or keyword cannot immediately follow a numeric literal".to_owned())
    );
}

#[test]
fn strings() {
    for literal in
        [r#""a\n\t\r\b\f\v\0""#, r"'\x41A\u{1F600}'", r#""\'\"\\""#, "'line \\\ncontinued'", "'\\a'"]
    {
        assert!(literal_errors(literal).is_empty(), "{literal}");
    }
    assert_eq!(literal_errors("'open"), ["unterminated string literal"]);
    assert_eq!(literal_errors(r"'\01'"), ["octal escape sequences are not allowed; use the syntax `\\x`"]);
    assert_eq!(literal_errors(r"'\8'"), ["escape sequences `\\8` and `\\9` are not allowed"]);
    assert_eq!(literal_errors(r"'\x4'"), ["hexadecimal digit expected"]);
    assert_eq!(
        literal_errors(r"'\u{110000}'"),
        ["an extended Unicode escape value must be between 0x0 and 0x10FFFF inclusive"]
    );
}

#[test]
fn trivia() {
    let tree = support::check(
        b"#!/usr/bin/env node\n// line\n/* block */ x /** doc */;\n// @ts-ignore\ny;",
        Dialect::JAVASCRIPT,
    );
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
            ("#!/usr/bin/env node".to_owned(), TriviaClass::Comment),
            ("// line".to_owned(), TriviaClass::Comment),
            ("/* block */".to_owned(), TriviaClass::Comment),
            ("/** doc */".to_owned(), TriviaClass::Comment),
            ("// @ts-ignore".to_owned(), TriviaClass::Directive),
        ]
    );
    assert_eq!(errors("x /* open"), ["`*/` expected"]);
    assert_eq!(errors("x = 1 #! 2;")[0], "`#!` can only be used at the start of a file");
    assert_eq!(errors("/// <reference path=\"open />\nx;"), ["invalid `reference` directive syntax"]);
}

#[test]
fn invalid_bytes_are_unknown_tokens() {
    let tree = support::check(b"x = \xff + \xc2\xa7;", Dialect::TYPESCRIPT);
    let messages: Vec<&str> = tree.errors().iter().map(|error| error.message.as_str()).collect();
    assert_eq!(messages, ["invalid UTF-8 encoding", "invalid character"]);
}
