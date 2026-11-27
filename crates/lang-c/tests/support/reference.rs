//! GCC as a reference: whether it accepts a file, which functions it sees defined there,
//! and which lines of the file its preprocessor keeps. Tests that use it skip when `gcc` is
//! not available; `TX0_GCC` names the compiler if it is not on the path.
//!
//! The definitions come from `-aux-info`, which lists every function declared or defined
//! in a translation unit with the file and line of its name, after preprocessing. A
//! definition made by a macro is listed at the line where the macro is used. The kept lines
//! come from the line markers of `gcc -E`: a line of the file is active if the
//! preprocessor emitted tokens for it.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use tx0_c::kind::*;
use tx0_syntax::{SyntaxNode, SyntaxTree};

/// What GCC said about one file.
#[derive(Clone, Debug, Default)]
pub(crate) struct Verdict {
    pub(crate) accepted: bool,
    /// The first error, if any.
    pub(crate) message: String,
    /// Function definitions in the file itself, by the line of their name, with the name.
    pub(crate) definitions: Vec<(u32, String)>,
    /// For each line, from 1 on, whether the preprocessor kept it. Index 0 is unused.
    pub(crate) active: Vec<bool>,
}

fn gcc() -> String {
    std::env::var("TX0_GCC").unwrap_or_else(|_| "gcc".to_owned())
}

/// Whether the compiler can be run.
pub(crate) fn available() -> Result<(), String> {
    match Command::new(gcc()).arg("--version").output() {
        // On macOS, `gcc` is Clang under another name, which has no `-aux-info`.
        Ok(output) if output.stdout.windows(5).any(|w| w == b"clang") => Err("gcc is Clang".to_owned()),
        Ok(output) if output.status.success() => Ok(()),
        Ok(_) => Err("gcc --version failed".to_owned()),
        Err(error) => Err(format!("cannot run gcc: {error}")),
    }
}

/// The verdicts for `paths`, in order, computed on all cores. `scratch` holds the files
/// `-aux-info` writes.
pub(crate) fn verdicts(paths: &[PathBuf], flags: &[String], scratch: &Path) -> Vec<Verdict> {
    let next = AtomicUsize::new(0);
    let threads = thread::available_parallelism().map_or(4, std::num::NonZero::get);
    let mut results: Vec<(usize, Verdict)> = thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|worker| {
                let next = &next;
                scope.spawn(move || {
                    let mut out = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(path) = paths.get(index) else { break };
                        let aux = scratch.join(format!("aux{worker}.txt"));
                        out.push((index, verdict(path, flags, &aux)));
                    }
                    out
                })
            })
            .collect();
        workers.into_iter().flat_map(|worker| worker.join().expect("a gcc worker finished")).collect()
    });
    results.sort_by_key(|(index, _)| *index);
    results.into_iter().map(|(_, verdict)| verdict).collect()
}

fn verdict(path: &Path, flags: &[String], aux: &Path) -> Verdict {
    let _ = fs::remove_file(aux);
    let output = Command::new(gcc())
        .args(["-fsyntax-only", "-w", "-fmax-errors=1"])
        .args(flags)
        .arg("-aux-info")
        .arg(aux)
        .arg(path)
        .output();
    let Ok(output) = output else {
        return Verdict { message: "gcc did not run".to_owned(), ..Verdict::default() };
    };
    let stderr = String::from_utf8_lossy(&output.stderr);
    let message = stderr.lines().find(|line| line.contains("error")).unwrap_or_default().to_owned();
    let shown = path.to_string_lossy();
    let definitions = fs::read_to_string(aux).map(|text| definitions_in(&text, &shown)).unwrap_or_default();
    let active = active_lines(path, flags);
    Verdict { accepted: output.status.success(), message, definitions, active }
}

/// Function definitions of `file` in `-aux-info` output, where each line reads like
/// `/* file:12:NF */ static int f (int a);`, with `F` for a definition.
fn definitions_in(text: &str, file: &str) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("/* ") else { continue };
        let Some((location, declaration)) = rest.split_once(" */ ") else { continue };
        let mut parts = location.rsplitn(3, ':');
        let (Some(flags), Some(number), Some(path)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        if path != file || !flags.ends_with('F') {
            continue;
        }
        let Ok(number) = number.parse() else { continue };
        out.push((number, function_name(declaration)));
    }
    out
}

/// The name in a declaration as `-aux-info` prints it: the first name before ` (` that
/// is not a keyword.
fn function_name(declaration: &str) -> String {
    const KEYWORDS: [&str; 14] = [
        "int", "void", "char", "long", "short", "unsigned", "signed", "double", "float", "_Bool", "const",
        "volatile", "__int128", "_Complex",
    ];
    let bytes = declaration.as_bytes();
    let mut from = 0;
    while let Some(at) = declaration[from..].find(" (") {
        let end = from + at;
        let start = bytes[..end]
            .iter()
            .rposition(|&b| !(b.is_ascii_alphanumeric() || b == b'_'))
            .map_or(0, |p| p + 1);
        let name = &declaration[start..end];
        if !name.is_empty() && !KEYWORDS.contains(&name) {
            return name.to_owned();
        }
        from = end + 2;
    }
    String::new()
}

/// The lines of `path` for which `gcc -E` emits tokens.
fn active_lines(path: &Path, flags: &[String]) -> Vec<bool> {
    let Ok(output) = Command::new(gcc()).args(["-E", "-w"]).args(flags).arg(path).output() else {
        return Vec::new();
    };
    let shown = format!("\"{}\"", path.to_string_lossy());
    let text = String::from_utf8_lossy(&output.stdout);
    let mut active = Vec::new();
    let mut in_file = false;
    let mut line = 0usize;
    for out in text.lines() {
        if let Some(marker) = out.strip_prefix("# ") {
            let mut parts = marker.splitn(3, ' ');
            if let (Some(number), Some(file)) = (parts.next(), parts.next())
                && let Ok(number) = number.parse::<usize>()
            {
                in_file = file == shown;
                line = number;
                continue;
            }
        }
        if in_file && !out.trim().is_empty() {
            if active.len() <= line {
                active.resize(line + 1, false);
            }
            active[line] = true;
        }
        line += 1;
    }
    active
}

/// A function definition in our tree.
#[derive(Clone, Debug)]
pub(crate) struct Definition {
    /// The line of the name, and of the `{` of the body. GCC reports a definition at the
    /// line of its name, or for some forms, such as an attribute between a `*` and the
    /// name, at that of the body; any line between them counts as the same.
    pub(crate) name_line: u32,
    pub(crate) body_line: u32,
    pub(crate) name: String,
}

/// The function definitions in our tree, at any depth. For a definition whose name a
/// macro makes, as in `SYSCALL_DEFINE1(f, int, a) { ... }`, the name is that of the macro.
pub(crate) fn definitions(tree: &SyntaxTree) -> Vec<Definition> {
    let text = tree.text();
    let line_of = |offset: u32| {
        let line = text[..offset as usize].split(|&b| b == b'\n').count();
        u32::try_from(line).unwrap_or(u32::MAX)
    };
    let mut out = Vec::new();
    for node in tree.root().descendants().filter(|node| node.kind() == FUNCTION_DEF) {
        let Some(name) = declared_name(node) else { continue };
        let Some(token) = name.first_token() else { continue };
        let name_line = line_of(token.text_range().start);
        let body_line = node
            .child(COMPOUND_STMT)
            .map_or(name_line, |body| line_of(body.text_range().start))
            .max(name_line);
        out.push(Definition {
            name_line,
            body_line,
            name: String::from_utf8_lossy(token.text()).into_owned(),
        });
    }
    out
}

/// The `NAME` of the declarator of a function definition, outside its parameters.
fn declared_name(definition: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let declarator = definition.children().find(|child| {
        matches!(
            child.kind(),
            FUNCTION_DECLARATOR | POINTER_DECLARATOR | PAREN_DECLARATOR | NAME | ARRAY_DECLARATOR
        )
    })?;
    let mut node = declarator;
    loop {
        if node.kind() == NAME {
            return Some(node);
        }
        node = node.children().find(|child| child.kind() != PARAM_LIST && child.kind() != MACRO_SPECIFIER)?;
    }
}

/// How the definitions of one file compare.
#[derive(Clone, Debug, Default)]
pub(crate) struct Comparison {
    /// GCC's definitions, and those of them we found at the same line.
    pub(crate) reference: usize,
    pub(crate) found: usize,
    /// GCC's definitions whose name does not appear on their line: made by a macro.
    pub(crate) made_by_macros: usize,
    pub(crate) made_by_macros_found: usize,
    /// Our definitions on lines the preprocessor kept, and those of them GCC has too.
    pub(crate) ours_active: usize,
    pub(crate) ours_confirmed: usize,
    /// Our definitions on lines the preprocessor did not keep.
    pub(crate) ours_inactive: usize,
    /// Lines of definitions GCC has and we do not, and of ours on active lines that GCC
    /// does not have.
    pub(crate) missed: Vec<u32>,
    pub(crate) extra: Vec<u32>,
}

pub(crate) fn compare(text: &[u8], verdict: &Verdict, ours: &[Definition]) -> Comparison {
    let lines: Vec<&[u8]> = text.split(|&b| b == b'\n').collect();
    let reference_lines: BTreeSet<u32> = verdict.definitions.iter().map(|(line, _)| *line).collect();
    let mut comparison = Comparison::default();
    for &(line, ref name) in &verdict.definitions {
        let visible = lines.get(line as usize - 1).is_some_and(|text| contains_word(text, name.as_bytes()));
        let found =
            ours.iter().any(|definition| (definition.name_line..=definition.body_line).contains(&line));
        comparison.reference += 1;
        comparison.found += usize::from(found);
        if !visible {
            comparison.made_by_macros += 1;
            comparison.made_by_macros_found += usize::from(found);
        }
        if !found {
            comparison.missed.push(line);
        }
    }
    let ours_lines: BTreeSet<(u32, u32)> =
        ours.iter().map(|definition| (definition.name_line, definition.body_line)).collect();
    for &(line, body) in &ours_lines {
        if verdict.active.get(line as usize).copied().unwrap_or(false) {
            comparison.ours_active += 1;
            if reference_lines.range(line..=body).next().is_some() {
                comparison.ours_confirmed += 1;
            } else {
                comparison.extra.push(line);
            }
        } else {
            comparison.ours_inactive += 1;
        }
    }
    comparison
}

fn contains_word(text: &[u8], word: &[u8]) -> bool {
    if word.is_empty() {
        return false;
    }
    let part = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    text.windows(word.len()).enumerate().any(|(at, window)| {
        window == word
            && (at == 0 || !part(text[at - 1]))
            && text.get(at + word.len()).is_none_or(|&b| !part(b))
    })
}
