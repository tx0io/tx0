//! `tx0 daemon`: a process per tree that keeps the tree's index current in memory, so that
//! checks, hooks and lookups by id need not look at every file of the tree first.
//!
//! The daemon reads the index once, refreshes it, and from then on follows change
//! notifications. It listens on a Unix socket next to the index. The `tx0` command asks it
//! first and does the work itself when no daemon answers, so the daemon is never needed:
//! it only makes answers faster on large trees.
//!
//! Each request is answered in a child process forked from the daemon. The child has the
//! index as it was in the daemon's memory, changes to the requesting command's directory,
//! runs the command as `tx0` would, and sends back its output and exit code. Requests
//! therefore run side by side without sharing anything, and whatever a request allocates
//! is gone when it ends, which keeps the daemon itself small.
//!
//! The daemon also maps the tree's tables of summaries and callers before it forks, and
//! keeps an overlay of what requests computed since; a child writes what it computed as
//! a delta before it answers, and the daemon applies deltas in request order (see the
//! `hot` module).
//!
//! Notifications of a change are queued by the system before the change returns to the
//! program that made it. Before each request the daemon takes every queued notification,
//! so a request sees every change made before it was sent.
//!
//! The daemon ends after a time without requests. A hook that finds no daemon starts one
//! for the next hook, unless `CI` is set; with `TX0_DAEMON=1` every command it answers does,
//! with `TX0_DAEMON=ask` none does, and with `TX0_DAEMON=0` none even asks one.
//!
//! The daemon builds the rules once before it serves, so a request, which runs in a copy of
//! the daemon's memory, starts with them.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tx0_index::Index;

/// The index of a tree as a daemon keeps it, given to the request it answers.
#[derive(Debug)]
pub(crate) struct Warm {
    pub(crate) root: PathBuf,
    pub(crate) index: Index,
}

static WARM: Mutex<Option<Arc<Warm>>> = Mutex::new(None);

/// The current index of `root`, when this process answers a request of a daemon of it.
pub(crate) fn warm(root: &Path) -> Option<Arc<Warm>> {
    WARM.lock().ok()?.as_ref().filter(|w| w.root == root).cloned()
}

/// The standard input of a hook that was read to ask a daemon that then did not answer,
/// for the hook to read instead.
static INPUT: Mutex<Option<String>> = Mutex::new(None);

/// The standard input that was read for a daemon that did not answer, once.
pub(crate) fn take_input() -> Option<String> {
    INPUT.lock().ok()?.take()
}

/// Whether a command that finds no daemon starts one: with `TX0_DAEMON=1` always, by
/// default for hooks, which run after every edit of an agent, unless in CI, where a run is
/// short and nothing should outlive it. Never where the daemon cannot serve (see
/// [`SERVES`]).
#[cfg_attr(not(unix), allow(dead_code))]
fn starts_daemon(mode: &str, command: &str) -> bool {
    if !SERVES {
        return false;
    }
    let ci = std::env::var("CI").is_ok_and(|v| !v.is_empty() && v != "false" && v != "0");
    mode == "1" || (command == "hook" && mode != "ask" && !ci)
}

/// Whether the daemon can serve on this system: it answers each request in a forked
/// process and waits with `poll`, which `tx0_sys::process` offers on Linux only. Elsewhere
/// a daemon would bind its socket and fail at the first wait.
#[cfg_attr(not(unix), allow(dead_code))]
const SERVES: bool = cfg!(target_os = "linux");

/// Unix socket paths are limited to about this many bytes.
const SOCKET_PATH_LIMIT: usize = 100;

/// Whether a daemon of the tree at `root` answers, for `tx0 doctor`.
#[cfg(unix)]
pub(crate) fn running(root: &Path, context: &crate::Context) -> bool {
    let state = crate::State::for_root(root, context);
    state.index.parent().is_some_and(|dir| std::os::unix::net::UnixStream::connect(socket(dir)).is_ok())
}

#[cfg(not(unix))]
pub(crate) fn running(_: &Path, _: &crate::Context) -> bool {
    false
}

/// The socket of the daemon of the tree whose state is in `dir`: next to the state, or,
/// where that path is too long for a socket, under a short name in the runtime directory.
#[cfg_attr(not(unix), allow(dead_code))]
fn socket(dir: &Path) -> PathBuf {
    // A daemon of another build would answer as that build, with its rules, even under the
    // same version: each build has its own socket.
    let sources = crate::BUILD.rsplit('+').next().unwrap_or_default();
    let path =
        dir.join(format!("daemon-{}-{}", env!("CARGO_PKG_VERSION"), &sources[..sources.len().min(16)]));
    if path.as_os_str().len() <= SOCKET_PATH_LIMIT {
        return path;
    }
    let name = tx0_fingerprint::Fingerprint::of("tx0 daemon socket", &path.to_string_lossy().into_owned());
    let name = format!("tx0-{}", &name.to_hex()[..20]);
    // The runtime directory and the temporary directory can be long too, or inherited from
    // another user; /tmp is not long, and a directory there that only this user may enter
    // keeps other users from its sockets.
    let usable = |base: &Path| base.join(&name).as_os_str().len() <= SOCKET_PATH_LIMIT && owned(base);
    if let Some(base) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|b| usable(b)) {
        return base.join(name);
    }
    let temp = std::env::temp_dir();
    if temp != Path::new("/tmp") && usable(&temp) {
        return temp.join(name);
    }
    private_tmp().map_or_else(|| Path::new("/tmp").join(&name), |dir| dir.join(&name))
}

/// The user this process runs as: the owner of `/proc/self` on Linux, else of the home
/// directory.
#[cfg(unix)]
fn own_uid() -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self")
        .or_else(|_| std::fs::metadata(std::env::var_os("HOME").unwrap_or_default()))
        .ok()
        .map(|m| m.uid())
}

/// Whether `dir` is a directory of this user, where its sockets can be made.
#[cfg(unix)]
fn owned(dir: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(dir).is_ok_and(|m| m.is_dir() && Some(m.uid()) == own_uid())
}

#[cfg(not(unix))]
fn owned(_: &Path) -> bool {
    true
}

/// `/tmp/tx0-<uid>`, created for this user alone, or `None` if it belongs to someone else or
/// cannot be made.
#[cfg(unix)]
fn private_tmp() -> Option<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    let uid = own_uid()?;
    let dir = PathBuf::from(format!("/tmp/tx0-{uid}"));
    let _ = std::fs::DirBuilder::new().mode(0o700).create(&dir);
    let meta = std::fs::symlink_metadata(&dir).ok()?;
    // No permission bits for the group or others: the low six bits are zero.
    (meta.is_dir() && meta.uid() == uid && meta.permissions().mode().trailing_zeros() >= 6).then_some(dir)
}

#[cfg(not(unix))]
fn private_tmp() -> Option<PathBuf> {
    None
}

/// Commands a daemon answers.
#[cfg_attr(not(unix), allow(dead_code))]
const SERVED: [&str; 6] = ["check", "hook", "fix", "suppress", "explain", "baseline"];

/// The options of any command that take a value, so that the value is not read as a path.
/// A test checks that every option the parsers take a value for is listed.
pub(crate) const WITH_VALUE: [&str; 28] = [
    "--baseline",
    "--block",
    "--branch",
    "--budget",
    "--client",
    "--color",
    "--coverage",
    "--depth",
    "--finding",
    "--format",
    "--idle",
    "--level",
    "--max-findings",
    "--output",
    "--pack",
    "--path",
    "--preset",
    "--profile",
    "--project",
    "--reason",
    "--root",
    "--since",
    "--skip",
    "--sort",
    "--tier",
    "--top",
    "--until",
    "--use",
];

#[cfg(unix)]
pub use unix::{client, serve};

/// Answers a command line through the daemon of its tree; never on this system.
#[cfg(not(unix))]
#[must_use]
pub fn client(_: &[String], _: &crate::Context) -> Option<u8> {
    None
}

/// Serves a tree; not on this system.
///
/// # Errors
///
/// Always.
#[cfg(not(unix))]
pub fn serve(_: &Path, _: std::time::Duration, _: bool, _: &crate::Context) -> Result<(), crate::Error> {
    Err(crate::Error::Invalid("the daemon is not supported on this system".into()))
}

#[cfg(unix)]
mod unix {
    use std::fs;
    use std::io::{self, IsTerminal, Read, Seek, Write};
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use tx0_index::Index;
    use tx0_json::{Value, Writer};
    use tx0_sys::process::{self, Forked};

    use super::{SERVED, WARM, WITH_VALUE, Warm, socket};
    use crate::hot::{self, Deltas};
    use crate::watched::Watched;
    use crate::{Context, Error, State, Target, error_text, exit_code, run, today};

    const REQUEST: &str = "tx0 request v1";

    /// Answers a command line through the daemon of its tree, if one runs. Returns the exit
    /// code when the daemon answered; its output is written to standard output and error.
    #[must_use]
    pub fn client(args: &[String], context: &Context) -> Option<u8> {
        let mode = std::env::var("TX0_DAEMON").unwrap_or_default();
        if mode == "0" {
            return None;
        }
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let command = *words.first()?;
        if !SERVED.contains(&command) {
            return None;
        }
        // The tree as `tx0` would find it; the daemon finds it again from the same words.
        let mut root = None;
        let mut first = None;
        // The words that are not options or their values: the files of a hook.
        let mut named = false;
        let mut rest = words[1..].iter();
        while let Some(word) = rest.next() {
            if *word == "--root" {
                root = rest.next().copied();
            } else if WITH_VALUE.contains(word) {
                rest.next();
            } else if !word.starts_with('-') {
                named = true;
                if first.is_none() && command != "explain" && command != "suppress" {
                    first = Some(*word);
                }
            }
        }
        let target = Target::find(&first.into_iter().collect::<Vec<_>>(), root).ok()?;
        let state = State::for_root(&target.root, context);
        let path = socket(state.index.parent()?);
        let Ok(stream) = UnixStream::connect(&path) else {
            if super::starts_daemon(&mode, command) {
                start(&target.root);
                // Said only in a terminal: the hook and tools read standard error.
                if command != "hook" && context.console.progress() {
                    eprintln!(
                        "tx0: starting a daemon for {} in the background, for the next runs",
                        target.root.display()
                    );
                }
            }
            return None;
        };
        // Standard input matters only to a hook given no files. The value of an option, as
        // `low` in `--block low`, is not a file.
        let input = if command == "hook" && !named {
            if io::stdin().is_terminal() {
                return None;
            }
            let mut text = String::new();
            // Past the limit the text is cut, which the reader takes as malformed.
            io::stdin().take(crate::agents::MAX_HOOK_INPUT + 1).read_to_string(&mut text).ok()?;
            Some(text)
        } else {
            None
        };
        let started = Instant::now();
        // The daemon's answer comes at once; until then, the terminal says what is awaited.
        // The hook stays silent but for its findings.
        let mode = (command != "hook").then(|| crate::progress::Mode::of(&context.console)).flatten();
        let waiting = crate::progress::Activity::start(mode, "waiting for the daemon");
        waiting.progress().set_phase(tx0_check::Phase::Other);
        let answer = ask(stream, args, input.as_deref());
        drop(waiting);
        let Ok((code, stdout, stderr)) = answer else {
            // The command runs alone, with the input it would have read.
            if let (Some(text), Ok(mut slot)) = (input, super::INPUT.lock()) {
                *slot = Some(text);
            }
            return None;
        };
        let _ = io::stdout().write_all(&stdout);
        let _ = io::stdout().flush();
        let _ = io::stderr().write_all(&stderr);
        if args.iter().any(|a| a == "--timings") {
            eprintln!("answered by the daemon: {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
        }
        Some(code)
    }

    /// Starts a daemon for `root` in the background, for the next command.
    fn start(root: &Path) {
        let Ok(program) = std::env::current_exe() else { return };
        let mut command = Command::new(program);
        command.args(["daemon", "--detach"]);
        // How long it waits for requests, for tests and for people who want it shorter.
        if let Ok(idle) = std::env::var("TX0_DAEMON_IDLE") {
            command.args(["--idle", &idle]);
        }
        let _ = command.arg(root).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }

    /// Sends a request and reads the answer: exit code, standard output and error.
    fn ask(
        mut stream: UnixStream,
        args: &[String],
        input: Option<&str>,
    ) -> io::Result<(u8, Vec<u8>, Vec<u8>)> {
        let cwd = std::env::current_dir()?;
        let mut w = Writer::new();
        w.begin_object().field("cwd", &cwd.to_string_lossy());
        w.key("args").begin_array();
        for arg in args {
            w.string(arg);
        }
        w.end_array();
        if let Some(input) = input {
            w.field("stdin", input);
        }
        w.end_object();
        stream.write_all(format!("{REQUEST}\n{}\n", w.finish()).as_bytes())?;
        stream.shutdown(std::net::Shutdown::Write)?;
        let mut reply = Vec::new();
        stream.read_to_end(&mut reply)?;
        let bad = || io::Error::other("malformed answer of the daemon");
        let end = reply.iter().position(|b| *b == b'\n').ok_or_else(bad)?;
        let head = std::str::from_utf8(&reply[..end]).map_err(|_| bad())?;
        let mut numbers = head.split(' ').map(str::parse::<usize>);
        let (Some(Ok(code)), Some(Ok(out)), Some(Ok(err))) = (numbers.next(), numbers.next(), numbers.next())
        else {
            return Err(bad());
        };
        let body = &reply[end + 1..];
        if body.len() != out + err {
            return Err(bad());
        }
        Ok((u8::try_from(code).map_err(|_| bad())?, body[..out].to_vec(), body[out..].to_vec()))
    }

    /// Serves the tree at `root` until no request came for `idle`.
    ///
    /// # Errors
    ///
    /// If another daemon serves the tree, the socket cannot be created, or the system offers
    /// no change notifications.
    pub fn serve(root: &Path, idle: Duration, detach: bool, context: &Context) -> Result<(), Error> {
        if !super::SERVES {
            return Err(Error::Invalid("the daemon is not supported on this system".into()));
        }
        let root = crate::canonical(root)?;
        let io_error = |e| Error::Io(root.clone(), e);
        let state = State::for_root(&root, context);
        let path = socket(state.index.parent().unwrap_or(&root));
        if UnixStream::connect(&path).is_ok() {
            return Err(Error::Invalid(format!("a daemon already serves {}", root.display())));
        }
        if detach {
            let _ = process::new_session();
        }
        // Started by hand in a terminal, it says what it does; started for a command, it is
        // silent.
        let say = !detach && context.console.progress();
        if say {
            eprintln!("tx0 daemon: reading the index of {}", root.display());
        }
        let mut index = state.load();
        index.refresh_with(&root, &state.probe, crate::check::index_options()).map_err(io_error)?;
        let mut watched = Watched::start(&root).map_err(io_error)?;
        let notifications = watched.watcher.descriptor();
        // What the refresh needed for a moment is not needed while the daemon waits.
        process::trim_memory();
        let _ = crate::check::shared_checker();

        let _ = fs::remove_file(&path);
        let listener = UnixListener::bind(&path).map_err(|e| Error::Io(path.clone(), e))?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
            .map_err(|e| Error::Io(path.clone(), e))?;
        // One copy of the index: a forked child sees the parent's memory as it was, so the
        // parent can change it in place afterwards.
        if say {
            eprintln!(
                "tx0 daemon: serving {} files; ends after {} s without requests",
                index.entries().len(),
                idle.as_secs()
            );
        }
        let mut warm = Arc::new(Warm { root: root.clone(), index });
        // The summaries and callers of the tree, mapped once and seen by every child.
        let state_dir = state.index.parent().unwrap_or(&root).to_owned();
        let mut deltas = Deltas::new(&state_dir);
        let mut last = Instant::now();
        loop {
            deltas.ended(&process::reap_each());
            let running = deltas.running();
            let left = idle.saturating_sub(last.elapsed());
            if left.is_zero() && running == 0 {
                break;
            }
            // While children run, wake up now and then to collect them. With as many as may
            // run at once, new requests wait in the socket's queue until one has ended.
            let wait = if running > 0 { left.min(Duration::from_secs(1)) } else { left };
            let ready = if running >= MAX_REQUESTS {
                let notified = process::wait_readable(&[notifications], Some(wait)).map_err(io_error)?;
                vec![false, notified[0]]
            } else {
                process::wait_readable(&[listener.as_raw_fd(), notifications], Some(wait))
                    .map_err(io_error)?
            };
            if ready[0] || ready[1] {
                // Every change made before a request was queued before the request arrived.
                if let Some(held) = Arc::get_mut(&mut warm) {
                    drain(&mut watched, &mut held.index, &state.probe).map_err(io_error)?;
                } else {
                    let mut index = warm.index.clone();
                    drain(&mut watched, &mut index, &state.probe).map_err(io_error)?;
                    warm = Arc::new(Warm { root: root.clone(), index });
                }
            }
            if !ready[0] {
                continue;
            }
            let Ok((stream, _)) = listener.accept() else { continue };
            last = Instant::now();
            // Every delta of a request that has answered is applied before the fork.
            let view = deltas.view();
            let (n, dir, name) = deltas.start();
            match process::fork() {
                Ok(Forked::Child) => {
                    drop(listener);
                    if let Ok(mut slot) = WARM.lock() {
                        *slot = Some(Arc::clone(&warm));
                    }
                    hot::begin_request(view, dir, name);
                    let code = i32::from(answer(stream, context).is_err());
                    process::exit_now(code);
                }
                Ok(Forked::Parent(pid)) => deltas.forked(n, pid),
                Err(e) => {
                    deltas.not_forked(n);
                    return Err(io_error(e));
                }
            }
        }
        // The next daemon starts from what this one's requests computed.
        deltas.persist(&state_dir);
        let _ = fs::remove_file(&path);
        // The next command without a daemon starts from what the daemon saw.
        let _ = state.save(&warm.index);
        Ok(())
    }

    /// Applies every queued notification to the index.
    fn drain(watched: &mut Watched, index: &mut Index, probe: &Path) -> io::Result<()> {
        while process::wait_readable(&[watched.watcher.descriptor()], Some(Duration::ZERO))?[0] {
            let events = watched.watcher.wait()?;
            watched.apply(index, probe, events)?;
        }
        Ok(())
    }

    /// Requests answered at once, each by a child process; later ones wait in the queue of
    /// the socket. Bounds the processes and memory a client that opens many connections
    /// can make the daemon hold.
    const MAX_REQUESTS: usize = 32;

    /// How long a child waits for the whole request, so that a connection that sends
    /// nothing does not hold one of the [`MAX_REQUESTS`] places for good.
    const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

    /// Answers one request, in the child process.
    fn answer(mut stream: UnixStream, context: &Context) -> io::Result<()> {
        stream.set_read_timeout(Some(REQUEST_TIMEOUT))?;
        let mut request = String::new();
        // A request is the hook's input and a few words around it.
        (&mut stream).take(crate::agents::MAX_HOOK_INPUT + 4096).read_to_string(&mut request)?;
        let bad = || io::Error::other("malformed request");
        let body = request.strip_prefix(REQUEST).and_then(|r| r.strip_prefix('\n')).ok_or_else(bad)?;
        let value = tx0_json::parse(body.trim_end()).map_err(|_| bad())?;
        let cwd = value.get("cwd").and_then(Value::as_str).ok_or_else(bad)?;
        let args: Vec<String> = value
            .get("args")
            .and_then(Value::as_array)
            .ok_or_else(bad)?
            .iter()
            .map(|a| a.as_str().map(str::to_owned))
            .collect::<Option<_>>()
            .ok_or_else(bad)?;
        std::env::set_current_dir(cwd)?;
        // Standard input and error of the command are files of this process, which the
        // answer carries back.
        let dir = std::env::temp_dir();
        let input = scratch(&dir, "in")?;
        if let Some(text) = value.get("stdin").and_then(Value::as_str) {
            (&input).write_all(text.as_bytes())?;
            (&input).rewind()?;
        }
        process::redirect(input.as_raw_fd(), 0)?;
        let errors = scratch(&dir, "err")?;
        process::redirect(errors.as_raw_fd(), 2)?;

        let mut context = Context { today: today(), ..context.clone() };
        // What the command shows while it works would only reach the client at its end.
        context.console.quiet = true;
        let mut out = Vec::new();
        let code = match run(&args, &context, &mut out) {
            Ok(()) => 0,
            Err(error) => {
                eprint!("{}", error_text(&error));
                exit_code(&error)
            }
        };
        let mut err = Vec::new();
        (&errors).rewind()?;
        (&errors).read_to_end(&mut err)?;
        // Before the answer, so the next request sees what this one computed.
        hot::finish_request();
        stream.write_all(format!("{code} {} {}\n", out.len(), err.len()).as_bytes())?;
        stream.write_all(&out)?;
        stream.write_all(&err)?;
        stream.flush()
    }

    /// A file that exists only as long as it is open.
    fn scratch(dir: &Path, name: &str) -> io::Result<fs::File> {
        let path: PathBuf = dir.join(format!("tx0-daemon-{}-{name}", std::process::id()));
        let file = fs::OpenOptions::new().read(true).write(true).create_new(true).open(&path)?;
        fs::remove_file(&path)?;
        Ok(file)
    }
}

#[cfg(test)]
mod value_options {
    use super::WITH_VALUE;

    /// Every option that a command line parser of this crate takes a value for.
    fn parsed_options() -> Vec<String> {
        let sources = [
            include_str!("lib.rs"),
            include_str!("report.rs"),
            include_str!("gate.rs"),
            include_str!("coverage.rs"),
            include_str!("quality.rs"),
            include_str!("remote/mod.rs"),
            include_str!("setup/mod.rs"),
            include_str!("setup/doctor.rs"),
        ];
        let mut options = Vec::new();
        for source in sources {
            for call in ["take_text(", "take_value(", "take_all("] {
                for (at, _) in source.match_indices(call) {
                    let rest = &source[at + call.len()..];
                    let Some(open) = rest.find('"') else { continue };
                    if rest[..open].contains(')') {
                        continue;
                    }
                    let name = &rest[open + 1..];
                    let Some(close) = name.find('"') else { continue };
                    let name = &name[..close];
                    if name.starts_with("--") && !options.iter().any(|o| o == name) {
                        options.push(name.to_owned());
                    }
                }
            }
        }
        options
    }

    #[test]
    fn every_option_with_a_value_is_known_to_the_client() {
        let options = parsed_options();
        assert!(options.iter().any(|o| o == "--budget"), "{options:?}");
        for option in &options {
            assert!(WITH_VALUE.contains(&option.as_str()), "{option} takes a value but is not in WITH_VALUE");
        }
    }
}
