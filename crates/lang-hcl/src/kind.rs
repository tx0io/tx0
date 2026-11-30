//! Token, trivia and node kinds of HCL, in its native syntax.
//!
//! Node shapes, after the HCL native syntax specification:
//!
//! ```text
//! CONFIG_FILE   = {ATTRIBUTE | BLOCK | NEWLINE} EOF
//! ATTRIBUTE     = (IDENT | STRING) '=' Expr (NEWLINE | EOF), a STRING name as in HCL 1
//! BLOCK         = IDENT {STRING | IDENT} '{' {ATTRIBUTE | BLOCK | NEWLINE} '}'
//! Expr          = CONDITIONAL | BINARY | UNARY | Postfix
//! CONDITIONAL   = Expr '?' Expr ':' Expr
//! Postfix       = Primary {INDEX | GET_ATTR | SPLAT}
//! Primary       = LITERAL | TEMPLATE | HEREDOC_EXPR | VARIABLE | FUNCTION_CALL | TUPLE
//!               | OBJECT | FOR_EXPR | PAREN
//! FUNCTION_CALL = IDENT ARG_LIST              ARG_LIST = '(' [Expr {',' Expr} ['...']] ')'
//! TUPLE         = '[' [Expr {',' Expr} [',']] ']'
//! OBJECT        = '{' {OBJECT_ITEM (',' | NEWLINE)} '}'   OBJECT_ITEM = Expr ('=' | ':') Expr
//! FOR_EXPR      = ('[' | '{') 'for' IDENT [',' IDENT] 'in' Expr ':' Expr ['=>' Expr ['...']] ['if' Expr] (']' | '}')
//! ```
//!
//! Line breaks are tokens, since they end attributes; inside parentheses, brackets and
//! braces of expressions they are skipped. A quoted template, with its interpolations, is
//! one STRING token, and so is a heredoc.

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    COMMENT: "comment",

    IDENT: "identifier",
    NUMBER: "number",
    STRING: "string",
    HEREDOC: "heredoc",
    NEWLINE: "line break",
    L_BRACE: "`{`",
    R_BRACE: "`}`",
    L_BRACK: "`[`",
    R_BRACK: "`]`",
    L_PAREN: "`(`",
    R_PAREN: "`)`",
    COMMA: "`,`",
    DOT: "`.`",
    ELLIPSIS: "`...`",
    EQ: "`=`",
    COLON: "`:`",
    QUESTION: "`?`",
    ARROW: "`=>`",
    BANG: "`!`",
    PLUS: "`+`",
    MINUS: "`-`",
    STAR: "`*`",
    SLASH: "`/`",
    PERCENT: "`%`",
    EQ2: "`==`",
    NEQ: "`!=`",
    LT: "`<`",
    GT: "`>`",
    LTE: "`<=`",
    GTE: "`>=`",
    AND: "`&&`",
    OR: "`||`",

    CONFIG_FILE: "configuration file",
    ATTRIBUTE: "attribute",
    BLOCK: "block",
    LITERAL: "literal",
    TEMPLATE: "template",
    HEREDOC_EXPR: "heredoc",
    VARIABLE: "variable",
    FUNCTION_CALL: "function call",
    ARG_LIST: "arguments",
    TUPLE: "tuple",
    OBJECT: "object",
    OBJECT_ITEM: "object item",
    FOR_EXPR: "for expression",
    INDEX: "index",
    GET_ATTR: "attribute access",
    SPLAT: "splat",
    CONDITIONAL: "conditional",
    BINARY: "binary expression",
    UNARY: "unary expression",
    PAREN: "parenthesized expression",
}

pub(crate) const TEXT_KINDS: TokenSet = TokenSet::new(&[IDENT, NUMBER, STRING, HEREDOC, SyntaxKind::UNKNOWN]);
