//! Clang as a reference: which functions and classes it sees defined in a file, and at
//! which lines. Clang is asked through libclang by `clang_definitions.py`, which needs
//! Python 3 and the library; `TX0_LIBCLANG` names the library if it is not found under
//! `/usr/lib/llvm-*`. Tests that use it skip when either is missing. Neither is linked nor
//! shipped: they run in tests only.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use tx0_cpp::kind::*;
use tx0_syntax::SyntaxTree;

/// What a definition defines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum What {
    Function,
    Class,
}

/// What clang said about one file.
#[derive(Clone, Debug, Default)]
pub(crate) struct Verdict {
    /// The number of errors clang reported, or `None` if it did not parse the file.
    pub(crate) errors: Option<usize>,
    /// Definitions by kind, line of the name, and name.
    pub(crate) definitions: Vec<(What, u32, String)>,
}

/// The library, if one can be found.
fn libclang() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("TX0_LIBCLANG") {
        return Some(PathBuf::from(path));
    }
    let mut found: Vec<PathBuf> = fs::read_dir("/usr/lib")
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("llvm-")))
        .flat_map(|dir| fs::read_dir(dir.join("lib")).into_iter().flatten().filter_map(Result::ok))
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            name.strip_prefix("libclang-").is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
                && name.contains(".so")
        })
        .collect();
    found.sort();
    found.pop()
}

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/clang_definitions.py")
}

/// Whether the reference can be asked, or why not.
pub(crate) fn available() -> Result<(), String> {
    if libclang().is_none() {
        return Err("libclang not found; set TX0_LIBCLANG".to_owned());
    }
    match Command::new("python3").arg("--version").output() {
        Ok(output) if output.status.success() => Ok(()),
        _ => Err("cannot run python3".to_owned()),
    }
}

/// The flags clang gets by default: C++20 and the system's GCC headers, since libclang
/// alone does not find them.
pub(crate) fn default_flags() -> Vec<String> {
    let mut flags = vec!["-x".to_owned(), "c++".to_owned(), "-std=c++20".to_owned()];
    let gcc = Path::new("/usr/lib/gcc/x86_64-linux-gnu");
    let version = fs::read_dir(gcc)
        .ok()
        .and_then(|entries| entries.filter_map(Result::ok).map(|entry| entry.file_name()).max())
        .map(|name| name.to_string_lossy().into_owned());
    if let Some(version) = version {
        for dir in [
            format!("/usr/include/c++/{version}"),
            format!("/usr/include/x86_64-linux-gnu/c++/{version}"),
            format!("/usr/lib/gcc/x86_64-linux-gnu/{version}/include"),
        ] {
            flags.push("-isystem".to_owned());
            flags.push(dir);
        }
    }
    for dir in ["/usr/include/x86_64-linux-gnu", "/usr/include"] {
        flags.push("-isystem".to_owned());
        flags.push(dir.to_owned());
    }
    flags
}

/// The verdicts for `paths`, in order, computed on all cores.
pub(crate) fn verdicts(paths: &[PathBuf], flags: &[String]) -> Vec<Verdict> {
    let Some(library) = libclang() else { return vec![Verdict::default(); paths.len()] };
    let threads = thread::available_parallelism().map_or(4, std::num::NonZero::get);
    let chunk = paths.len().div_ceil(threads * 4).max(1);
    let chunks: Vec<&[PathBuf]> = paths.chunks(chunk).collect();
    let next = AtomicUsize::new(0);
    let mut results: Vec<(usize, Vec<Verdict>)> = thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                let (next, chunks, library) = (&next, &chunks, &library);
                scope.spawn(move || {
                    let mut out = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(chunk) = chunks.get(index) else { break };
                        out.push((index, run(library, chunk, flags)));
                    }
                    out
                })
            })
            .collect();
        workers.into_iter().flat_map(|worker| worker.join().expect("a clang worker finished")).collect()
    });
    results.sort_by_key(|(index, _)| *index);
    results.into_iter().flat_map(|(_, verdicts)| verdicts).collect()
}

/// Runs the script on `paths` and reads its output.
fn run(library: &Path, paths: &[PathBuf], flags: &[String]) -> Vec<Verdict> {
    let child = Command::new("python3")
        .arg("-I")
        .arg(script())
        .arg(library)
        .args(flags)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else { return vec![Verdict::default(); paths.len()] };
    let mut list = String::new();
    for path in paths {
        let _ = writeln!(list, "{}", path.display());
    }
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(list.as_bytes());
    }
    let output = child.wait_with_output().map(|output| output.stdout).unwrap_or_default();
    let mut by_path: BTreeMap<String, Verdict> = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in String::from_utf8_lossy(&output).lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        match fields.as_slice() {
            ["file", path, errors] => {
                let errors = errors.parse::<i64>().ok().and_then(|n| usize::try_from(n).ok());
                by_path.insert((*path).to_owned(), Verdict { errors, definitions: Vec::new() });
                current = Some((*path).to_owned());
            }
            ["def", what, line, name] => {
                let what = if *what == "class" { What::Class } else { What::Function };
                if let (Some(path), Ok(line)) = (&current, line.parse())
                    && let Some(verdict) = by_path.get_mut(path)
                {
                    verdict.definitions.push((what, line, (*name).to_owned()));
                }
            }
            _ => {}
        }
    }
    paths.iter().map(|path| by_path.remove(&path.display().to_string()).unwrap_or_default()).collect()
}

/// A definition in our tree: what it defines and the lines from its start to its body,
/// between which clang reports the line of the name.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Definition {
    pub(crate) what: What,
    pub(crate) first_line: u32,
    pub(crate) body_line: u32,
}

/// The function definitions with a body and the classes with members in our tree, at any
/// depth outside function bodies.
pub(crate) fn definitions(tree: &SyntaxTree) -> Vec<Definition> {
    let text = tree.text();
    let line_of = |offset: u32| {
        let line = text[..offset as usize].split(|&b| b == b'\n').count();
        u32::try_from(line).unwrap_or(u32::MAX)
    };
    let mut out = Vec::new();
    for node in tree.root().descendants() {
        let (what, body) = match node.kind() {
            FUNCTION_DEF => {
                let body =
                    node.children().find(|c| matches!(c.kind(), COMPOUND_STMT | TRY_STMT | DEFAULT_BODY));
                (What::Function, body)
            }
            CLASS_SPEC => (What::Class, node.child(MEMBER_LIST)),
            _ => continue,
        };
        let Some(body) = body else { continue };
        let first_line = line_of(node.text_range().start);
        let body_line = line_of(body.text_range().start).max(first_line);
        out.push(Definition { what, first_line, body_line });
    }
    out
}

/// How a file's definitions compare.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Comparison {
    /// Clang's definitions, and how many of them we have, per kind.
    pub(crate) functions: usize,
    pub(crate) functions_found: usize,
    pub(crate) classes: usize,
    pub(crate) classes_found: usize,
}

impl Comparison {
    pub(crate) fn add(&mut self, other: Self) {
        self.functions += other.functions;
        self.functions_found += other.functions_found;
        self.classes += other.classes;
        self.classes_found += other.classes_found;
    }
}

/// Matches clang's definitions with ours: each of ours matches at most one of the same
/// kind whose line lies between its start and its body. Returns the counts and clang's
/// definitions that we miss.
pub(crate) fn compare(verdict: &Verdict, ours: &[Definition]) -> (Comparison, Vec<(What, u32, String)>) {
    let mut used = vec![false; ours.len()];
    let mut comparison = Comparison::default();
    let mut missed = Vec::new();
    for (what, line, name) in &verdict.definitions {
        let found = ours
            .iter()
            .enumerate()
            .find(|(index, def)| {
                !used[*index] && def.what == *what && (def.first_line..=def.body_line).contains(line)
            })
            .map(|(index, _)| index);
        if let Some(index) = found {
            used[index] = true;
        } else {
            missed.push((*what, *line, name.clone()));
        }
        match what {
            What::Function => {
                comparison.functions += 1;
                comparison.functions_found += usize::from(found.is_some());
            }
            What::Class => {
                comparison.classes += 1;
                comparison.classes_found += usize::from(found.is_some());
            }
        }
    }
    (comparison, missed)
}
