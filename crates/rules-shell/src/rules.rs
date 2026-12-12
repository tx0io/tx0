//! The rules of the shell pack: scripts that run what a server sends, values run as code,
//! and commands that remove files where an empty variable or a failed `cd` sends them.
//!
//! The concepts follow the POSIX shell command language and the bash manual, and CWE for
//! the security rules.

use std::rc::Rc;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_shell::kind::{AND_AND, L_PAREN, OR_OR, PIPE};
use tx0_shell::split::{SHELLS, piped_download};

use crate::script::{Cmd, Script, unquoted_variable, whole_variable};

/// Every rule of the pack.
#[must_use]
pub fn all() -> Vec<Box<dyn Rule>> {
    vec![
        Box::new(RemoteScriptIntoShell::new()),
        Box::new(EvalOfVariable::new()),
        Box::new(UnquotedVariableInRm::new()),
        Box::new(UncheckedCd::new()),
        Box::new(ErrexitNotSet::new()),
    ]
}

fn info(name: &str, tier: Tier, level: Level, tags: &[&str], summary: &str) -> RuleInfo {
    RuleInfo {
        id: format!("tx0/shell:{name}"),
        tier,
        level,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        params: Vec::new(),
        summary: summary.to_owned(),
        version: 1,
        depth: tx0_config::Depth::Fast,
    }
}

fn script(cx: &Context<'_>) -> Rc<Script> {
    cx.shared(Script::new)
}

/// Implements [`Rule`] for a rule type with an `info` field and a `run` function, and
/// leaves test files alone: test scripts set up and remove scratch directories on purpose.
macro_rules! rule_impl {
    ($name:ident) => {
        impl Rule for $name {
            fn info(&self) -> &RuleInfo {
                &self.0
            }

            fn check(&self, cx: &mut Context<'_>) {
                if !cx.in_test_file() {
                    Self::run(cx);
                }
            }
        }
    };
}

/// Pipes a download into a shell, `curl -fsSL https://x/install.sh | bash`, or runs it in
/// one by substitution, `bash <(curl ...)`, `sh -c "$(curl ...)"`, `source <(curl ...)` or
/// `eval "$(curl ...)"`. The script runs as soon as it arrives, whatever the server or
/// anyone on the way sends, and a download cut off halfway runs half a script (CWE-494).
pub(crate) struct RemoteScriptIntoShell(RuleInfo);

impl RemoteScriptIntoShell {
    pub(crate) fn new() -> Self {
        Self(info(
            "remote-script-into-shell",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-494"],
            "a script runs a download in a shell without checking it first",
        ))
    }

    fn run(cx: &mut Context<'_>) {
        let script = script(cx);
        for (i, cmd) in script.commands.iter().enumerate() {
            let piped = script
                .commands
                .get(i + 1)
                .filter(|next| !program_from_option(next))
                .and_then(|next| piped_download(&cmd.command, &next.command));
            let found = piped.map(str::to_owned).or_else(|| substituted_download(cmd));
            if let Some(shell) = found {
                let node = cx.tree().node(cmd.node);
                cx.report(node, format!("a download runs in `{shell}` without being checked"))
                    .note("download to a file, verify its checksum or signature, then run it")
                    .emit();
            }
        }
    }
}
rule_impl!(RemoteScriptIntoShell);

/// Whether an interpreter is given its program as an option, `python3 -c '...'` or
/// `perl -e '...'`, so that what is piped into it is data.
fn program_from_option(cmd: &Cmd) -> bool {
    let words = cmd.command.args_from_program();
    words.iter().skip(1).any(|w| w == "-c")
        || (matches!(cmd.program(), Some("perl" | "ruby" | "node"))
            && words.iter().skip(1).any(|w| w == "-e"))
}

/// The program that runs a download given by substitution: `bash <(curl ...)`,
/// `sh -c "$(curl ...)"`, `source <(curl ...)` or `eval "$(curl ...)"`.
fn substituted_download(cmd: &Cmd) -> Option<String> {
    let program = cmd.program()?;
    let words = cmd.raw_from_program();
    let runs_text = matches!(program, "eval" | "source" | ".");
    if !runs_text && !SHELLS.contains(&program) {
        return None;
    }
    let after_c = |i: usize| i > 0 && cmd.command.args_from_program()[i - 1] == "-c";
    words.iter().enumerate().skip(1).find_map(|(i, word)| {
        let fetched = ["$(", "<(", "`"].iter().any(|open| {
            word.match_indices(open).any(|(at, _)| {
                let inner = &word[at + open.len()..];
                let file = *open == "<(";
                (file || runs_text || after_c(i)) && starts_download(inner)
            })
        });
        fetched.then(|| program.to_owned())
    })
}

/// Whether substituted text starts with a download by curl or wget. Only its first words
/// are read, so that a word of many substitutions takes time in proportion to its length.
fn starts_download(inner: &str) -> bool {
    let head: String = inner.chars().take(80).collect();
    let mut words =
        head.split(|c: char| c.is_whitespace() || matches!(c, ')' | '"')).filter(|w| !w.is_empty());
    let mut first = words.next();
    if matches!(first, Some("sudo" | "command")) {
        first = words.next();
    }
    first.map(|w| w.rsplit('/').next().unwrap_or(w)).is_some_and(|p| matches!(p, "curl" | "wget"))
}

/// Runs the value of a variable as shell code: `eval "$cmd"`, `eval $line args`. Whatever
/// the variable holds runs as commands, so a value that comes from input, a file or
/// another program injects code (CWE-95); quotes, spaces and globs in it are read again as
/// syntax. Only an `eval` whose code starts with the whole value of a variable counts:
/// `eval` of fixed text, of the output of a program like `eval "$(ssh-agent -s)"`, and the
/// idioms that build a fixed command around a value, such as `eval set -- "$args"` and
/// `eval "$name=\$value"`, are left alone.
pub(crate) struct EvalOfVariable(RuleInfo);

impl EvalOfVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "eval-of-variable",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-95"],
            "`eval` runs the value of a variable as shell code",
        ))
    }

    fn run(cx: &mut Context<'_>) {
        let script = script(cx);
        for cmd in &script.commands {
            if cmd.program() != Some("eval") {
                continue;
            }
            if let Some(name) = cmd.raw_from_program().get(1).and_then(|w| whole_variable(w)) {
                let node = cx.tree().node(cmd.node);
                cx.report(node, format!("`eval` runs the value of `${name}` as shell code"))
                    .note("run the command directly, with its arguments in an array if they vary")
                    .emit();
            }
        }
    }
}
rule_impl!(EvalOfVariable);

/// Removes a directory tree whose path holds a variable outside quotes: `rm -rf $dir/`,
/// `rm -r $build`. If the variable is empty or unset, the path becomes `/` or the current
/// directory; if it holds blanks or glob characters, the shell splits it into other paths.
/// Either way `rm -r` removes files nobody meant. `"$dir"` and `${dir:?}` are left alone,
/// and so are variables the script assigns a list of words, `FILES="a b"`, which it splits
/// on purpose.
pub(crate) struct UnquotedVariableInRm(RuleInfo);

impl UnquotedVariableInRm {
    pub(crate) fn new() -> Self {
        Self(info(
            "unquoted-variable-in-rm",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`rm -r` is given a path with a variable outside quotes",
        ))
    }

    fn run(cx: &mut Context<'_>) {
        let script = script(cx);
        for cmd in &script.commands {
            if cmd.program() != Some("rm") || !recursive(cmd) {
                continue;
            }
            let found = cmd
                .raw_from_program()
                .iter()
                .skip(1)
                .filter(|w| !w.starts_with('-'))
                .filter_map(|w| unquoted_variable(w))
                .find(|name| !script.lists.contains(name));
            if let Some(name) = found {
                let node = cx.tree().node(cmd.node);
                cx.report(
                    node,
                    format!(
                        "`${name}` is not quoted: if it is empty or holds spaces, `rm` removes other files"
                    ),
                )
                .note(format!("write \"${{{name}:?}}\", which also stops the script when it is empty"))
                .emit();
            }
        }
    }
}
rule_impl!(UnquotedVariableInRm);

fn recursive(cmd: &Cmd) -> bool {
    let c = &cmd.command;
    c.has_option(&["--recursive"], 'r') || c.has_option(&[], 'R')
}

/// Changes directory with `cd` and goes on when that fails, then removes files by a
/// relative path or a glob: `cd build; rm -rf *`. When the directory is missing, `cd`
/// prints an error and the script removes the files of the directory it is still in.
/// A `cd` joined with `&&` or `||`, used as a condition, followed by a check of `$?`, or
/// in a script that runs under `set -e` is left alone.
pub(crate) struct UncheckedCd(RuleInfo);

impl UncheckedCd {
    pub(crate) fn new() -> Self {
        Self(info(
            "unchecked-cd",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-754"],
            "a failed `cd` goes unnoticed and a later `rm` removes files in the wrong directory",
        ))
    }

    fn run(cx: &mut Context<'_>) {
        let script = script(cx);
        let commands = &script.commands;
        for (i, cmd) in commands.iter().enumerate() {
            let changes_directory = matches!(cmd.program(), Some("cd" | "pushd"));
            if !changes_directory
                || !cmd.command.args_from_program().get(1).is_some_and(|dir| can_fail(dir))
                || cmd.is_condition()
                || matches!(cmd.after, AND_AND | OR_OR | PIPE)
                || script.errexit.is_some_and(|at| at <= i)
            {
                continue;
            }
            if commands.get(i + 1).is_some_and(|next| next.raw.iter().any(|w| w.contains("$?"))) {
                continue;
            }
            let removal = commands[i + 1..]
                .iter()
                .take_while(|later| !ends_scope(later))
                .find(|later| removes_relative(later));
            if let Some(removal) = removal {
                let at = cx.tree().node(removal.node);
                let node = cx.tree().node(cmd.node);
                let what = removal
                    .raw_from_program()
                    .iter()
                    .take(4)
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(" ");
                cx.report(node, "if this `cd` fails, the script goes on in the directory it was in")
                    .label(at, format!("`{what}` then removes files there"))
                    .note("write `cd dir || exit 1`, or run the script with `set -e`")
                    .emit();
            }
        }
    }
}
rule_impl!(UncheckedCd);

/// Whether changing to `dir` can fail: not for the parent directories, `..` and `../..`,
/// the previous one, `-`, or the root and home directories.
fn can_fail(dir: &str) -> bool {
    !(dir.split('/').all(|part| part == ".." || part.is_empty()) || matches!(dir, "-" | "~" | "/" | "--"))
}

/// Whether a command ends the stretch in which a `cd` before it decides the directory:
/// another change of directory, the end of the script or function, or a function
/// definition.
fn ends_scope(cmd: &Cmd) -> bool {
    matches!(cmd.program(), Some("cd" | "pushd" | "popd" | "exit" | "return" | "}" | "function"))
        || (cmd.raw.len() == 1 && cmd.after == L_PAREN)
}

/// `rm -r` or `rm` of a glob with a target relative to the current directory, or
/// `git clean -f`.
fn removes_relative(cmd: &Cmd) -> bool {
    let words = cmd.raw_from_program();
    match cmd.program() {
        Some("rm") => {
            let targets: Vec<&String> = words.iter().skip(1).filter(|w| !w.starts_with('-')).collect();
            let glob = targets.iter().any(|w| w.contains('*') && !w.starts_with(['"', '\'']));
            (recursive(cmd) || glob)
                && targets.iter().any(|w| !w.starts_with(['/', '~', '$', '"', '\'', '`']))
        }
        Some("git") => {
            words.get(1).is_some_and(|w| w == "clean") && cmd.command.has_option(&["--force"], 'f')
        }
        _ => false,
    }
}

/// A script with an interpreter line that never sets `-e`, so that it carries on after a
/// command fails and later commands work on missing files or half-done steps. Only
/// scripts that run on their own count; files without an interpreter line are usually
/// sourced by others, which decide. Scripts with fewer than three commands, those that
/// trap `ERR`, those that source another file (which may set `-e` for them) and those in
/// which fewer than two commands could fail unhandled are left alone. A command is handled
/// when it is a condition or part of a `&&` or `||` list; assignments and builtins such as
/// `echo`, `exit` or `export` do not count.
pub(crate) struct ErrexitNotSet(RuleInfo);

impl ErrexitNotSet {
    pub(crate) fn new() -> Self {
        Self(info(
            "errexit-not-set",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "a script never runs `set -e`, so it carries on after a command fails",
        ))
    }

    fn run(cx: &mut Context<'_>) {
        let script = script(cx);
        let Some(shebang) = script.shebang.as_deref() else { return };
        if !matches!(interpreter(shebang), Some("sh" | "bash" | "dash" | "ash" | "ksh"))
            || script.errexit.is_some()
        {
            return;
        }
        let traps_errors = script
            .commands
            .iter()
            .any(|c| c.program() == Some("trap") && c.command.words.iter().any(|w| w == "ERR"));
        let sources = script.commands.iter().any(|c| matches!(c.program(), Some("source" | ".")));
        if traps_errors || sources || script.commands.len() < 3 {
            return;
        }
        let listed = |k| k == AND_AND || k == OR_OR;
        let mut unhandled = 0;
        // Inside an array written over several lines, `LIST=(` up to `)`.
        let mut in_array = false;
        for (i, c) in script.commands.iter().enumerate() {
            let text = cx.text_of(cx.tree().node(c.node));
            if in_array {
                in_array = !text.contains(')');
                continue;
            }
            if assigns_only(c) {
                in_array = text.contains("=(") && !text.contains(')');
                continue;
            }
            let joined = listed(c.after) || (i > 0 && listed(script.commands[i - 1].after));
            if !joined && !c.is_condition() && c.program().is_some_and(|p| !HARMLESS.contains(&p)) {
                unhandled += 1;
            }
        }
        if unhandled < 2 {
            return;
        }
        let node = cx.tree().node(script.commands[0].node);
        cx.report(node, "the script does not set `-e`, so it carries on after a command fails")
            .note("add `set -e` (or `set -eu`) near the top, and handle expected failures with `|| true`")
            .emit();
    }
}
rule_impl!(ErrexitNotSet);

/// Whether a command only assigns variables: `RET=0`, `A=1 B=2`, or an array, `LIST=(a b)`,
/// whose first word is `LIST=` or `LIST=(`.
fn assigns_only(c: &Cmd) -> bool {
    let assignment = |w: &str| {
        w.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+'))
        })
    };
    let words = &c.command.words;
    words.first().is_some_and(|w| assignment(w) && (w.ends_with('=') || w.ends_with("=(")))
        || words.iter().all(|w| assignment(w))
}

/// Builtins whose failure leaves nothing half done for the commands after them.
const HARMLESS: &[&str] = &[
    "echo", "printf", "exit", "return", ":", "true", "false", "continue", "break", "shift", "export",
    "local", "declare", "typeset", "readonly", "unset", "set", "trap", "sleep", "wait", "read", "test", "[",
    "[[", "for", "case", "esac", "fi", "done", "}", ")", "select", "function",
];

/// The program an interpreter line runs: `bash` for `#!/bin/bash` and `#!/usr/bin/env bash`.
fn interpreter(shebang: &str) -> Option<&str> {
    let mut words =
        shebang.trim_start_matches("#!").split_whitespace().map(|w| w.rsplit('/').next().unwrap_or(w));
    let first = words.next()?;
    if first == "env" { words.find(|w| !w.starts_with('-') && !w.contains('=')) } else { Some(first) }
}
