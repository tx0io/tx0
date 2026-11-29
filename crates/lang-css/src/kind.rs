//! Token, trivia and node kinds of CSS, SCSS and Less.
//!
//! Tokens follow CSS Syntax Level 3, with a token per punctuation character. SCSS adds
//! variables (`$name`), `//` comments and interpolation (`#{...}`); Less adds `//`
//! comments and interpolation (`@{...}`), and uses at-keywords for its variables.
//!
//! ```text
//! STYLESHEET     = { Item } EOF
//! Item           = RULE | AT_RULE | DECLARATION | MIXIN_CALL | ERROR | ';'
//! RULE           = SELECTOR_LIST BLOCK
//! SELECTOR_LIST  = SELECTOR { ',' SELECTOR }
//! SELECTOR       = { token | ATTRIBUTE_SELECTOR | PSEUDO | INTERPOLATION }
//! PSEUDO         = (':' | ':' ':') IDENT [PSEUDO_ARGS]
//! PSEUDO_ARGS    = '(' (SELECTOR_LIST | { Value }) ')'
//! BLOCK          = '{' { Item } '}'
//! DECLARATION    = PROPERTY ':' VALUE
//! PROPERTY       = IDENT | VARIABLE | AT_KEYWORD | { IDENT | INTERPOLATION }
//! VALUE          = { Value } [IMPORTANT] { FLAG } [BLOCK]
//! Value          = token | FUNCTION | PARENS | BRACKETS | INTERPOLATION
//! FUNCTION       = IDENT '(' { Value | ',' | ';' } ')'
//! AT_RULE        = AT_KEYWORD PRELUDE (BLOCK | ';')
//! MIXIN_CALL     = { Value }    a Less mixin call such as `.rounded(4px);`
//! ```
//!
//! The `;` after a declaration belongs to the enclosing block or stylesheet.

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    COMMENT: "comment",
    LINE_COMMENT: "comment",

    IDENT: "identifier",
    AT_KEYWORD: "at-keyword",
    HASH: "hash",
    STRING: "string",
    URL: "URL",
    NUMBER: "number",
    PERCENTAGE: "percentage",
    DIMENSION: "dimension",
    UNICODE_RANGE: "unicode range",
    VARIABLE: "variable",
    INTERP_START: "interpolation",
    CDO: "`<!--`",
    CDC: "`-->`",

    L_BRACE: "`{`",
    R_BRACE: "`}`",
    L_PAREN: "`(`",
    R_PAREN: "`)`",
    L_BRACK: "`[`",
    R_BRACK: "`]`",
    SEMICOLON: "`;`",
    COLON: "`:`",
    COMMA: "`,`",
    DOT: "`.`",
    GT: "`>`",
    LT: "`<`",
    PLUS: "`+`",
    MINUS: "`-`",
    TILDE: "`~`",
    STAR: "`*`",
    SLASH: "`/`",
    EQ: "`=`",
    BANG: "`!`",
    PIPE: "`|`",
    CARET: "`^`",
    DOLLAR: "`$`",
    AMP: "`&`",
    PERCENT: "`%`",
    QUESTION: "`?`",
    HASH_SIGN: "`#`",
    AT_SIGN: "`@`",
    BACKSLASH: "`\\`",

    STYLESHEET: "stylesheet",
    RULE: "rule",
    SELECTOR_LIST: "selector list",
    SELECTOR: "selector",
    ATTRIBUTE_SELECTOR: "attribute selector",
    PSEUDO: "pseudo-class",
    PSEUDO_ARGS: "pseudo-class arguments",
    BLOCK: "block",
    DECLARATION: "declaration",
    PROPERTY: "property",
    VALUE: "value",
    IMPORTANT: "`!important`",
    FLAG: "flag",
    FUNCTION: "function",
    PARENS: "parenthesized value",
    BRACKETS: "bracketed value",
    INTERPOLATION: "interpolation",
    AT_RULE: "at-rule",
    PRELUDE: "at-rule prelude",
    MIXIN_CALL: "mixin call",
}

/// Tokens whose text is part of the syntax fingerprint.
pub(crate) const TEXT_KINDS: TokenSet = TokenSet::new(&[
    IDENT,
    AT_KEYWORD,
    HASH,
    STRING,
    URL,
    NUMBER,
    PERCENTAGE,
    DIMENSION,
    UNICODE_RANGE,
    VARIABLE,
    SyntaxKind::UNKNOWN,
]);
