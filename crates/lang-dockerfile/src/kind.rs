//! Token, trivia and node kinds of Dockerfiles.
//!
//! A Dockerfile is a list of instructions, each ended by a line break that no escape
//! character continues. Node shapes:
//!
//! ```text
//! DOCKERFILE     = {INSTRUCTION} EOF
//! INSTRUCTION    = KEYWORD {FLAG} Arguments NEWLINE {HEREDOC_BODY}
//!                  with one node kind per instruction (FROM_INSTR, RUN_INSTR, ...)
//! FLAG           = WORD                         `--name=value` before the arguments
//! FROM_INSTR     = 'FROM' {FLAG} IMAGE [ALIAS]
//! ALIAS          = WORD('AS') WORD
//! EXEC_FORM      = '[' [STRING {',' STRING}] ']'   the JSON form of RUN, CMD, ...
//! SHELL_FORM     = WORD {WORD}                  the shell form, heredoc markers included
//! KEY_VALUE      = WORD                         `key=value` of ENV, LABEL and ARG
//! ONBUILD_INSTR  = 'ONBUILD' INSTRUCTION
//! HEALTHCHECK_INSTR = 'HEALTHCHECK' {FLAG} (WORD('NONE') | WORD('CMD') (EXEC_FORM | SHELL_FORM))
//! ```
//!
//! Words keep their quotes. A line continuation (the escape character before a line break)
//! is trivia, and so are comment lines inside a continued instruction. Parser directives,
//! `# syntax=` and `# escape=` at the top of the file, are trivia of the directive class.

use tx0_syntax::{SyntaxKind, TokenSet};

tx0_syntax::kinds! {
    names: KIND_NAMES, descriptions: KIND_DESCRIPTIONS;

    WHITESPACE: "whitespace",
    CONTINUATION: "line continuation",
    COMMENT: "comment",
    DIRECTIVE: "parser directive",

    KEYWORD: "instruction",
    WORD: "word",
    STRING: "string",
    L_BRACK: "`[`",
    R_BRACK: "`]`",
    COMMA: "`,`",
    NEWLINE: "line break",
    HEREDOC_BODY: "here-document",

    DOCKERFILE: "Dockerfile",
    FROM_INSTR: "FROM instruction",
    RUN_INSTR: "RUN instruction",
    CMD_INSTR: "CMD instruction",
    LABEL_INSTR: "LABEL instruction",
    MAINTAINER_INSTR: "MAINTAINER instruction",
    EXPOSE_INSTR: "EXPOSE instruction",
    ENV_INSTR: "ENV instruction",
    ADD_INSTR: "ADD instruction",
    COPY_INSTR: "COPY instruction",
    ENTRYPOINT_INSTR: "ENTRYPOINT instruction",
    VOLUME_INSTR: "VOLUME instruction",
    USER_INSTR: "USER instruction",
    WORKDIR_INSTR: "WORKDIR instruction",
    ARG_INSTR: "ARG instruction",
    ONBUILD_INSTR: "ONBUILD instruction",
    STOPSIGNAL_INSTR: "STOPSIGNAL instruction",
    HEALTHCHECK_INSTR: "HEALTHCHECK instruction",
    SHELL_INSTR: "SHELL instruction",
    UNKNOWN_INSTR: "unknown instruction",
    FLAG: "flag",
    IMAGE: "image",
    ALIAS: "stage name",
    EXEC_FORM: "exec form",
    SHELL_FORM: "shell form",
    KEY_VALUE: "key and value",
}

pub(crate) const TEXT_KINDS: TokenSet =
    TokenSet::new(&[KEYWORD, WORD, STRING, HEREDOC_BODY, SyntaxKind::UNKNOWN]);

/// The node kind of an instruction by its keyword, which Docker reads without regard to
/// case.
#[must_use]
pub fn instruction(keyword: &[u8]) -> SyntaxKind {
    let upper = keyword.to_ascii_uppercase();
    match upper.as_slice() {
        b"FROM" => FROM_INSTR,
        b"RUN" => RUN_INSTR,
        b"CMD" => CMD_INSTR,
        b"LABEL" => LABEL_INSTR,
        b"MAINTAINER" => MAINTAINER_INSTR,
        b"EXPOSE" => EXPOSE_INSTR,
        b"ENV" => ENV_INSTR,
        b"ADD" => ADD_INSTR,
        b"COPY" => COPY_INSTR,
        b"ENTRYPOINT" => ENTRYPOINT_INSTR,
        b"VOLUME" => VOLUME_INSTR,
        b"USER" => USER_INSTR,
        b"WORKDIR" => WORKDIR_INSTR,
        b"ARG" => ARG_INSTR,
        b"ONBUILD" => ONBUILD_INSTR,
        b"STOPSIGNAL" => STOPSIGNAL_INSTR,
        b"HEALTHCHECK" => HEALTHCHECK_INSTR,
        b"SHELL" => SHELL_INSTR,
        _ => UNKNOWN_INSTR,
    }
}

/// Instructions whose arguments may be a JSON array.
pub(crate) fn takes_exec_form(kind: SyntaxKind) -> bool {
    [RUN_INSTR, CMD_INSTR, ENTRYPOINT_INSTR, SHELL_INSTR, ADD_INSTR, COPY_INSTR, VOLUME_INSTR].contains(&kind)
}
