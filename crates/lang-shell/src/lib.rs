//! Shell script lexer and parser producing lossless syntax trees, and the split of command
//! text into simple commands.
//!
//! [`parse`] accepts any bytes and returns a [`SyntaxTree`] that prints back to them
//! exactly: the simple commands of a script with the operators between them, its comments,
//! here-documents and `case` patterns. It covers the POSIX shell command language and the
//! common additions of bash. Lexing and parsing take time linear in the input, and nothing
//! nests in the tree, so no input can exhaust the stack.
//!
//! [`split`] reads shell text that is not a file of its own, such as the commands of a
//! Dockerfile's RUN instruction, as a list of simple commands.
//!
//! The kinds of tokens and nodes, and the shapes of the nodes, are in [`kind`].

#![allow(clippy::wildcard_imports)]

pub mod kind;
mod lexer;
mod parser;
pub mod split;

pub use lexer::lex;
use tx0_syntax::{Language, SyntaxTree};

use crate::kind::{KIND_DESCRIPTIONS, KIND_NAMES, SCRIPT};

pub static SHELL: Language = Language {
    name: "shell",
    version: 1,
    kind_names: KIND_NAMES,
    kind_descriptions: KIND_DESCRIPTIONS,
    text_kinds: kind::TEXT_KINDS,
    is_item: |kind, parent| parent == SCRIPT && kind == kind::COMMAND,
};

/// Parses a shell script.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse(text: &[u8]) -> SyntaxTree {
    SyntaxTree::parse(&SHELL, text, lex(text), SCRIPT, parser::script)
}

/// Like [`parse`], and also returns the number of token lookups the parser made.
///
/// # Panics
///
/// If the text is longer than [`tx0_syntax::MAX_TEXT_LEN`], 2 GiB.
#[must_use]
pub fn parse_counting(text: &[u8]) -> (SyntaxTree, u64) {
    SyntaxTree::parse_counting(&SHELL, text, lex(text), SCRIPT, parser::script)
}

/// Whether the first line of `text` is a `#!` line that runs `sh`, `bash` or `dash`, by its
/// path (`#!/bin/sh`, `#!/usr/bin/bash -e`) or through `env` (`#!/usr/bin/env bash`). Other
/// shells and interpreters, such as zsh, fish or python, are not scripts of this pack.
#[must_use]
pub fn runs_sh(text: &[u8]) -> bool {
    let Some(rest) = text.strip_prefix(b"#!") else { return false };
    let line = rest.split(|&b| b == b'\n').next().unwrap_or_default();
    let Ok(line) = std::str::from_utf8(line) else { return false };
    let mut words = line.split_ascii_whitespace();
    let Some(program) = words.next().filter(|p| p.starts_with('/')) else { return false };
    let name = |word: &str| word.rsplit('/').next().unwrap_or(word).to_owned();
    let shell = if name(program) == "env" {
        // `env -S bash -e` and `env VAR=1 bash` name the shell after options and settings.
        match words.find(|w| !w.starts_with('-') && !w.contains('=')) {
            Some(word) => name(word),
            None => return false,
        }
    } else {
        name(program)
    };
    matches!(shell.as_str(), "sh" | "bash" | "dash")
}

#[cfg(test)]
mod tests {
    use super::runs_sh;

    #[test]
    fn first_lines_that_run_sh() {
        for line in [
            "#!/bin/sh",
            "#!/bin/bash",
            "#!/usr/bin/env bash",
            "#!/usr/bin/env sh",
            "#!/bin/dash",
            "#!/usr/bin/bash",
            "#!/bin/bash -e",
            "#! /bin/sh",
            "#!/bin/sh\r",
            "#!/usr/bin/env -S bash -eu",
            "#!/usr/local/bin/bash\necho hi",
        ] {
            assert!(runs_sh(line.as_bytes()), "{line}");
        }
        for line in [
            "#!/bin/zsh",
            "#!/usr/bin/env fish",
            "#!/usr/bin/env python3",
            "#!/usr/bin/perl -w",
            "#!/usr/bin/env",
            "#!bash",
            "#!/bin/bashful",
            "echo hi\n#!/bin/sh",
            " #!/bin/sh",
            "",
            "\u{7f}ELF",
        ] {
            assert!(!runs_sh(line.as_bytes()), "{line}");
        }
    }
}
