//! Token, trivia and node kinds of shell scripts.
//!
//! A script is a list of simple commands and the operators between them. The tree keeps
//! the structure the rules need and no more: it does not nest compound commands, so
//! `if`, `while`, `{` and `}` are words of the commands they start or end. Node shapes:
//!
//! ```text
//! SCRIPT   = {COMMAND | PATTERN | operator | NEWLINE | HEREDOC_BODY} EOF
//! COMMAND  = (WORD | REDIRECT) {WORD | REDIRECT}   one simple command
//! PATTERN  = ['('] {WORD | '|'} ')'                 the patterns of a branch of `case`
//! ```
//!
//! A word is lexed whole, with its quotes, expansions and substitutions: `"$(a | b)"` is
//! one word. Arithmetic commands, `(( ... ))`, are one word too. Comments and line
//! continuations are trivia.

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    CONTINUATION: "line continuation",
    COMMENT: "comment",

    WORD: "word",
    REDIRECT: "redirection",
    PIPE: "`|`",
    AND_AND: "`&&`",
    OR_OR: "`||`",
    SEMI: "`;`",
    CASE_END: "`;;`",
    AMP: "`&`",
    L_PAREN: "`(`",
    R_PAREN: "`)`",
    NEWLINE: "line break",
    HEREDOC_BODY: "here-document",

    SCRIPT: "script",
    COMMAND: "command",
    PATTERN: "case pattern",
}

pub(crate) const TEXT_KINDS: TokenSet = TokenSet::new(&[WORD, REDIRECT, HEREDOC_BODY, SyntaxKind::UNKNOWN]);
