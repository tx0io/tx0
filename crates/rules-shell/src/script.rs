//! What the rules read from a script: its simple commands in order, each with its words as
//! written and without quotes, and the operators that join it to the commands around it.

use std::collections::HashSet;

use tx0_shell::kind::{COMMAND, REDIRECT, WORD};
use tx0_shell::split::{Command, unquote};
use tx0_syntax::{NodeId, SyntaxKind, SyntaxToken, SyntaxTree};

/// Words that open or continue a compound command and stand before the program.
const RESERVED: &[&str] = &["if", "then", "else", "elif", "while", "until", "do", "!", "{", "time"];

/// One simple command of the script.
#[derive(Debug)]
pub(crate) struct Cmd {
    pub(crate) node: NodeId,
    /// The words before the program that start a compound command or a condition, such as
    /// `if` and `then`.
    pub(crate) reserved: Vec<String>,
    /// The words from the program on, as written, without redirections and their targets.
    pub(crate) raw: Vec<String>,
    /// The same words without quotes, and whether the command is piped into the next.
    pub(crate) command: Command,
    /// The operator after the command, or the line break.
    pub(crate) after: SyntaxKind,
}

impl Cmd {
    /// The words from the program on, as written: past `sudo`, `env A=b` and the like.
    pub(crate) fn raw_from_program(&self) -> &[String] {
        let skipped = self.command.words.len() - self.command.args_from_program().len();
        &self.raw[skipped..]
    }

    /// The program without its directory.
    pub(crate) fn program(&self) -> Option<&str> {
        tx0_shell::split::program_name(&self.command)
    }

    /// Whether the command is the condition of `if`, `elif`, `while` or `until`, or negated,
    /// so that its failure is handled.
    pub(crate) fn is_condition(&self) -> bool {
        self.reserved.iter().any(|w| matches!(w.as_str(), "if" | "elif" | "while" | "until" | "!"))
    }
}

/// The commands of a script, read once per file for all rules.
pub(crate) struct Script {
    pub(crate) commands: Vec<Cmd>,
    /// The position in `commands` of the first command that makes the shell exit when a
    /// command fails (`set -e`), or 0 when the interpreter line asks for it.
    pub(crate) errexit: Option<usize>,
    /// The interpreter line, `#!/bin/sh`, if the file starts with one.
    pub(crate) shebang: Option<String>,
    /// Variables that some assignment gives a list of words, `FILES="a b"`, which are
    /// left unquoted so that the shell splits them.
    pub(crate) lists: HashSet<String>,
}

impl Script {
    pub(crate) fn new(tree: &SyntaxTree) -> Self {
        let text = tree.text();
        let shebang = text.starts_with(b"#!").then(|| {
            let end = text.iter().position(|&b| b == b'\n').unwrap_or(text.len());
            String::from_utf8_lossy(&text[..end]).trim_end().to_owned()
        });
        let mut commands = Vec::new();
        for node in tree.root().children().filter(|n| n.kind() == COMMAND) {
            let mut words = Vec::new();
            let mut after_redirect = false;
            for token in node.child_tokens() {
                if token.kind() == REDIRECT {
                    // `>&2` names its target itself; `> file` and `<<EOF` take the next word.
                    let op = token.text();
                    after_redirect = !op.last().is_some_and(|b| b.is_ascii_digit() || *b == b'-');
                } else if token.kind() == WORD {
                    if !after_redirect {
                        words.push(String::from_utf8_lossy(token.text()).into_owned());
                    }
                    after_redirect = false;
                }
            }
            let lead = words.iter().take_while(|w| RESERVED.contains(&w.as_str())).count();
            let raw = words.split_off(lead);
            let after = node
                .last_token()
                .and_then(SyntaxToken::next_token)
                .map_or(SyntaxKind::EOF, SyntaxToken::kind);
            let command = Command {
                words: raw.iter().map(|w| unquote(w)).collect(),
                piped_into_next: after == tx0_shell::kind::PIPE,
            };
            commands.push(Cmd { node: node.id(), reserved: words, raw, command, after });
        }
        let from_shebang =
            shebang.as_deref().is_some_and(|line| line.split_whitespace().skip(1).any(is_errexit_flag));
        let errexit = if from_shebang { Some(0) } else { commands.iter().position(sets_errexit) };
        let lists =
            commands.iter().flat_map(|c| c.command.words.iter()).filter_map(|w| list_assignment(w)).collect();
        Self { commands, errexit, shebang, lists }
    }
}

/// The variable that an assignment word gives a list of words: `FILES` for
/// `FILES=a b` (the word without its quotes) or `DIRS=(a b)`.
fn list_assignment(word: &str) -> Option<String> {
    let (name, value) = word.split_once('=')?;
    let name = name.strip_suffix('+').unwrap_or(name);
    let is_name = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    (is_name && (value.starts_with('(') || literal_blank(value))).then(|| name.to_owned())
}

/// Whether text has a blank outside its expansions and substitutions.
fn literal_blank(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'$' if bytes.get(i + 1) == Some(&b'(') => i = substitution_end(bytes, i + 1),
            b'$' if bytes.get(i + 1) == Some(&b'{') => {
                i = bytes[i..].iter().position(|&b| b == b'}').map_or(bytes.len(), |p| i + p + 1);
            }
            b'`' => i += 1 + bytes[i + 1..].iter().position(|&b| b == b'`').map_or(bytes.len(), |p| p + 1),
            b' ' | b'\t' | b'\n' => return true,
            _ => i += 1,
        }
    }
    false
}

/// `-e`, `-eu`, `-xe` and other groups of short options with `e`.
fn is_errexit_flag(word: &str) -> bool {
    word.strip_prefix('-').is_some_and(|rest| {
        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphabetic()) && rest.contains('e')
    })
}

/// `set -e`, `set -euo pipefail` or `set -o errexit`.
fn sets_errexit(cmd: &Cmd) -> bool {
    let words = cmd.command.args_from_program();
    words.first().is_some_and(|w| w == "set")
        && (words[1..].iter().any(|w| is_errexit_flag(w))
            || words
                .windows(2)
                .any(|pair| pair[0].starts_with('-') && pair[0].ends_with('o') && pair[1] == "errexit"))
}

/// The first variable that `word` expands outside quotes as a whole part of a path, by
/// name: `x` for `$x`, `$x/`, `${x}/a` and `a/$x`. Expansions that stop the script when
/// the variable is empty or unset, `${x:?}`, those that cannot be empty or hold blanks,
/// `$$` and `$#`, those inside a part of a path, `a-$x`, and command substitutions do not
/// count.
pub(crate) fn unquoted_variable(word: &str) -> Option<String> {
    let bytes = word.as_bytes();
    let mut i = 0;
    let mut double = false;
    // Whether the current part of the path has text before this point.
    let mut text_before = false;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                i += 2;
                text_before = true;
            }
            b'"' => {
                double = !double;
                i += 1;
            }
            b'/' if !double => {
                text_before = false;
                i += 1;
            }
            b'\'' if !double => {
                i += 1 + bytes[i + 1..].iter().position(|&b| b == b'\'').map_or(bytes.len(), |p| p + 1);
                text_before = true;
            }
            b'`' => {
                i += 1 + bytes[i + 1..].iter().position(|&b| b == b'`').map_or(bytes.len(), |p| p + 1);
                text_before = true;
            }
            b'$' => {
                let next = bytes.get(i + 1).copied().unwrap_or(0);
                let (name, end, guarded) = if next == b'(' {
                    (String::new(), substitution_end(bytes, i + 1), true)
                } else if next == b'{' {
                    let end = bytes[i..].iter().position(|&b| b == b'}').map_or(bytes.len(), |p| i + p + 1);
                    let inner = &word[i + 2..(end - 1).max(i + 2)];
                    let name: String = inner
                        .chars()
                        .skip_while(|c| *c == '!')
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    (name, end, inner.contains('?') || inner.starts_with('#'))
                } else if next.is_ascii_alphabetic() || next == b'_' || next.is_ascii_digit() {
                    let len = if next.is_ascii_digit() {
                        1
                    } else {
                        bytes[i + 1..].iter().take_while(|b| b.is_ascii_alphanumeric() || **b == b'_').count()
                    };
                    (word[i + 1..i + 1 + len].to_owned(), i + 1 + len, false)
                } else {
                    (String::new(), i + 2, true)
                };
                let whole_part = !text_before && matches!(bytes.get(end).copied(), None | Some(b'/'));
                if !double && !guarded && !name.is_empty() && whole_part {
                    return Some(name);
                }
                i = end;
                text_before = true;
            }
            _ => {
                i += 1;
                text_before = true;
            }
        }
    }
    None
}

/// The variable whose whole value a word is, quoted or not: `cmd` for `$cmd`, `"$cmd"`,
/// `${cmd}` and `"${cmd}"`, and `@` for `"$@"`.
pub(crate) fn whole_variable(word: &str) -> Option<String> {
    let inner = word.strip_prefix('"').and_then(|w| w.strip_suffix('"')).unwrap_or(word);
    let name = inner.strip_prefix('$')?;
    let name = name.strip_prefix('{').and_then(|n| n.strip_suffix('}')).unwrap_or(name);
    let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let special = matches!(name, "@" | "*");
    (!name.is_empty() && (plain || special)).then(|| name.to_owned())
}

/// The end of the parenthesized text that starts at `open`, past its closing parenthesis.
fn substitution_end(bytes: &[u8], open: usize) -> usize {
    let mut depth = 0usize;
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            b'\\' => i += 1,
            _ => {}
        }
        i += 1;
    }
    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::{list_assignment, unquoted_variable, whole_variable};

    #[test]
    fn unquoted_variables() {
        for (word, name) in [
            ("$x", "x"),
            ("$DIR/", "DIR"),
            ("${x}/a", "x"),
            ("a/$1", "1"),
            ("\"$a\"/$b", "b"),
            ("${arr[@]}", "arr"),
            ("$(pwd)/build/$ARCH", "ARCH"),
            ("$HOME/.cache/*", "HOME"),
        ] {
            assert_eq!(unquoted_variable(word).as_deref(), Some(name), "{word}");
        }
        for word in [
            "\"$x\"",
            "${x:?}",
            "\"${x:?}\"/a",
            "${x?no x}",
            "'$x'",
            "$(pwd)/a",
            "$$",
            "/tmp/a.$$",
            "\\$x",
            "${#x}",
            "`pwd`/a",
            "pkg-$version",
            "a/b-${v}.tar.gz",
            "$x.tmp",
        ] {
            assert_eq!(unquoted_variable(word), None, "{word}");
        }
    }

    #[test]
    fn list_assignments() {
        assert_eq!(list_assignment("FILES=a b").as_deref(), Some("FILES"));
        assert_eq!(list_assignment("DIRS=(a b)").as_deref(), Some("DIRS"));
        assert_eq!(list_assignment("T=$T x").as_deref(), Some("T"));
        for word in ["dir=$(mktemp -d)", "x=${a:-b c}", "y=`ls -d x`", "a b=c", "z=/tmp/x"] {
            assert_eq!(list_assignment(word), None, "{word}");
        }
    }

    #[test]
    fn whole_variables() {
        for (word, name) in
            [("$x", "x"), ("\"$cmd\"", "cmd"), ("\"${a}\"", "a"), ("$*", "*"), ("\"$@\"", "@")]
        {
            assert_eq!(whole_variable(word).as_deref(), Some(name), "{word}");
        }
        for word in ["\"$(ssh-agent -s)\"", "'$x'", "\"\\$x\"", "set", "\"$1\"=x", "\"echo $x\"", "${x:-y}"] {
            assert_eq!(whole_variable(word), None, "{word}");
        }
    }
}
