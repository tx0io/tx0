//! The translation-unit view: a C file as the compiler sees it, after preprocessing.
//!
//! Without help, the pack reads a file as written. Where the tree tells how the file is
//! compiled, [`environment`] gives the rules a second view of each source file: its
//! translation unit, preprocessed by `tx0-c-preprocess` with the file's own flags.
//!
//! # Where the flags come from
//!
//! - `compile_commands.json` at the root of the tree or in `build/` under it, as `CMake`,
//!   Meson, Bear and the kernel's `gen_compile_commands.py` write it. A file is viewed as
//!   a unit if an entry compiles it; the first entry counts.
//! - Otherwise `compile_flags.txt` at the root, with one flag per line, as clangd reads
//!   it: the include directories and macros that every `.c` file of the tree is compiled
//!   with.
//!
//! The toolchain is the preprocessor's built-in GCC profile for x86-64 Linux, which also
//! gives the system include directories. tx0 needs no compiler installed: the compiler's
//! own headers, such as `stddef.h` and `limits.h`, are [built
//! in](tx0_c_preprocess::builtin) and searched where GCC's own directory stands. An
//! installed GCC's directory is searched before them, the profile's version or else the
//! newest installed, for headers such as the intrinsics that are not built in. The C
//! library's headers are those of the system; where they are missing, as on Windows
//! without an SDK, a unit that includes one fails and its file is read as written.
//! Without either file there is no environment, and every file is read as written only.
//! Headers are never viewed as units.
//!
//! # What the rules get
//!
//! Preprocessing yields the tokens of the whole unit, headers included. Of those, the view
//! keeps the ones that appear in the file itself after expansion: tokens written in it and
//! the expansions of the macros used in it, wherever the macros are defined. They are
//! rendered as text, which the C parser reads into a second tree, [`Expanded`], about as
//! large as the file's own; the declarations of the headers are not part of it. For each
//! token of that text, the view knows where it stands in the file: where it is spelled if
//! that is in the file, as for tokens written there and the arguments of macros, and else
//! the name of the outermost macro use that put it in place. A rule that looks at the
//! expanded tree reports through this map, at code in the file, never in a header.
//!
//! A unit whose preprocessing fails, for a header that cannot be found or an `#error`, is
//! not viewed:
//! macros its missing headers define would look like functions, and the file is read as
//! written instead. Nor is a source file without any `#include`, which is usually a piece
//! of another file that includes it after the headers it needs.
//!
//! # The cache key
//!
//! What the rules find in a viewed file depends on more than its text, so the view has a
//! fingerprint, which becomes part of the file's cache key: the compiler arguments and
//! directory of its entry, the profile, the content fingerprint of every file the unit
//! read, headers included, and the errors of preprocessing, such as headers that could not
//! be found. Editing a header
//! changes the key of exactly the units that read it. What the fingerprint does not see is
//! a header that is added in a directory searched before the one a header was found in;
//! as with compiler caches, such a change needs a clean cache.
//!
//! # Speed
//!
//! The check threads share four preprocessing sessions, each with its cache of headers,
//! so a header is read and expanded once per session and copied into later units that
//! include it with the same macros defined. A session starts over after 16 units,
//! which bounds the memory it holds. Making the view costs preprocessing even when
//! the cache of analyses holds the file, since the fingerprint needs to know what the unit
//! read; parsing the expanded text and running rules on it happen only on a miss.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};

use tx0_c_preprocess::builtin::BUILTIN_INCLUDE;
use tx0_c_preprocess::{Config, Profile, Session, Severity, read_compile_commands};
use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_rule::{Context, Environment, Report, View};
use tx0_syntax::{SyntaxNode, SyntaxTree};

/// Sessions kept for the check threads; a thread waits while all are in use.
const SESSIONS: usize = 4;

/// Units a session preprocesses before it starts over, which bounds the memory its files
/// and cache of headers hold.
const UNITS_PER_SESSION: u32 = 16;

/// The environment of a tree, if it has `compile_commands.json` or `compile_flags.txt`.
#[must_use]
pub fn environment(root: &Path) -> Option<Box<dyn Environment>> {
    let mut profile = Profile::gcc();
    profile.system_dirs = system_dirs(&profile.system_dirs, Path::new("/"));
    let profile = Arc::new(profile);
    let profile_text = profile.to_text();
    let mut units = Units {
        root: root.to_owned(),
        commands: BTreeMap::new(),
        flags: None,
        sessions: Mutex::new((Vec::new(), 0)),
        free: Condvar::new(),
    };
    for place in ["compile_commands.json", "build/compile_commands.json"] {
        let Ok(text) = std::fs::read_to_string(root.join(place)) else { continue };
        let Ok(commands) = read_compile_commands(&text) else { continue };
        for command in commands {
            let Some(path) = relative(root, &command.path()) else { continue };
            if units.commands.contains_key(&path) {
                continue;
            }
            let mut hasher = StableHasher::new("tx0 c unit command v1");
            hasher.write(&profile_text);
            hasher.write(&command.directory.to_string_lossy().into_owned());
            hasher.write(&command.arguments);
            let config = Config::from_command(Arc::clone(&profile), &command);
            units.commands.insert(path, Setup { config, fingerprint: hasher.finish() });
        }
        break;
    }
    if units.commands.is_empty() {
        let text = std::fs::read_to_string(root.join("compile_flags.txt")).ok()?;
        let args: Vec<String> =
            text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
        let mut hasher = StableHasher::new("tx0 c unit flags v1");
        hasher.write(&profile_text);
        hasher.write(&args);
        let config = Config::from_args(profile, &args, root);
        units.flags = Some(Setup { config, fingerprint: hasher.finish() });
    }
    Some(Box::new(units))
}

/// The system directories, with the built-in compiler headers where GCC's own directory,
/// `/usr/lib/gcc/<machine>/<version>/include`, stands. That directory stays in front of
/// them if it exists under `root`; if it does not, the one of the newest version installed
/// there takes its place, if any. Without such a directory the built-in headers come first.
fn system_dirs(dirs: &[PathBuf], root: &Path) -> Vec<PathBuf> {
    let under = |dir: &Path| root.join(dir.strip_prefix("/").unwrap_or(dir));
    let builtin = PathBuf::from(BUILTIN_INCLUDE);
    let mut out = Vec::new();
    for dir in dirs {
        let parts: Vec<_> = dir.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        let gcc = matches!(parts.as_slice(), [_, usr, lib, gcc, _, _, include]
            if usr == "usr" && lib == "lib" && gcc == "gcc" && include == "include");
        if !gcc {
            out.push(dir.clone());
            continue;
        }
        if under(dir).is_dir() {
            out.push(dir.clone());
        } else if let Some(versions) = dir.parent().and_then(Path::parent)
            && let Ok(entries) = std::fs::read_dir(under(versions))
        {
            let newest = entries
                .filter_map(Result::ok)
                .filter(|e| e.path().join("include").is_dir())
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let key: Vec<u32> = name.split('.').map(str::parse).collect::<Result<_, _>>().ok()?;
                    Some((key, name))
                })
                .max();
            out.extend(newest.map(|(_, name)| versions.join(name).join("include")));
        }
        out.push(builtin.clone());
    }
    if !out.contains(&builtin) {
        out.insert(0, builtin);
    }
    out
}

/// The path of a file relative to the root, with `/` between parts, if it is inside.
fn relative(root: &Path, path: &Path) -> Option<String> {
    let rest = path.strip_prefix(root).ok()?;
    let parts: Vec<String> =
        rest.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    Some(parts.join("/"))
}

/// How one file is preprocessed, and the fingerprint of that.
struct Setup {
    config: Config,
    fingerprint: Fingerprint,
}

struct Units {
    root: PathBuf,
    commands: BTreeMap<String, Setup>,
    flags: Option<Setup>,
    /// Sessions not in use, and how many exist.
    sessions: Mutex<(Vec<(Session, u32)>, usize)>,
    free: Condvar,
}

impl Units {
    fn setup(&self, path: &str) -> Option<&Setup> {
        if !crate::rules::has_extension(path, "c") {
            return None;
        }
        self.commands.get(path).or(self.flags.as_ref())
    }

    fn take(&self) -> (Session, u32) {
        let mut state = self.sessions.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if let Some(session) = state.0.pop() {
                return session;
            }
            if state.1 < SESSIONS {
                state.1 += 1;
                return (Session::new(), 0);
            }
            state = self.free.wait(state).unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }

    fn give_back(&self, session: Session, units: u32) {
        let session = if units >= UNITS_PER_SESSION { (Session::new(), 0) } else { (session, units) };
        let mut state = self.sessions.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        state.0.push(session);
        self.free.notify_one();
    }
}

impl Environment for Units {
    fn covers(&self, path: &str) -> bool {
        self.setup(path).is_some()
    }

    fn view(&self, path: &str, text: &str) -> Option<View> {
        let setup = self.setup(path)?;
        let main = self.root.join(path);
        let (mut session, units) = self.take();
        session.add_file(&main, text);
        let mut unit = session.preprocess(&setup.config, &main);
        let mut hasher = StableHasher::new("tx0 c unit view v1");
        hasher.write(&setup.fingerprint);
        hasher.write(&unit.content_fingerprint(&session));
        let mut stopped = false;
        for diagnostic in unit.diagnostics.iter().filter(|d| d.severity >= Severity::Error) {
            hasher.write(&diagnostic.message);
            stopped = true;
        }
        let data: Box<dyn std::any::Any + Send> = match unit.main {
            Some(file) if !stopped && includes(text) => {
                Box::new(UnitView::new(&session, &mut unit, file, text))
            }
            _ => Box::new(()),
        };
        self.give_back(session, units + 1);
        Some(View { fingerprint: hasher.finish(), data })
    }
}

/// Whether a file includes anything. A source file that does not is usually a piece of
/// another file, which includes it after the headers it needs, and preprocessed on its own
/// it would leave the macros of those headers unexpanded.
fn includes(text: &str) -> bool {
    text.lines().any(|line| {
        let rest = line.trim_start();
        rest.strip_prefix('#').is_some_and(|d| {
            let d = d.trim_start();
            d.starts_with("include") || d.starts_with("import")
        })
    })
}

/// The tokens of a unit that appear in its main file, as text, with where each stands in
/// the file. See the [module documentation](self).
#[derive(Debug)]
pub(crate) struct UnitView {
    text: String,
    /// The offset in `text` of each token.
    starts: Vec<u32>,
    /// Where each token stands in the file.
    origins: Vec<(u32, u32)>,
    /// Whether macro replacement put each token in place.
    expanded: Vec<bool>,
    /// The functions that declarations anywhere in the unit say do not return.
    pub(crate) noreturn: Vec<Vec<u8>>,
    /// Operators with side effects that macros put in place more than once.
    pub(crate) repeated: Vec<Repeated>,
}

impl UnitView {
    fn new(
        session: &Session,
        unit: &mut tx0_c_preprocess::Unit,
        main: tx0_c_preprocess::FileId,
        text: &str,
    ) -> Self {
        let in_main = |loc| session.locate(loc).is_some_and(|(file, _)| file == main);
        let tokens = std::mem::take(&mut unit.tokens);
        let noreturn = crate::lower::noreturn_names(tokens.iter().map(|t| session.spelling(t.sym)));
        // The tokens of the main file are its inclusion's range without the ranges of the
        // files it includes; only tokens at the edges need their expansion point looked up.
        let mut keep = vec![false; tokens.len()];
        let range = |i: &tx0_c_preprocess::Inclusion| {
            let end = (i.tokens.end as usize).min(tokens.len());
            (i.tokens.start as usize).min(end)..end
        };
        for inclusion in unit.map.inclusions().iter().filter(|i| i.file == main && i.from.is_none()) {
            keep[range(inclusion)].fill(true);
        }
        for inclusion in unit.map.inclusions().iter().filter(|i| i.from.is_some()) {
            keep[range(inclusion)].fill(false);
        }
        if !keep.iter().any(|k| *k) {
            for (k, token) in tokens.iter().enumerate() {
                keep[k] = in_main(unit.map.expansion_point(token.loc));
            }
        }
        unit.tokens = tokens.into_iter().zip(keep).filter(|(_, k)| *k).map(|(t, _)| t).collect();
        let rendered = unit.render(session);
        let bytes = text.as_bytes();
        let mut origins = Vec::with_capacity(unit.tokens.len());
        let mut expanded = Vec::with_capacity(unit.tokens.len());
        let mut effects: Vec<(u32, usize)> = Vec::new();
        for (i, token) in unit.tokens.iter().enumerate() {
            let spelling = unit.spelling(session, i);
            // Only a token of an argument: a macro defined in the file puts the tokens of
            // its body in place at every use.
            let argument = unit.map.step(token.loc).is_some_and(|step| step.argument);
            if spelling.file == Some(main) && argument && side_effect(session.spelling(token.sym)) {
                effects.push((spelling.range.start, i));
            }
            let origin = if spelling.file == Some(main) {
                (spelling.range.start, spelling.range.end)
            } else {
                let point =
                    session.locate(unit.map.expansion_point(token.loc)).map_or(0, |(_, offset)| offset);
                let start = point as usize;
                let len = bytes.get(start..).map_or(0, |rest| {
                    rest.iter().take_while(|b| b.is_ascii_alphanumeric() || **b == b'_').count()
                });
                (point, point + u32::try_from(len).unwrap_or(0))
            };
            origins.push(origin);
            expanded.push(unit.map.step(token.loc).is_some());
        }
        // An operator with a side effect, written once in a macro's argument and put in
        // place more than once by the macro.
        effects.sort_unstable();
        let mut repeated: Vec<Repeated> = Vec::new();
        for group in effects.chunk_by(|a, b| a.0 == b.0) {
            if group.len() < 2 {
                continue;
            }
            let first = group[0].1;
            let macro_name = unit
                .map
                .chain(unit.tokens[first].loc)
                .last()
                .map(|step| String::from_utf8_lossy(session.spelling(step.macro_name)).into_owned())
                .unwrap_or_default();
            repeated.push(Repeated {
                origin: origins[first],
                tokens: group.iter().map(|g| g.1).collect(),
                macro_name,
            });
        }
        Self {
            text: String::from_utf8_lossy(&rendered.text).into_owned(),
            starts: rendered.starts,
            origins,
            expanded,
            noreturn,
            repeated,
        }
    }
}

/// Whether a token is an operator that changes what it applies to.
fn side_effect(spelling: &[u8]) -> bool {
    matches!(
        spelling,
        b"++"
            | b"--"
            | b"="
            | b"+="
            | b"-="
            | b"*="
            | b"/="
            | b"%="
            | b"&="
            | b"|="
            | b"^="
            | b"<<="
            | b">>="
    )
}

/// An operator with a side effect that a macro puts in place more than once.
#[derive(Debug)]
pub(crate) struct Repeated {
    /// Where the operator is written in the file.
    pub(crate) origin: (u32, u32),
    /// The tokens of the expanded text that are its copies.
    pub(crate) tokens: Vec<usize>,
    /// The outermost macro whose argument it is.
    pub(crate) macro_name: String,
}

/// The tree parsed from the expanded text of a file.
#[derive(Debug)]
pub(crate) struct ExpandedTree {
    pub(crate) tree: SyntaxTree,
}

/// The expanded tree of a file and the map back to the file. See the
/// [module documentation](self).
#[derive(Debug)]
pub(crate) struct Expanded<'a> {
    parsed: Rc<ExpandedTree>,
    pub(crate) view: &'a UnitView,
}

/// The expanded tree of the file a rule is checking, parsed once for all rules that ask,
/// or `None` if the file has no translation-unit view.
pub(crate) fn expanded<'a>(cx: &Context<'a>) -> Option<Expanded<'a>> {
    let view = cx.view()?.downcast_ref::<UnitView>()?;
    let parsed = cx.shared(|_| ExpandedTree { tree: tx0_c::parse(view.text.as_bytes()) });
    Some(Expanded { parsed, view })
}

impl<'a> Expanded<'a> {
    pub(crate) fn tree(&self) -> &SyntaxTree {
        &self.parsed.tree
    }

    /// The token indexes of the expanded text that a byte range covers.
    fn tokens(&self, start: u32, end: u32) -> std::ops::Range<usize> {
        let first = self.view.starts.partition_point(|&s| s < start);
        let last = self.view.starts.partition_point(|&s| s < end);
        first..last.max(first)
    }

    /// Where a node of the expanded tree stands in the file: the range from the first to
    /// the last place its tokens stand at, and whether macro replacement put any of them in
    /// place.
    pub(crate) fn origin(&self, node: SyntaxNode<'_>) -> Option<(u32, u32, bool)> {
        let range = node.text_range();
        self.origin_of(range.start, range.end)
    }

    /// Where a byte range of the expanded text stands in the file, as [`Expanded::origin`].
    pub(crate) fn origin_of(&self, start: u32, end: u32) -> Option<(u32, u32, bool)> {
        let tokens = self.tokens(start, end);
        let origins = self.view.origins.get(tokens.clone())?;
        let start = origins.iter().map(|o| o.0).min()?;
        let end = origins.iter().map(|o| o.1).max()?;
        let expanded = self.view.expanded[tokens].iter().any(|e| *e);
        Some((start, end, expanded))
    }

    /// The offset in the expanded text of a token.
    pub(crate) fn token_start(&self, index: usize) -> Option<u32> {
        self.view.starts.get(index).copied()
    }

    /// Starts a finding at the place in the file of a byte range of the expanded text.
    pub(crate) fn report_range<'c>(
        &self,
        cx: &'c mut Context<'a>,
        start: u32,
        end: u32,
        message: impl Into<String>,
    ) -> Option<Report<'c, 'a>> {
        let (start, end, _) = self.origin_of(start, end)?;
        let around = covering(cx.tree().root(), start, end)?;
        let symbol = crate::symbol(around);
        Some(cx.report_span(tx0_diagnostics::Span::new(start, end), symbol, message))
    }

    /// The node of the file's tree around the place in the file of a node of the
    /// expanded tree.
    pub(crate) fn file_node<'t>(&self, file: &'t SyntaxTree, node: SyntaxNode<'_>) -> Option<SyntaxNode<'t>> {
        let (start, end, _) = self.origin(node)?;
        covering(file.root(), start, end)
    }
}

/// The smallest node that contains a byte range.
pub(crate) fn covering(root: SyntaxNode<'_>, start: u32, end: u32) -> Option<SyntaxNode<'_>> {
    let mut node = root;
    if !(node.text_range().start <= start && end <= node.text_range().end) {
        return None;
    }
    while let Some(child) =
        node.children().find(|c| c.text_range().start <= start && end <= c.text_range().end)
    {
        node = child;
    }
    Some(node)
}

/// Whether a view holds a translation unit, rather than standing for a file whose
/// preprocessing stopped.
#[must_use]
pub fn is_unit(view: &View) -> bool {
    view.data.downcast_ref::<UnitView>().is_some()
}

/// The expanded text of a view that holds a translation unit.
#[must_use]
pub fn expanded_text(view: &View) -> Option<&str> {
    view.data.downcast_ref::<UnitView>().map(|u| u.text.as_str())
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use tx0_c_preprocess::builtin::BUILTIN_INCLUDE;

    use super::system_dirs;

    #[test]
    fn the_built_in_headers_stand_behind_an_installed_gcc() {
        let root = std::env::temp_dir().join(format!("tx0-gcc-dirs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for version in ["9", "12", "13", "13.2"] {
            std::fs::create_dir_all(root.join("usr/lib/gcc/x86_64-linux-gnu").join(version).join("include"))
                .expect("create");
        }
        std::fs::create_dir_all(root.join("usr/lib/gcc/x86_64-linux-gnu/14")).expect("create");
        let gcc = PathBuf::from("/usr/lib/gcc/x86_64-linux-gnu/15/include");
        let dirs = [gcc.clone(), PathBuf::from("/usr/local/include"), PathBuf::from("/usr/include")];
        let builtin = PathBuf::from(BUILTIN_INCLUDE);
        let newest = PathBuf::from("/usr/lib/gcc/x86_64-linux-gnu/13.2/include");
        assert_eq!(system_dirs(&dirs, &root), [newest, builtin.clone(), dirs[1].clone(), dirs[2].clone()]);
        std::fs::create_dir_all(root.join("usr/lib/gcc/x86_64-linux-gnu/15/include")).expect("create");
        assert_eq!(system_dirs(&dirs, &root), [gcc, builtin.clone(), dirs[1].clone(), dirs[2].clone()]);
        let without_gcc = root.join("none");
        assert_eq!(system_dirs(&dirs, &without_gcc), [builtin.clone(), dirs[1].clone(), dirs[2].clone()]);
        assert_eq!(system_dirs(&dirs[1..], &root), [builtin, dirs[1].clone(), dirs[2].clone()]);
        assert_eq!(system_dirs(&[], Path::new("/")).len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }
}
