//! The `tx0` command.
//!
//! The command line is parsed by hand: there are few commands, and a parser of our own keeps
//! the binary small and its behaviour easy to read.

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

mod changes;
mod check;
pub mod lsp;
pub mod mcp;

use tx0_diagnostics::suppress::Date;
use tx0_fingerprint::Fingerprint;
use tx0_index::{Changes, Index, Options, Scope, Tree};
use tx0_sys::watch::{Event, Watcher};

pub const USAGE: &str = "\
usage: tx0 <command> [options]

commands:
  check [PATH] [--format human|json|sarif] [--since REV]
                         check the files of PATH and report what the rules find; with
                         --since, only findings on lines changed since the git revision REV
  fix [PATH] [--unsafe]  apply the safe fixes of findings, and with --unsafe also those that
                         may change behaviour
  init [PATH]            write a commented tx0.toml and show how to connect editors and agents
  rules [PATH] [--path FILE]
                         list the rules, and whether each runs on FILE
  explain RULE FILE [PATH]
                         say why RULE runs on FILE or not
  status [PATH]          refresh the index of PATH and show what changed since the last run
  tree [PATH] [--depth N]
                         show the fingerprints of PATH and its directories
  diff A B               list the files that differ between two directories
  watch [PATH]           keep the index of PATH current and show changes as they happen
  lsp [PATH]             run a language server that shows findings in the editor as you type
  mcp [PATH]             serve the tools check, rules and explain to coding agents over stdio
  help                   show this text

options:
  --timings              print how long each step took, on standard error
";

/// Where state is kept between runs.
#[derive(Clone, Debug)]
pub struct Context {
    pub cache: PathBuf,
    pub timings: bool,
    /// The date suppressions are measured against.
    pub today: Date,
}

#[derive(Debug)]
pub enum Error {
    Usage(String),
    Io(PathBuf, io::Error),
    /// `tx0.toml` cannot be used; each line is one problem.
    Config(PathBuf, Vec<String>),
    /// A check found this many findings. Not a failure of the command, but of the code.
    Findings(usize),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(message) => write!(f, "{message}\n\n{USAGE}"),
            Self::Io(path, error) => write!(f, "{}: {error}", path.display()),
            Self::Config(path, problems) => {
                for problem in problems {
                    writeln!(f, "{}: {problem}", path.display())?;
                }
                Ok(())
            }
            Self::Findings(count) => write!(f, "{count} findings"),
        }
    }
}

impl std::error::Error for Error {}

/// Runs a command line (without the program name) and writes its output to `out`.
///
/// # Errors
///
/// On a malformed command line, and on file system errors.
pub fn run(args: &[String], context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let mut args: Vec<&str> = args.iter().map(String::as_str).collect();
    let timings = take_flag(&mut args, "--timings") || context.timings;
    let context = Context { timings, ..context.clone() };
    let write = |r: io::Result<()>| r.map_err(|e| Error::Io(PathBuf::from("<output>"), e));
    match args.as_slice() {
        [] | ["help" | "--help" | "-h"] => write(out.write_all(USAGE.as_bytes())),
        ["--version"] => write(writeln!(out, "tx0 {}", env!("CARGO_PKG_VERSION"))),
        ["check", rest @ ..] => {
            let mut rest = rest.to_vec();
            let format = take_text(&mut rest, "--format")?.unwrap_or("human");
            let since = take_text(&mut rest, "--since")?;
            check::run(&canonical(&one_path(&rest)?)?, format, since, &context, out)
        }
        ["rules", rest @ ..] => {
            let mut rest = rest.to_vec();
            let path = take_text(&mut rest, "--path")?;
            let listing = check::rules_listing(&canonical(&one_path(&rest)?)?, path, false)?;
            write(out.write_all(listing.as_bytes()))
        }
        ["explain", rule, path, rest @ ..] => {
            let text = check::explain(&canonical(&one_path(rest)?)?, rule, path)?;
            write(out.write_all(text.as_bytes()))
        }
        ["init", rest @ ..] => init(&canonical(&one_path(rest)?)?, out),
        ["fix", rest @ ..] => {
            let mut rest = rest.to_vec();
            let unsafe_too = take_flag(&mut rest, "--unsafe");
            check::fix(&canonical(&one_path(&rest)?)?, unsafe_too, &context, out)
        }
        ["status", rest @ ..] => status(&one_path(rest)?, &context, out),
        ["tree", rest @ ..] => {
            let mut rest = rest.to_vec();
            let depth = take_value(&mut rest, "--depth")?.unwrap_or(1);
            tree(&one_path(&rest)?, depth, &context, out)
        }
        ["diff", a, b] => diff(Path::new(a), Path::new(b), &context, out),
        ["watch", rest @ ..] => watch(&one_path(rest)?, &context, out, None),
        ["lsp", rest @ ..] => lsp::serve(&canonical(&one_path(rest)?)?, &context, io::stdin().lock(), out),
        ["mcp", rest @ ..] => mcp::serve(&one_path(rest)?, &context, io::stdin().lock(), out),
        [command, ..] => Err(Error::Usage(format!("unknown command or arguments: {command}"))),
    }
}

fn take_flag(args: &mut Vec<&str>, flag: &str) -> bool {
    let before = args.len();
    args.retain(|a| *a != flag);
    args.len() != before
}

fn take_text<'a>(args: &mut Vec<&'a str>, name: &str) -> Result<Option<&'a str>, Error> {
    let Some(position) = args.iter().position(|a| *a == name) else {
        return Ok(None);
    };
    let value = *args.get(position + 1).ok_or_else(|| Error::Usage(format!("{name} needs a value")))?;
    args.drain(position..=position + 1);
    Ok(Some(value))
}

fn take_value(args: &mut Vec<&str>, name: &str) -> Result<Option<usize>, Error> {
    let Some(position) = args.iter().position(|a| *a == name) else {
        return Ok(None);
    };
    let value = args.get(position + 1).ok_or_else(|| Error::Usage(format!("{name} needs a value")))?;
    let parsed = value.parse().map_err(|_| Error::Usage(format!("{name} needs a number, not {value}")))?;
    args.drain(position..=position + 1);
    Ok(Some(parsed))
}

/// The one optional path of a command. Anything that looks like an option is not a path: a
/// mistyped option would otherwise be reported as a missing file. A path that starts with
/// `-` can be written as `./-name`.
fn one_path(args: &[&str]) -> Result<PathBuf, Error> {
    if let Some(option) = args.iter().find(|a| a.starts_with('-')) {
        return Err(Error::Usage(format!("unknown option `{option}`")));
    }
    match args {
        [] => Ok(PathBuf::from(".")),
        [path] => Ok(PathBuf::from(path)),
        _ => Err(Error::Usage("expected at most one path".into())),
    }
}

/// Times a step and reports it on standard error if asked to.
pub(crate) fn timed<T>(context: &Context, step: &str, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let value = f();
    if context.timings {
        eprintln!("{step}: {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    }
    value
}

/// The state kept for one root: its index file and the probe that gives the scan clock.
///
/// The probe has to be on the same file system as the files. It lives next to the index when
/// the cache is on that file system, and in the repository's `.git` directory otherwise.
pub(crate) struct State {
    pub(crate) index: PathBuf,
    pub(crate) probe: PathBuf,
}

impl State {
    pub(crate) fn for_root(root: &Path, context: &Context) -> Result<Self, Error> {
        let key = Fingerprint::of("tx0 cli root v1", &root.to_string_lossy().into_owned());
        let dir = context.cache.join("roots").join(&key.to_hex()[..20]);
        fs::create_dir_all(&dir).map_err(|e| Error::Io(dir.clone(), e))?;
        let git = root.join(".git");
        let probe =
            if same_device(root, &dir) || !git.is_dir() { dir.join("clock") } else { git.join("tx0-clock") };
        Ok(Self { index: dir.join("index"), probe })
    }

    fn load(&self) -> Index {
        fs::read(&self.index).ok().and_then(|bytes| Index::decode(&bytes).ok()).unwrap_or_default()
    }

    fn save(&self, index: &Index) -> Result<(), Error> {
        let temp = self.index.with_extension("new");
        fs::write(&temp, index.encode())
            .and_then(|()| fs::rename(&temp, &self.index))
            .map_err(|e| Error::Io(self.index.clone(), e))
    }
}

#[cfg(unix)]
fn same_device(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (fs::metadata(a), fs::metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn same_device(_: &Path, _: &Path) -> bool {
    false
}

fn canonical(path: &Path) -> Result<PathBuf, Error> {
    fs::canonicalize(path).map_err(|e| Error::Io(path.to_owned(), e))
}

pub(crate) fn refreshed(root: &Path, context: &Context) -> Result<(Index, Changes), Error> {
    let state = State::for_root(root, context)?;
    let mut index = timed(context, "load index", || state.load());
    let changes = timed(context, "refresh", || index.refresh(root, &state.probe))
        .map_err(|e| Error::Io(root.to_owned(), e))?;
    if !changes.is_empty() || changes.read > 0 {
        timed(context, "save index", || state.save(&index))?;
    }
    Ok((index, changes))
}

fn status(path: &Path, context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let root = canonical(path)?;
    let (index, changes) = refreshed(&root, context)?;
    let io = |e| Error::Io(PathBuf::from("<output>"), e);
    for (mark, list) in [("A", &changes.added), ("M", &changes.modified), ("D", &changes.removed)] {
        for path in list {
            writeln!(out, "{mark} {path}").map_err(io)?;
        }
    }
    for path in &changes.skipped {
        writeln!(out, "? {path} (name is not valid UTF-8, not indexed)").map_err(io)?;
    }
    writeln!(
        out,
        "{} files, {} added, {} modified, {} removed, {} read",
        index.entries().len(),
        changes.added.len(),
        changes.modified.len(),
        changes.removed.len(),
        changes.read
    )
    .map_err(io)
}

fn tree(path: &Path, depth: usize, context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let root = canonical(path)?;
    let (index, _) = refreshed(&root, context)?;
    let tree = timed(context, "tree", || Tree::of_index(&index));
    let mut dirs: Vec<&str> = index
        .entries()
        .iter()
        .filter_map(|e| e.path.rsplit_once('/').map(|(dir, _)| dir))
        .flat_map(|dir| dir.match_indices('/').map(|(i, _)| &dir[..i]).chain([dir]))
        .filter(|dir| dir.split('/').count() <= depth)
        .collect();
    dirs.sort_unstable();
    dirs.dedup();
    let io = |e| Error::Io(PathBuf::from("<output>"), e);
    writeln!(out, "{}  .", tree.root()).map_err(io)?;
    for dir in dirs {
        if let Some(fp) = tree.get(dir) {
            writeln!(out, "{fp}  {dir}/").map_err(io)?;
        }
    }
    Ok(())
}

fn diff(a: &Path, b: &Path, context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let (left, _) = refreshed(&canonical(a)?, context)?;
    let (right, _) = refreshed(&canonical(b)?, context)?;
    let result = timed(context, "diff", || Tree::of_index(&left).diff(&Tree::of_index(&right)));
    let io = |e| Error::Io(PathBuf::from("<output>"), e);
    for path in &result.paths {
        writeln!(out, "{path}").map_err(io)?;
    }
    Ok(())
}

/// Keeps the index of `path` current from change notifications and reports every batch of
/// changes with the time it took. Runs until interrupted, or for `batches` batches.
///
/// # Errors
///
/// If the system offers no change notifications, and on file system errors.
pub fn watch(
    path: &Path,
    context: &Context,
    out: &mut dyn Write,
    batches: Option<usize>,
) -> Result<(), Error> {
    let root = canonical(path)?;
    let state = State::for_root(&root, context)?;
    let io_error = |e| Error::Io(root.clone(), e);
    let options = Options::default();
    let mut index = state.load();
    index.refresh_with(&root, &state.probe, options).map_err(io_error)?;
    state.save(&index)?;
    let mut scope = Scope::new(&root, options);
    let mut watcher = Watcher::new(&root).map_err(io_error)?;
    watch_below(&mut watcher, &mut scope, "").map_err(io_error)?;
    let output = |e| Error::Io(PathBuf::from("<output>"), e);
    writeln!(out, "watching {} files in {} directories", index.entries().len(), watcher.len())
        .map_err(output)?;
    out.flush().map_err(output)?;

    let mut remaining = batches;
    while remaining != Some(0) {
        let events = watcher.wait().map_err(io_error)?;
        let start = Instant::now();
        let structural = events.iter().any(|event| match event {
            Event::Rescan => true,
            Event::Changed { path, is_dir } => *is_dir || path.rsplit('/').next() == Some(".gitignore"),
        });
        let changes = if structural {
            // New directories, moved trees or changed rules: look at everything again.
            scope = Scope::new(&root, options);
            watch_below(&mut watcher, &mut scope, "").map_err(io_error)?;
            index.refresh_with(&root, &state.probe, options).map_err(io_error)?
        } else {
            let paths: Vec<String> = events
                .into_iter()
                .filter_map(|event| match event {
                    Event::Changed { path, .. } => Some(path),
                    Event::Rescan => None,
                })
                .collect();
            index.refresh_paths(&mut scope, &paths).map_err(io_error)?
        };
        let elapsed = start.elapsed();
        if changes.is_empty() {
            continue;
        }
        for (mark, list) in [("A", &changes.added), ("M", &changes.modified), ("D", &changes.removed)] {
            for path in list {
                writeln!(out, "{mark} {path}").map_err(output)?;
            }
        }
        writeln!(out, "  index updated in {:.2} ms", elapsed.as_secs_f64() * 1000.0).map_err(output)?;
        out.flush().map_err(output)?;
        state.save(&index)?;
        remaining = remaining.map(|n| n - 1);
    }
    Ok(())
}

/// Watches `dir` and every directory below it that belongs to the tree.
fn watch_below(watcher: &mut Watcher, scope: &mut Scope, dir: &str) -> io::Result<()> {
    watcher.watch(dir)?;
    let full = if dir.is_empty() { scope.root().to_owned() } else { scope.root().join(dir) };
    let Ok(entries) = fs::read_dir(full) else { return Ok(()) };
    let mut subdirs: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            e.file_name().to_str().map(|name| format!("{dir}{}{name}", if dir.is_empty() { "" } else { "/" }))
        })
        .collect();
    subdirs.sort_unstable();
    for sub in subdirs {
        if scope.includes(&sub, true) {
            watch_below(watcher, scope, &sub)?;
        }
    }
    Ok(())
}

const CONFIG_TEMPLATE: &str = r#"# Configuration of tx0. Every setting is optional.

# Which rules run: "default" (bugs and security problems with measured precision),
# "recommended", "strict" or "all". Each tier includes the ones before it.
tier = "default"

# Paths that are not checked, as in .gitignore.
# exclude = ["vendor/**", "third_party/**"]

# Levels per rule or per package: "off", "note", "warning" or "error".
# [rules]
# "tx0/go:*" = "warning"
# "tx0/go:unreachable-code" = "error"

# Settings for some paths only.
# [[overrides]]
# paths = ["**/*_test.go"]
# rules = { "tx0/go:identical-operands" = "off" }
"#;

/// Writes `tx0.toml` if there is none, and says how to use tx0 from editors and agents.
fn init(root: &Path, out: &mut dyn Write) -> Result<(), Error> {
    let path = root.join(check::CONFIG_FILE);
    let output = |e| Error::Io(PathBuf::from("<output>"), e);
    if path.exists() {
        writeln!(out, "{} exists; nothing written", path.display()).map_err(output)?;
    } else {
        fs::write(&path, CONFIG_TEMPLATE).map_err(|e| Error::Io(path.clone(), e))?;
        writeln!(out, "wrote {}", path.display()).map_err(output)?;
    }
    write!(
        out,
        "\nnext:\n  tx0 check                  check the tree\n  tx0 check --since main     only lines changed since main\n\neditors: run `tx0 lsp` as the language server for Go files\nagents:  add `tx0 mcp` as a tool server, for example `claude mcp add tx0 -- tx0 mcp`\n"
    )
    .map_err(output)
}
