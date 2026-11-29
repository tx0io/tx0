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
//! gives the system include directories. tx0 needs neither a compiler nor a C library
//! installed. Headers are searched in this order:
//!
//! 1. The directories of the file's flags.
//! 2. The headers of the machine: an installed GCC's own directory, the profile's version
//!    or else the newest installed, for headers such as the intrinsics; then the
//!    profile's directories of the C library, those that exist.
//! 3. The compiler's own headers, such as `stddef.h` and `limits.h`, which come with tx0
//!    ([`tx0_c_preprocess::builtin`]). They stand where GCC's directory stands, before the
//!    C library, whose headers include them.
//! 4. Only where the machine has no C library headers at all, as in a slim container, on
//!    macOS without the SDK where the profile looks or on Windows: the headers of musl,
//!    which also come with tx0, after everything else. The notes of the check say so.
//!
//! Without either file there is no environment, and every file is read as written only.
//! Headers are never viewed as units.
//!
//! # C++
//!
//! The same machinery views the C++ sources of a tree for the C++ pack, through
//! [`cpp_environment`]: `.cc`, `.cpp`, `.cxx` and `.c++` files, preprocessed as C++ (see
//! [`tx0_c_preprocess::Config::is_cplusplus`]). The flags of `compile_flags.txt` count as
//! those of a C++ compiler. The C++ standard library of the machine comes first: the
//! newest libstdc++ under `/usr/include/c++`, or else libc++ in `/usr/include/c++/v1`.
//! Where the machine has neither, the libc++ headers that come with tx0 are searched,
//! and with them musl's, for which they are configured, in place of the machine's C library.
//! The pack parses the expanded text with its own parser; this module gives it the text and
//! the map back to the file ([`UnitView`]).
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
//! Of the headers, the view needs only their macros and what they declare not to return:
//! their directives are carried out, their text is not expanded and their tokens are not
//! kept ([`tx0_c_preprocess::Config::main_tokens_only`]), which spares expanding and
//! copying the tens of thousands of tokens of a C++ standard library for each unit. The
//! check threads share four preprocessing sessions, each with its cache of headers, so a
//! header is read once per session and replayed for later units that include it with the
//! same macros defined. A session starts over after 256 units, which bounds the memory
//! it holds. Making the view costs preprocessing even when
//! the cache of analyses holds the file, since the fingerprint needs to know what the unit
//! read; parsing the expanded text and running rules on it happen only on a miss.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use tx0_c_preprocess::builtin::{BUILTIN_INCLUDE, BUNDLES, LIBCXX_INCLUDE, MUSL_INCLUDE};
use tx0_c_preprocess::{Config, Profile, Session, Severity, read_compile_commands};
use tx0_fingerprint::{Domain, Fingerprint, StableHasher};
use tx0_rule::{Context, Environment, Report, View};
use tx0_syntax::{SyntaxNode, SyntaxTree};

/// The fingerprint domains of a unit's compile command and of a preprocessed view.
static COMMAND: Domain = Domain::new("tx0 c unit command v1");
static VIEW: Domain = Domain::new("tx0 c unit view v1");

/// Sessions kept for the check threads; a thread waits while all are in use.
const SESSIONS: usize = 4;

/// Units a session preprocesses before it starts over, which bounds the memory its files
/// and cache of headers hold.
const UNITS_PER_SESSION: u32 = 256;

/// Files named in the notes for reaching a budget of preprocessing; the rest are counted.
const EXCEEDED_NOTES: usize = 20;

/// The language of the units an environment views.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    C,
    Cpp,
}

impl Language {
    /// Whether a file is a source file of the language.
    fn covers(self, path: &str) -> bool {
        let Some(extension) = Path::new(path).extension().and_then(|e| e.to_str()) else { return false };
        match self {
            Self::C => extension.eq_ignore_ascii_case("c"),
            Self::Cpp => matches!(extension, "cc" | "cpp" | "cxx" | "c++"),
        }
    }
}

/// The environment of a tree, if it has `compile_commands.json` or `compile_flags.txt`.
#[must_use]
pub fn environment(root: &Path) -> Option<Box<dyn Environment>> {
    environment_on(root, Path::new("/"))
}

/// The environment of the C++ sources of a tree, as [`environment`] is for C.
#[must_use]
pub fn cpp_environment(root: &Path) -> Option<Box<dyn Environment>> {
    cpp_environment_on(root, Path::new("/"))
}

/// The environment of the C++ sources of a tree as on the machine at `machine`, as
/// [`environment_on`] is for C.
#[must_use]
pub fn cpp_environment_on(root: &Path, machine: &Path) -> Option<Box<dyn Environment>> {
    environment_for(root, machine, Language::Cpp)
}

/// The environment of a tree as on a machine whose file system starts at `machine`: which
/// compiler and C library headers there are is looked up there. With an empty directory,
/// the unit is preprocessed with the headers that come with tx0 only.
#[must_use]
pub fn environment_on(root: &Path, machine: &Path) -> Option<Box<dyn Environment>> {
    environment_for(root, machine, Language::C)
}

fn environment_for(root: &Path, machine: &Path, language: Language) -> Option<Box<dyn Environment>> {
    let mut profile = Profile::gcc();
    let (dirs, fallback) = system_dirs(&profile.system_dirs, machine, language);
    profile.system_dirs = dirs;
    let profile = Arc::new(profile);
    let profile_text = profile.to_text();
    let mut units = Units {
        root: root.to_owned(),
        commands: BTreeMap::new(),
        flags: None,
        sessions: Mutex::new((Vec::new(), 0)),
        free: Condvar::new(),
        fallback,
        bundled_views: AtomicUsize::new(0),
        language,
        viewed: AtomicUsize::new(0),
        stopped: AtomicUsize::new(0),
        exceeded: Mutex::new(BTreeSet::new()),
    };
    let domain = match language {
        Language::C => "c",
        Language::Cpp => "c++",
    };
    for place in ["compile_commands.json", "build/compile_commands.json"] {
        let Ok(text) = std::fs::read_to_string(root.join(place)) else { continue };
        let Ok(commands) = read_compile_commands(&text) else { continue };
        for command in commands {
            let Some(path) = relative(root, &command.path()) else { continue };
            if units.commands.contains_key(&path) || !language.covers(&path) {
                continue;
            }
            let mut hasher = COMMAND.hasher();
            hasher.write(&domain);
            hasher.write(&profile_text);
            hasher.write(&command.directory.to_string_lossy().into_owned());
            hasher.write(&command.arguments);
            let mut config = Config::from_command(Arc::clone(&profile), &command);
            config.main_tokens_only = true;
            units.commands.insert(path, Setup { config, fingerprint: hasher.finish() });
        }
        break;
    }
    if units.commands.is_empty() {
        let text = std::fs::read_to_string(root.join("compile_flags.txt")).ok()?;
        let mut args: Vec<String> =
            text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
        if language == Language::Cpp && !args.iter().any(|a| a.starts_with("-x")) {
            args.insert(0, "-xc++".to_owned());
        }
        let mut hasher = StableHasher::new("tx0 c unit flags v1");
        hasher.write(&domain);
        hasher.write(&profile_text);
        hasher.write(&args);
        let mut config = Config::from_args(profile, &args, root);
        config.main_tokens_only = true;
        units.flags = Some(Setup { config, fingerprint: hasher.finish() });
    }
    Some(Box::new(units))
}

/// The system directories in the order of the [module documentation](self), looked up on
/// the machine whose file system starts at `machine`, and whether bundled library headers
/// had to be added: musl's for C, libc++'s and musl's for C++. GCC's own directory, `/usr/lib/gcc/<machine>/<version>/include`,
/// is the profile's version if installed and else that of the newest version installed;
/// the compiler headers of tx0 follow it.
fn system_dirs(dirs: &[PathBuf], machine: &Path, language: Language) -> (Vec<PathBuf>, bool) {
    let on = |dir: &Path| machine.join(dir.strip_prefix("/").unwrap_or(dir));
    let builtin = PathBuf::from(BUILTIN_INCLUDE);
    let mut out = Vec::new();
    for dir in dirs {
        let parts: Vec<_> = dir.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        let gcc = matches!(parts.as_slice(), [_, usr, lib, gcc, _, _, include]
            if usr == "usr" && lib == "lib" && gcc == "gcc" && include == "include");
        if !gcc {
            if on(dir).is_dir() {
                out.push(dir.clone());
            }
            continue;
        }
        if on(dir).is_dir() {
            out.push(dir.clone());
        } else if let Some(versions) = dir.parent().and_then(Path::parent)
            && let Ok(entries) = std::fs::read_dir(on(versions))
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
    if language == Language::Cpp {
        let cpp = cpp_library_dirs(machine);
        if cpp.is_empty() {
            // The bundled libc++ is configured for musl, which therefore stands in for the
            // machine's C library.
            out.retain(|dir| dir.starts_with("<tx0>") || dir.starts_with("/usr/lib/gcc"));
            out.insert(0, PathBuf::from(LIBCXX_INCLUDE));
            out.push(PathBuf::from(MUSL_INCLUDE));
            return (out, true);
        }
        out.splice(0..0, cpp);
    }
    let library = out.iter().any(|dir| on(dir).join("stdlib.h").is_file());
    if !library {
        out.push(PathBuf::from(MUSL_INCLUDE));
    }
    (out, !library)
}

/// The directories of the machine's C++ standard library: the newest libstdc++ under
/// `/usr/include/c++` with its target directory and `backward`, or else libc++.
fn cpp_library_dirs(machine: &Path) -> Vec<PathBuf> {
    let base = Path::new("/usr/include/c++");
    let on = |dir: &Path| machine.join(dir.strip_prefix("/").unwrap_or(dir));
    let newest = std::fs::read_dir(on(base)).ok().and_then(|entries| {
        entries
            .filter_map(Result::ok)
            .filter(|e| e.path().join("vector").is_file())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let key: Vec<u32> = name.split('.').map(str::parse).collect::<Result<_, _>>().ok()?;
                Some((key, name))
            })
            .max()
    });
    if let Some((_, version)) = newest {
        let mut out = vec![base.join(&version)];
        let target = Path::new("/usr/include/x86_64-linux-gnu/c++").join(&version);
        if on(&target).is_dir() {
            out.push(target);
        }
        out.push(base.join(&version).join("backward"));
        return out;
    }
    let libcxx = base.join("v1");
    if on(&libcxx).join("vector").is_file() { vec![libcxx] } else { Vec::new() }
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
    /// Whether the machine has no C library headers, so that the bundled ones are searched.
    fallback: bool,
    /// Units preprocessed so far with the bundled C library headers.
    bundled_views: AtomicUsize,
    language: Language,
    /// Files viewed as translation units so far, and files whose preprocessing stopped.
    viewed: AtomicUsize,
    stopped: AtomicUsize,
    /// Files whose preprocessing reached a budget, with the budget.
    exceeded: Mutex<BTreeSet<(String, String)>>,
}

impl Units {
    fn setup(&self, path: &str) -> Option<&Setup> {
        if !self.language.covers(path) {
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

    fn notes(&self) -> Vec<String> {
        let language = match self.language {
            Language::C => "C",
            Language::Cpp => "C++",
        };
        let (viewed, stopped) = (self.viewed.load(Ordering::Relaxed), self.stopped.load(Ordering::Relaxed));
        let mut out = Vec::new();
        if viewed + stopped > 0 {
            out.push(format!(
                "{language}: {viewed} of {} files preprocessed as translation units; the others were read as written, for a header that was not found, an error or no #include",
                viewed + stopped
            ));
        }
        let exceeded = self.exceeded.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        for (path, budget) in exceeded.iter().take(EXCEEDED_NOTES) {
            out.push(format!("{language}: {path}: {budget}; the file was read as written"));
        }
        if exceeded.len() > EXCEEDED_NOTES {
            out.push(format!(
                "{language}: {} more files reached a budget of preprocessing and were read as written",
                exceeded.len() - EXCEEDED_NOTES
            ));
        }
        let units = self.bundled_views.load(Ordering::Relaxed);
        if units == 0 {
            return out;
        }
        let version = |dir: &str| {
            BUNDLES.iter().find(|b| b.dir == dir).map_or(String::new(), |b| format!(" {}", b.version))
        };
        let files = if units == 1 { "file was" } else { "files were" };
        let musl = version(MUSL_INCLUDE);
        out.push(match self.language {
            Language::C => format!(
                "C: this machine has no C library headers; {units} {files} preprocessed with the headers of musl{musl} that come with tx0"
            ),
            Language::Cpp => format!(
                "C++: this machine has no C++ standard library headers; {units} {files} preprocessed with the headers of libc++{} and musl{musl} that come with tx0",
                version(LIBCXX_INCLUDE)
            ),
        });
        out
    }

    fn view(&self, path: &str, text: &str) -> Option<View> {
        let setup = self.setup(path)?;
        let main = self.root.join(path);
        let mut lease = Lease { units: self, session: Some(self.take()) };
        let (session, units) = lease.session.as_mut().expect("a session");
        let units = *units;
        session.add_file(&main, text);
        let mut unit = session.preprocess(&setup.config, &main);
        if self.fallback {
            self.bundled_views.fetch_add(1, Ordering::Relaxed);
        }
        let mut hasher = VIEW.hasher();
        hasher.write(&setup.fingerprint);
        hasher.write(&unit.content_fingerprint(session));
        if let Some(budget) = unit.exceeded.take() {
            let mut exceeded = self.exceeded.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            exceeded.insert((path.to_owned(), budget));
        }
        let mut stopped = false;
        for diagnostic in unit.diagnostics.iter().filter(|d| d.severity >= Severity::Error) {
            hasher.write(&diagnostic.message);
            stopped = true;
        }
        let data: Box<dyn std::any::Any + Send> = match unit.main {
            Some(file) if !stopped && includes(text) => {
                self.viewed.fetch_add(1, Ordering::Relaxed);
                Box::new(UnitView::new(session, &mut unit, file, text))
            }
            _ => {
                self.stopped.fetch_add(1, Ordering::Relaxed);
                Box::new(())
            }
        };
        if let Some((session, _)) = lease.session.take() {
            self.give_back(session, units + 1);
        }
        Some(View { fingerprint: hasher.finish(), data })
    }
}

/// A session taken for one unit. One that is not given back, because preprocessing
/// panicked, is dropped and no longer counted, so that the other threads do not wait for
/// it forever.
struct Lease<'u> {
    units: &'u Units,
    session: Option<(Session, u32)>,
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        if self.session.take().is_some() {
            let mut state = self.units.sessions.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            state.1 -= 1;
            self.units.free.notify_one();
        }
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
pub struct UnitView {
    text: String,
    /// The offset in `text` of each token.
    starts: Vec<u32>,
    /// Where each token stands in the file.
    origins: Vec<(u32, u32)>,
    /// Whether macro replacement put each token in place.
    expanded: Vec<bool>,
    /// Whether each token is spelled in the file, as those of macro arguments are, rather
    /// than in a macro's body.
    in_file: Vec<bool>,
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
        let mut noreturn = crate::lower::noreturn_names(tokens.iter().map(|t| session.spelling(t.sym)));
        for name in &unit.noreturn {
            if !noreturn.contains(name) {
                noreturn.push(name.clone());
            }
        }
        noreturn.sort();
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
        let mut in_file = Vec::with_capacity(unit.tokens.len());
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
            in_file.push(spelling.file == Some(main));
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
            in_file,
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

    /// Where a node of the expanded tree stands in the file: the range from the first to
    /// the last place its tokens stand at, and whether macro replacement put any of them in
    /// place.
    pub(crate) fn origin(&self, node: SyntaxNode<'_>) -> Option<(u32, u32, bool)> {
        let range = node.text_range();
        self.origin_of(range.start, range.end)
    }

    /// Where a byte range of the expanded text stands in the file, as [`Expanded::origin`].
    pub(crate) fn origin_of(&self, start: u32, end: u32) -> Option<(u32, u32, bool)> {
        self.view.origin_of(start, end)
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
#[must_use]
pub fn covering(root: SyntaxNode<'_>, start: u32, end: u32) -> Option<SyntaxNode<'_>> {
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

impl UnitView {
    /// The view of a file a rule is checking, if it has one that holds a translation unit.
    #[must_use]
    pub fn of<'a>(cx: &Context<'a>) -> Option<&'a Self> {
        cx.view()?.downcast_ref::<Self>()
    }

    /// The expanded text, for the pack's parser.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The functions that declarations anywhere in the unit, headers included, say do not
    /// return.
    #[must_use]
    pub fn noreturn(&self) -> &[Vec<u8>] {
        &self.noreturn
    }

    /// Whether every token of a byte range of the expanded text is spelled in the file:
    /// written there, or in the arguments of a macro use, not in the body of a macro.
    #[must_use]
    pub fn written(&self, start: u32, end: u32) -> bool {
        let tokens = self.token_range(start, end);
        !tokens.is_empty() && self.in_file.get(tokens).is_some_and(|t| t.iter().all(|w| *w))
    }

    /// The token indexes of the expanded text that a byte range covers.
    fn token_range(&self, start: u32, end: u32) -> std::ops::Range<usize> {
        let first = self.starts.partition_point(|&s| s < start);
        let last = self.starts.partition_point(|&s| s < end);
        first..last.max(first)
    }

    /// Where a byte range of the expanded text stands in the file: the range from the first
    /// to the last place its tokens stand at, and whether macro replacement put any of them
    /// in place.
    #[must_use]
    pub fn origin_of(&self, start: u32, end: u32) -> Option<(u32, u32, bool)> {
        let tokens = self.token_range(start, end);
        let origins = self.origins.get(tokens.clone())?;
        let start = origins.iter().map(|o| o.0).min()?;
        let end = origins.iter().map(|o| o.1).max()?;
        let expanded = self.expanded[tokens].iter().any(|e| *e);
        Some((start, end, expanded))
    }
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
    use std::path::PathBuf;

    use tx0_c_preprocess::builtin::{BUILTIN_INCLUDE, MUSL_INCLUDE};

    use super::{Language, system_dirs};

    #[test]
    fn headers_of_the_machine_come_first_and_the_bundled_ones_fill_in() {
        let machine = std::env::temp_dir().join(format!("tx0-gcc-dirs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&machine);
        for version in ["9", "12", "13", "13.2"] {
            std::fs::create_dir_all(
                machine.join("usr/lib/gcc/x86_64-linux-gnu").join(version).join("include"),
            )
            .expect("create");
        }
        std::fs::create_dir_all(machine.join("usr/lib/gcc/x86_64-linux-gnu/14")).expect("create");
        std::fs::create_dir_all(machine.join("usr/include")).expect("create");
        let gcc = PathBuf::from("/usr/lib/gcc/x86_64-linux-gnu/15/include");
        let local = PathBuf::from("/usr/local/include");
        let usr = PathBuf::from("/usr/include");
        let dirs = [gcc.clone(), local.clone(), usr.clone()];
        let builtin = PathBuf::from(BUILTIN_INCLUDE);
        let musl = PathBuf::from(MUSL_INCLUDE);
        let newest = PathBuf::from("/usr/lib/gcc/x86_64-linux-gnu/13.2/include");

        // A GCC of another version and a directory of the C library without stdlib.h.
        let expected = vec![newest, builtin.clone(), usr.clone(), musl.clone()];
        assert_eq!(system_dirs(&dirs, &machine, Language::C), (expected, true));

        // The profile's GCC and a C library.
        std::fs::create_dir_all(machine.join("usr/lib/gcc/x86_64-linux-gnu/15/include")).expect("create");
        std::fs::write(machine.join("usr/include/stdlib.h"), "").expect("write");
        assert_eq!(
            system_dirs(&dirs, &machine, Language::C),
            (vec![gcc, builtin.clone(), usr.clone()], false)
        );

        // Nothing at all.
        let empty = machine.join("empty");
        std::fs::create_dir_all(&empty).expect("create");
        assert_eq!(system_dirs(&dirs, &empty, Language::C), (vec![builtin.clone(), musl], true));
        assert_eq!(system_dirs(&dirs[1..], &machine, Language::C), (vec![builtin, usr], false));
        let _ = std::fs::remove_dir_all(&machine);
    }
}
