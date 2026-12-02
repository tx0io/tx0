//! The `tx0` command.
//!
//! The command line is parsed by hand: there are few commands, and a parser of our own keeps
//! the binary small and its behaviour easy to read.

use std::fmt;
use std::fs;
use std::io::{self, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

mod agents;
mod atomic;
mod certainty;
mod changes;
mod check;
mod clients;
pub mod console;
mod coverage;
pub mod daemon;
mod explain;
mod fix;
mod gate;
// Only the daemon, which is built for Unix, starts and ends requests.
#[cfg_attr(not(unix), allow(dead_code))]
mod hot;
mod introduced;
mod jsonc;
mod last;
mod live;
pub mod lsp;
mod lz;
pub mod mcp;
mod newcode;
mod progress;
mod quality;
mod remote;
mod report;
mod reuse;
mod roots;
mod session;
mod setup;
mod suppress;
mod ui;
pub mod update;
mod watched;

use tx0_diagnostics::suppress::Date;
use tx0_fingerprint::Fingerprint;
use tx0_index::{Changes, Index, Tree};
use tx0_quality::within;

/// Identifies this build in cache keys: the version and a fingerprint of the sources, which
/// the build script computes.
pub(crate) const BUILD: &str = concat!(env!("CARGO_PKG_VERSION"), "+", env!("TX0_SOURCES"));

pub const USAGE: &str = "\
usage: tx0 <command> [options]

commands:
  check [PATH...]        check the tree and report what the rules find; PATHs limit the
                         check to some files and directories
    --format F           human (default), agent (compact, for coding agents), json (one
                         JSON object per finding and line, also called NDJSON) or sarif
    --changed            only findings that are new in the changes not yet committed
    --hints              also the security hints the hook runs for an agent's changes
    --since REV          only findings that are new since the git revision REV
    --new                only findings that are not in the baseline
    --baseline FILE      the baseline, instead of `baseline` in tx0.toml
    --delta              compare with the previous check: new, open and fixed findings
    --level L            only findings of level L and above: note, warning or error
    --tier T             use tier T instead of the one in tx0.toml
    --profile P          check with a profile, each running at least what the one before
                         runs: agent (no rules that follow values across files), none
                         (tx0.toml alone, the default), ci (tier recommended at every
                         depth) or audit (ci and every security rule)
    --use LIST           choose packs and depth over tx0.toml, such as
                         security:all,style:off,deep:off or
                         security/injection:all:deep,depth:project
    --max-findings N     show at most N findings; 50 for --format agent, all otherwise;
                         0 shows all
    --root DIR           the root of the tree; by default the nearest directory above
                         the first PATH with tx0.toml or .git
  fix [PATH...]         apply the safe fixes, which only rules of tier default have;
                         --tier, --profile and --use choose the rules as for check
    --unsafe             also apply fixes that may change behaviour, which includes
                         every fix of a rule outside tier default
    --finding ID         apply the fix of this finding only; may be repeated; an unsafe
                         fix needs --unsafe as well
    --dry-run            write nothing
    --diff               print the changes as a unified diff
  suppress ID --reason TEXT [--until YYYY-MM-DD]
                         write a suppression comment for a finding, in the syntax of its
                         file, and check that it suppresses only that finding
  metrics [PATH...]      lines, comments, complexity, nesting, length and parameters of
                         files and functions, with totals, and duplicated code
    --format F           human (default) or json
    --top N              list the N functions that rank highest (default 10)
    --sort S             rank by complexity (default), nesting, length or params
    --files              list every file (human format)
  gate [PATH]            evaluate the conditions of [gate] in tx0.toml on new code and on
                         the whole tree: findings, duplication, complexity, coverage
    --changed, --since REV
                         new code is what changed since REV, such as origin/main
    --coverage FILE      a coverage report; may be repeated
    --format F           human (default), agent or json
  coverage               line coverage from lcov, Cobertura or JaCoCo reports
    --coverage FILE      a report; may be repeated; by default [coverage] reports
    --changed, --since REV
                         also the coverage of the lines changed since REV
    --format F           human (default) or json
    --top N              list the N files with the most lines not run (default 10)
  explain RULE|ID        what a rule finds and how to configure and suppress it; for the id
                         of a finding, also the finding and its fix
  explain RULE FILE [ROOT]
                         say why RULE runs on FILE or not
  baseline [PATH] [--output FILE]
                         write the current findings to a baseline, by default the file
                         named in tx0.toml or tx0-baseline.txt
  hook [FILE...]         check files after an edit, for the hooks of coding agents; without
                         FILE, reads the hook's JSON on standard input; prints what the
                         agent introduced in its session on standard error and exits with 2;
                         checks as tx0 check does, with the profile of [hook] in
                         tx0.toml if it names one
    --before             note the files before an edit instead, for a hook that runs then;
                         never fails
    --shell              for hooks around shell commands: before one, note when it starts;
                         after it, check the files it changed (git lists them as changed and
                         they are newer than its start)
    --block C            the least certainty that blocks: high (default), medium or low;
                         less certain findings are hints
    --budget N           the tokens the report may take (default 1500)
  setup                  set tx0 up for the agents, CI, pre-commit tools and editors found
                         in the repository: shows a plan, then writes it
    --yes, --dry-run     apply without asking; print the changes and write nothing
    --user               also write files outside the repository, which apply to every
                         project; otherwise the plan lists them
    --client NAME        set up this coding agent instead of those found; may be repeated
    --undo               take back what setup wrote
  doctor                 check the setup: binary, configuration, tool server, hook, cache,
                         daemon
  init [PATH]            write a commented tx0.toml
  init --agents          tx0 setup --yes for the coding agents only; files outside the
                         repository are changed only with --user
    --client NAME        configure this client instead: claude, codex, cursor, gemini,
                         copilot, cline, windsurf, zed or aider; may be repeated
    --dry-run            show the changes as a diff and write nothing
    --user               also change files outside the repository
  rules [PATH] [--path FILE]
                         list the rules with their pack, depth, tier and level; with
                         --path, only those that run on FILE
    --all                with --path, also the rules that do not run on FILE, marked off
    --pack P             only the rules of P: a pack such as security/injection, a theme
                         such as security, or security/*
    --depth D            only the rules of depth D: fast, project or deep
    --preset NAME        only the rules a preset turns on: owasp-top-10 or cwe-top-25
  packs [PATH]           list the packs by theme with their rules by language, tier and
                         depth, the tier and depth tx0.toml chooses for each, and the presets
    --format F           human (default) or json
  status [PATH]          refresh the index of PATH and show what changed since the last run
  tree [PATH] [--depth N]
                         show the fingerprints of PATH and its directories
  diff A B               list the files that differ between two directories
  watch [PATH]           keep the findings of PATH current and show changes as they happen;
                         in a terminal, keys act on them (q quit, r recheck, c clear,
                         f fix safe, o open in $EDITOR, u switch to tx0 ui)
    --live               show all current findings on the whole screen
  ui [PATH...]           browse the findings in the terminal and act on them; they follow
                         the files as they change (`tx0 ui --help` lists the keys)
    --tier T, --profile P, --use LIST
                         as for check
  lsp [PATH]             run a language server that shows findings in the editor as you type
  mcp [PATH]             serve tools for coding agents over stdio (Model Context Protocol)
  cache [stats|prune] [--budget SIZE]
                         show the size of the cache, or shrink it to SIZE (such as 500M or
                         2G; by default TX0_CACHE_BUDGET, else 20G or half the free space of
                         the disk), keeping what was used; the state of each tree is kept
                         within a quarter of it
  cache export FILE      write the cached analyses to one file (- for standard output)
  cache import FILE      add the analyses of an exported file to the cache; it is checked
                         first, and a file of another tx0 version is refused
  daemon [PATH] [--idle DURATION]
                         keep the index of PATH in memory and answer check, hook, fix,
                         suppress and explain for it, until no request came for DURATION
                         (such as 30s or 10m; 10m by default); `tx0` asks a running daemon
                         and works alone otherwise. A hook starts one when none answers,
                         unless CI is set; TX0_DAEMON=1 lets every command start one,
                         TX0_DAEMON=ask none, and TX0_DAEMON=0 never asks one
  help                   show this text

options:
  --timings              print how long each step took, on standard error
  --no-cache             analyse every file again, without reading or storing analyses
  --color WHEN           auto (default), always or never; auto uses colors and a line of
                         progress in a terminal, and follows NO_COLOR and CLICOLOR_FORCE
  --quiet, -q            show no progress; outside a terminal, runs longer than a few
                         seconds print a plain line of progress now and then otherwise

environment: TX0_CACHE is the cache directory, TX0_CACHE_BUDGET its size (default 20G, or
half the free space of its disk if that is less).
TX0_NO_UPDATE_CHECK=1 stops the commands run in a terminal from looking for a newer
version once a day; so does update_check = false in tx0.toml.

exit codes: 0 success; 1 findings fail the gate; 2 usage or configuration error;
3 tx0 could not run. `tx0 hook` exits with 2 when it reports findings and 1 when it fails;
with a tx0.toml it cannot use it tells the agent so and exits with 0.
";

/// Where state is kept between runs.
#[derive(Clone, Debug)]
pub struct Context {
    pub cache: PathBuf,
    /// Analyse every file again, without reading or storing analyses.
    pub no_cache: bool,
    /// The size the cache is kept within, in bytes; the store's default if `None`.
    pub cache_budget: Option<u64>,
    pub timings: bool,
    /// The date suppressions are measured against.
    pub today: Date,
    /// What the terminal can show; the default is no terminal, and plain output.
    pub console: console::Console,
}

#[derive(Debug)]
pub enum Error {
    Usage(String),
    /// A request that cannot be carried out, such as an unknown finding id. Not a mistake
    /// on the command line, so the usage is not shown.
    Invalid(String),
    Io(PathBuf, io::Error),
    /// `tx0.toml` cannot be used; each line is one problem.
    Config(PathBuf, Vec<String>),
    /// The reported findings fail the gate; each entry is a failed condition. Not a failure
    /// of the command, but of the code.
    Gate(Vec<String>),
    /// Findings for an agent's hook, written to standard error.
    Feedback(String),
    /// A failure of `tx0 hook`, which hooks report differently from findings.
    Hook(Box<Error>),
}

impl Error {
    /// A failure to write the output of a command.
    #[must_use]
    pub fn output(error: io::Error) -> Self {
        Self::Io(PathBuf::from("<output>"), error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(message) | Self::Invalid(message) | Self::Feedback(message) => f.write_str(message),
            Self::Io(path, error) => write!(f, "{}: {error}", path.display()),
            Self::Config(path, problems) => {
                for problem in problems {
                    writeln!(f, "{}: {problem}", path.display())?;
                }
                Ok(())
            }
            Self::Gate(failed) => write!(f, "gate failed: {}", failed.join(", ")),
            Self::Hook(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

/// What the `tx0` command prints on standard error for an error.
#[must_use]
pub fn error_text(error: &Error) -> String {
    match error {
        // The report on standard output already says why.
        Error::Gate(_) => String::new(),
        Error::Config(..) | Error::Feedback(_) => error.to_string(),
        // One line and where the help is: the whole help would bury the line that matters.
        Error::Usage(_) => {
            format!("tx0: {error}\nsee `tx0 --help`, or `tx0 COMMAND --help` for one command\n")
        }
        Error::Invalid(_) | Error::Io(..) | Error::Hook(_) => format!("tx0: {error}\n"),
    }
}

/// The current date in UTC, the only place where the clock is read for suppressions.
#[must_use]
pub fn today() -> Date {
    let seconds =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    civil_date(i64::try_from(seconds / 86_400).unwrap_or(0))
}

/// The proleptic Gregorian date of a day counted from 1970-01-01.
fn civil_date(days: i64) -> Date {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    Date {
        year: u16::try_from(year).unwrap_or(u16::MAX),
        month: u8::try_from(month).unwrap_or(1),
        day: u8::try_from(day).unwrap_or(1),
    }
}

/// The exit code for an error, as documented in [`USAGE`].
#[must_use]
pub fn exit_code(error: &Error) -> u8 {
    match error {
        Error::Gate(_) | Error::Hook(_) => 1,
        Error::Usage(_) | Error::Invalid(_) | Error::Config(..) | Error::Feedback(_) => 2,
        Error::Io(..) => 3,
    }
}

/// Runs a command line (without the program name) and writes its output to `out`.
///
/// # Errors
///
/// On a malformed command line, on file system errors, and when findings fail the gate.
pub fn run(args: &[String], context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let mut args: Vec<&str> = args.iter().map(String::as_str).collect();
    let timings = take_flag(&mut args, "--timings") || context.timings;
    let no_cache = take_flag(&mut args, "--no-cache") || context.no_cache;
    let mut context = Context { no_cache, timings, ..context.clone() };
    if take_flag(&mut args, "--quiet") || take_flag(&mut args, "-q") {
        context.console.quiet = true;
    }
    if let Some(name) = take_text(&mut args, "--color")? {
        context.console.choice = console::ColorChoice::parse(name).ok_or_else(|| {
            Error::Usage(format!("unknown color choice `{name}`, expected auto, always or never"))
        })?;
    }
    let start = Instant::now();
    if let Some(label) = activity(&args, &context.console) {
        progress::begin(&context.console, label);
    }
    // Hooks keep to their budget of time; `tx0 cache` prunes when asked.
    if !context.no_cache
        && !matches!(args.first(), None | Some(&("hook" | "cache" | "help" | "--help" | "-h" | "--version")))
    {
        let budget = check::store_config(&context).budget;
        timed(&context, "prune trees", || roots::prune_now_and_then(&context.cache, budget));
    }
    let result = command(&args, &context, &mut progress::Output(out))
        .map_err(|error| with_option_hint(error, args.first().copied().unwrap_or("")));
    progress::end();
    if timings {
        eprintln!("total: {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
        if let Some(usage) = usage() {
            eprintln!("{usage}");
        }
    }
    result
}

const UNKNOWN_OPTION: &str = "unknown option ";

/// An unknown option, with the closest option the command takes, or with where its options
/// are listed when another command takes it: a suggestion of an option the command refuses
/// would send the user in a circle.
fn with_option_hint(error: Error, command: &str) -> Error {
    let Error::Usage(message) = &error else { return error };
    let Some(option) = message.strip_prefix(UNKNOWN_OPTION).map(|o| o.trim_matches('`')) else {
        return error;
    };
    let name = option.split('=').next().unwrap_or(option);
    let words = |text: String| -> Vec<String> {
        text.split_whitespace()
            .map(|word| word.trim_end_matches([',', ';', ')', '.']))
            .filter(|word| word.starts_with("--") && word.len() > 2)
            .map(str::to_owned)
            .collect()
    };
    let own = command_usage(command).map(words).unwrap_or_default();
    let hint = if own.iter().any(|o| o == name) {
        String::new()
    } else if let Some(close) = tx0_config::closest(name, own.iter().map(String::as_str)) {
        format!("; did you mean `{close}`?")
    } else if !own.is_empty() && words(format!("{USAGE}{REMOTE_USAGE}")).iter().any(|o| o == name) {
        format!("; `tx0 {command}` does not take it, see `tx0 {command} --help`")
    } else {
        String::new()
    };
    Error::Usage(format!("{message}{hint}"))
}

/// The processor time and peak memory of this process so far, where the system says.
fn usage() -> Option<String> {
    let (user, system) = tx0_sys::usage::process_time()?;
    let peak = tx0_sys::usage::peak_memory()?;
    Some(format!(
        "cpu: user {} ms, system {} ms, peak memory {} MB",
        user.as_millis(),
        system.as_millis(),
        peak >> 20
    ))
}

/// What a command shows progress as, for the commands that may take a while. Machine
/// formats show none when they are written to the terminal, nor the format for agents in
/// one, whose output is read as it is.
fn activity(args: &[&str], console: &console::Console) -> Option<&'static str> {
    let format = args.iter().position(|a| *a == "--format").and_then(|i| args.get(i + 1)).copied();
    if matches!(format, Some("json" | "sarif" | "agent")) && console.stdout_tty {
        return None;
    }
    Some(match args {
        ["check" | "baseline" | "gate" | "suppress", ..] => "checking",
        ["explain", _] => "looking it up",
        ["fix", ..] => "fixing",
        ["metrics", ..] => "measuring",
        ["coverage", ..] => "reading coverage",
        ["push", ..] => "pushing",
        ["status" | "tree", ..] => "scanning the tree",
        ["diff", ..] => "comparing",
        ["cache", "prune", ..] => "pruning the cache",
        ["cache", "export", ..] => "exporting the cache",
        ["cache", "import", ..] => "importing the cache",
        ["doctor", ..] => "looking at the setup",
        ["login", ..] => "logging in",
        ["logout", ..] => "logging out",
        ["whoami", ..] => "asking the server",
        _ => return None,
    })
}

fn command(args: &[&str], context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let context = context.clone();
    let write = |r: io::Result<()>| r.map_err(Error::output);
    match args {
        [] if setup::offer(out)? => Ok(()),
        [] | ["help" | "--help" | "-h"] => write(out.write_all(USAGE.as_bytes())),
        [name, rest @ ..] if wants_usage(name, rest) => command_help(name, out),
        ["setup", rest @ ..] => setup::run(rest, out),
        ["doctor", rest @ ..] => setup::doctor::run(rest, &context, out),
        ["--version"] => write(writeln!(out, "tx0 {}", env!("CARGO_PKG_VERSION"))),
        ["check", rest @ ..] => {
            let mut rest = rest.to_vec();
            let options = report::Options::parse(&mut rest)?;
            let push = if take_flag(&mut rest, "--push") {
                Some(remote::PushOptions::parse(&mut rest)?)
            } else {
                None
            };
            let root = take_text(&mut rest, "--root")?;
            let target = Target::find(&paths(&rest)?, root)?;
            check::run(&target, &options, push.as_ref(), &context, out)
        }
        [command @ ("login" | "logout" | "whoami" | "push"), rest @ ..] => {
            remote_command(command, rest, &context, out)
        }
        ["metrics", rest @ ..] => quality::metrics(rest, &context, out),
        ["coverage", rest @ ..] => coverage::run(rest, &context, out),
        ["gate", rest @ ..] => gate::run(rest, &context, out),
        ["fix", rest @ ..] => {
            let mut rest = rest.to_vec();
            let unsafe_too = take_flag(&mut rest, "--unsafe");
            let options = fix::Options {
                unsafe_too,
                dry_run: take_flag(&mut rest, "--dry-run"),
                diff: take_flag(&mut rest, "--diff"),
                ids: take_all(&mut rest, "--finding")?,
                named_safe_only: !unsafe_too,
                unsafe_flag: "--unsafe",
            };
            // Another tier, profile or packs choose which rules' fixes apply, as for check.
            let choice = check::Choice::parse(&mut rest)?;
            let root = take_text(&mut rest, "--root")?;
            fix::run(&Target::find(&paths(&rest)?, root)?, &options, &choice, &context, out)
        }
        ["suppress", rest @ ..] => suppress_command(rest, &context, out),
        ["explain", rest @ ..] => {
            let mut rest = rest.to_vec();
            let root = take_text(&mut rest, "--root")?;
            match paths(&rest)?.as_slice() {
                [subject] => {
                    let target = Target::find(&[], root)?;
                    write(out.write_all(explain::card(&target, subject, &context)?.as_bytes()))
                }
                [rule, path, rest @ ..] => {
                    let text = check::why(&canonical(&one_path(rest)?)?, rule, path)?;
                    write(out.write_all(text.as_bytes()))
                }
                [] => Err(Error::Usage("explain needs a rule or the id of a finding".into())),
            }
        }
        ["baseline", rest @ ..] => {
            let mut rest = rest.to_vec();
            let output = take_text(&mut rest, "--output")?;
            check::baseline(&Target::find(&paths(&rest)?, None)?, output, &context, out)
        }
        ["hook", rest @ ..] => hook_command(rest, &context, out).map_err(|e| match e {
            Error::Feedback(_) => e,
            other => Error::Hook(Box::new(other)),
        }),
        ["rules", rest @ ..] => rules_command(rest, out),
        ["packs", rest @ ..] => packs_command(rest, out),
        ["init", rest @ ..] => {
            let mut rest = rest.to_vec();
            if take_flag(&mut rest, "--agents") {
                let clients = take_all(&mut rest, "--client")?;
                let (dry_run, user) = (take_flag(&mut rest, "--dry-run"), take_flag(&mut rest, "--user"));
                setup::agents(&Target::find(&paths(&rest)?, None)?.root, &clients, dry_run, user, out)
            } else {
                init(&canonical(&one_path(&rest)?)?, out)
            }
        }
        ["status", rest @ ..] => status(&one_path(rest)?, &context, out),
        ["tree", rest @ ..] => {
            let mut rest = rest.to_vec();
            let depth = take_value(&mut rest, "--depth")?.unwrap_or(1);
            tree(&one_path(&rest)?, depth, &context, out)
        }
        ["diff", a, b] => diff(Path::new(a), Path::new(b), &context, out),
        ["ui", rest @ ..] if rest.iter().any(|a| matches!(*a, "--help" | "-h")) => {
            write(out.write_all(ui::HELP.as_bytes()))
        }
        ["ui", rest @ ..] => ui_command(rest, &context),
        ["watch", rest @ ..] => watch_command(rest, &context, out),
        ["lsp", rest @ ..] => {
            lsp::serve(&canonical(&one_path(rest)?)?, &context, BufReader::new(io::stdin()), out)
        }
        ["mcp", rest @ ..] => mcp::serve(&mcp_root(rest)?, &context, io::stdin().lock(), out),
        ["cache", rest @ ..] => cache(rest, &context, out),
        ["daemon", rest @ ..] => daemon_command(rest, &context),
        [command, ..] => Err(Error::Usage(format!("unknown command or arguments: {command}"))),
    }
}

/// The usage of the commands that talk to a tx0 server, which the general usage leaves out.
const REMOTE_USAGE: &str = "
  login [URL] [--no-browser]
                         log in to a tx0 server with the device login of RFC 8628
  logout [URL]           revoke the stored token on the server and forget it
  whoami [URL]           show who the stored token belongs to
  push [PATH]            send the findings of the tree to a tx0 server
    --project NAME, --branch NAME
                         where to file them on the server
    --dry-run            show what would be sent and send nothing
    --root DIR           the root of the tree
";

/// Whether `tx0 NAME REST` asks for the usage of a command that has no help of its own.
fn wants_usage(name: &str, rest: &[&str]) -> bool {
    !matches!(name, "setup" | "doctor" | "ui") && rest.iter().any(|a| matches!(*a, "--help" | "-h"))
}

/// `tx0 NAME --help`.
fn command_help(name: &str, out: &mut dyn Write) -> Result<(), Error> {
    let text = command_usage(name).ok_or_else(|| Error::Usage(format!("unknown command: {name}")))?;
    out.write_all(text.as_bytes()).map_err(Error::output)
}

/// What `tx0 COMMAND --help` prints: the entries of [`USAGE`] (or [`REMOTE_USAGE`]) for the
/// command with their options, and the options every command takes. `None` for a name that
/// is not a command.
fn command_usage(name: &str) -> Option<String> {
    let commands = USAGE.split_once("commands:\n")?.1.split_once("\noptions:")?.0;
    let mut entries = String::new();
    for text in [commands, REMOTE_USAGE] {
        let mut inside = false;
        for line in text.lines() {
            // An entry starts with its name after two spaces; deeper lines continue it.
            if let Some(entry) = line.strip_prefix("  ").filter(|l| !l.starts_with(' ')) {
                inside = entry.split(' ').next() == Some(name);
            }
            if inside {
                entries.push_str(line);
                entries.push('\n');
            }
        }
    }
    if entries.is_empty() {
        return None;
    }
    let options = USAGE.split_once("\noptions:\n")?.1.split_once("\n\n")?.0;
    Some(format!("usage: tx0 {name} [options]\n\n{entries}\noptions of every command:\n{options}\n"))
}

/// The commands that talk to a tx0 server.
fn remote_command(command: &str, rest: &[&str], context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let mut rest = rest.to_vec();
    match command {
        "login" => {
            let browser = !take_flag(&mut rest, "--no-browser");
            remote::login(one_arg(&rest)?, browser, out)
        }
        "logout" => remote::logout(one_arg(&rest)?, out),
        "whoami" => remote::whoami(one_arg(&rest)?, out),
        _ => {
            let options = remote::PushOptions::parse(&mut rest)?;
            let root = take_text(&mut rest, "--root")?;
            let target = Target::find(&[], root.or(one_arg(&rest)?))?;
            remote::push(&target, &options, context, out)
        }
    }
}

/// `tx0 suppress ID --reason TEXT [--until DATE] [--root DIR]`.
fn suppress_command(rest: &[&str], context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let mut rest = rest.to_vec();
    let reason = take_text(&mut rest, "--reason")?
        .ok_or_else(|| Error::Usage("suppress needs --reason with the reason for it".into()))?;
    let until = take_text(&mut rest, "--until")?;
    let root = take_text(&mut rest, "--root")?;
    let ids = paths(&rest)?;
    let [id] = ids.as_slice() else {
        return Err(Error::Usage("suppress needs the id of one finding".into()));
    };
    let target = Target::find(&[], root)?;
    suppress::run(&target, id, reason, until, context, out)
}

/// `tx0 watch [--live]`: the views with keys in a terminal, else the log of index changes.
fn watch_command(rest: &[&str], context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let mut rest = rest.to_vec();
    let live = take_flag(&mut rest, "--live");
    let path = one_path(&rest)?;
    if context.console.interactive() {
        live::run(&path, live, context)
    } else {
        watch(&path, context, out, None)
    }
}

/// `tx0 rules` with its options.
fn rules_command(rest: &[&str], out: &mut dyn Write) -> Result<(), Error> {
    let mut rest = rest.to_vec();
    let path = take_text(&mut rest, "--path")?;
    let all = take_flag(&mut rest, "--all");
    let filter = check::RuleFilter::parse(&mut rest)?;
    let choice = check::Choice::parse(&mut rest)?;
    let root = canonical(&one_path(&rest)?)?;
    let listing = check::rules_listing(&root, path, all, &filter, &choice, false)?;
    out.write_all(listing.as_bytes()).map_err(|e| Error::Io(PathBuf::from("<output>"), e))
}

/// `tx0 packs` with its options.
fn packs_command(rest: &[&str], out: &mut dyn Write) -> Result<(), Error> {
    let mut rest = rest.to_vec();
    let json = match take_text(&mut rest, "--format")? {
        None | Some("human") => false,
        Some("json") => true,
        Some(other) => return Err(Error::Usage(format!("unknown format `{other}`, expected human or json"))),
    };
    let choice = check::Choice::parse(&mut rest)?;
    let listing = check::packs_listing(&canonical(&one_path(&rest)?)?, &choice, json)?;
    out.write_all(listing.as_bytes()).map_err(|e| Error::Io(PathBuf::from("<output>"), e))
}

/// `tx0 hook [--before] [--shell] [--block C] [--budget N] [--root DIR] [FILE...]`.
fn hook_command(rest: &[&str], context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let mut rest = rest.to_vec();
    let mut options = agents::HookOptions {
        before: take_flag(&mut rest, "--before"),
        shell: take_flag(&mut rest, "--shell"),
        ..Default::default()
    };
    if let Some(block) = take_text(&mut rest, "--block")? {
        options.block = certainty::Certainty::parse(block).ok_or_else(|| {
            Error::Usage(format!("unknown certainty `{block}`, expected high, medium or low"))
        })?;
    }
    if let Some(budget) = take_value(&mut rest, "--budget")? {
        options.budget = budget;
    }
    let root = take_text(&mut rest, "--root")?;
    options.choice = check::Choice::parse(&mut rest)?.for_hook();
    let files = paths(&rest)?;
    agents::hook(&files, root, &options, context, io::stdin().lock(), out)
}

/// `tx0 ui` with its options.
fn ui_command(rest: &[&str], context: &Context) -> Result<(), Error> {
    let mut rest = rest.to_vec();
    let choice = check::Choice::parse(&mut rest)?;
    let root = take_text(&mut rest, "--root")?;
    let target = Target::find(&paths(&rest)?, root)?;
    ui::run(&target, &ui::Options { choice }, context)
}

/// `tx0 cache [stats|prune|export FILE|import FILE] [--budget SIZE]`.
fn cache(args: &[&str], context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let mut rest = args.to_vec();
    let budget = take_text(&mut rest, "--budget")?
        .map(|text| parse_size(text).ok_or_else(|| Error::Usage(format!("not a size: {text}"))))
        .transpose()?;
    match rest.as_slice() {
        [] | ["stats"] if budget.is_none() => {
            out.write_all(check::cache_stats(context).as_bytes()).map_err(Error::output)
        }
        ["prune"] => check::cache_prune(context, budget, out),
        ["export", file] if budget.is_none() => check::cache_export(context, file, out),
        ["import", file] if budget.is_none() => check::cache_import(context, file, out),
        _ => Err(Error::Usage(
            "cache takes stats, prune with an optional --budget, export FILE or import FILE".into(),
        )),
    }
}

/// A size in bytes, with an optional suffix K, M, G or T (powers of 1024).
#[must_use]
pub fn parse_size(text: &str) -> Option<u64> {
    let text = text.trim();
    let (digits, shift) = match text.char_indices().last()? {
        (i, 'k' | 'K') => (&text[..i], 10),
        (i, 'm' | 'M') => (&text[..i], 20),
        (i, 'g' | 'G') => (&text[..i], 30),
        (i, 't' | 'T') => (&text[..i], 40),
        _ => (text, 0),
    };
    digits.trim().parse::<u64>().ok()?.checked_mul(1 << shift)
}

pub(crate) fn take_flag(args: &mut Vec<&str>, flag: &str) -> bool {
    let before = args.len();
    args.retain(|a| *a != flag);
    args.len() != before
}

pub(crate) fn take_text<'a>(args: &mut Vec<&'a str>, name: &str) -> Result<Option<&'a str>, Error> {
    let Some(position) = args.iter().position(|a| *a == name) else {
        return Ok(None);
    };
    let value = *args.get(position + 1).ok_or_else(|| Error::Usage(format!("{name} needs a value")))?;
    args.drain(position..=position + 1);
    Ok(Some(value))
}

/// Every value of an option that may be given more than once.
pub(crate) fn take_all<'a>(args: &mut Vec<&'a str>, name: &str) -> Result<Vec<&'a str>, Error> {
    let mut values = Vec::new();
    while let Some(value) = take_text(args, name)? {
        values.push(value);
    }
    Ok(values)
}

pub(crate) fn take_value(args: &mut Vec<&str>, name: &str) -> Result<Option<usize>, Error> {
    let Some(position) = args.iter().position(|a| *a == name) else {
        return Ok(None);
    };
    let value = args.get(position + 1).ok_or_else(|| Error::Usage(format!("{name} needs a value")))?;
    let parsed = value.parse().map_err(|_| Error::Usage(format!("{name} needs a number, not {value}")))?;
    args.drain(position..=position + 1);
    Ok(Some(parsed))
}

/// `tx0 daemon [PATH] [--idle DURATION]`.
fn daemon_command(args: &[&str], context: &Context) -> Result<(), Error> {
    let mut rest = args.to_vec();
    let detach = take_flag(&mut rest, "--detach");
    let idle = take_text(&mut rest, "--idle")?.map_or(Ok(Duration::from_secs(600)), duration)?;
    let target = Target::find(&paths(&rest)?, None)?;
    daemon::serve(&target.root, idle, detach, context)
}

/// A duration such as `30s`, `10m` or `1h`; a bare number counts minutes.
fn duration(text: &str) -> Result<Duration, Error> {
    let (number, unit) = match text.char_indices().find(|(_, c)| !c.is_ascii_digit()) {
        Some((i, _)) => text.split_at(i),
        None => (text, "m"),
    };
    let seconds = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        _ => 0,
    };
    match number.parse::<u64>() {
        Ok(n) if seconds > 0 => Ok(Duration::from_secs(n * seconds)),
        _ => Err(Error::Usage(format!("`{text}` is not a duration such as 30s, 10m or 1h"))),
    }
}

/// The arguments that remain after the options were taken. Anything that looks like an
/// option is not a path: a mistyped option would otherwise be reported as a missing file. A
/// path that starts with `-` can be written as `./-name`.
fn paths<'a>(args: &[&'a str]) -> Result<Vec<&'a str>, Error> {
    if let Some(option) = args.iter().find(|a| a.starts_with('-')) {
        // `run` adds what the command does take.
        return Err(Error::Usage(format!("{UNKNOWN_OPTION}`{option}`")));
    }
    Ok(args.to_vec())
}

/// The root of `tx0 mcp`: the path given, else found from the current directory as for the
/// other commands, so that the tools use the same configuration as the CLI and the hook.
/// Clients do not promise a current directory, and some start servers in `/` or the home
/// directory, where a check would walk everything; those are refused.
fn mcp_root(args: &[&str]) -> Result<PathBuf, Error> {
    if !paths(args)?.is_empty() {
        return one_path(args);
    }
    let root = Target::find(&[], None)?.root;
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .and_then(|home| tx0_sys::path::canonicalize(Path::new(&home)).ok());
    if root.parent().is_none() || home.as_deref() == Some(root.as_path()) {
        return Err(Error::Invalid(format!(
            "{} is not a project; start `tx0 mcp /path/to/project`, or start it in the project",
            root.display()
        )));
    }
    Ok(root)
}

/// The one optional argument of a command, such as a URL.
fn one_arg<'a>(args: &[&'a str]) -> Result<Option<&'a str>, Error> {
    match paths(args)?.as_slice() {
        [] => Ok(None),
        [arg] => Ok(Some(arg)),
        _ => Err(Error::Usage("expected at most one argument".into())),
    }
}

/// The one optional path of a command.
fn one_path(args: &[&str]) -> Result<PathBuf, Error> {
    match paths(args)?.as_slice() {
        [] => Ok(PathBuf::from(".")),
        [path] => Ok(PathBuf::from(path)),
        _ => Err(Error::Usage("expected at most one path".into())),
    }
}

/// The tree a command works on, and the part of it the command is limited to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) root: PathBuf,
    /// Paths relative to the root, separated by `/`; empty for the whole tree.
    pub(crate) scope: Vec<String>,
}

impl Target {
    /// The root is `root` if given, else the nearest directory at or above the first path
    /// (or the current directory) that has a `tx0.toml` or `.git`, else that directory.
    pub(crate) fn find(paths: &[&str], root: Option<&str>) -> Result<Self, Error> {
        let paths: Vec<PathBuf> = paths.iter().map(|p| canonical(Path::new(p))).collect::<Result<_, _>>()?;
        let root = if let Some(root) = root {
            canonical(Path::new(root))?
        } else {
            let start = match paths.first() {
                Some(path) if path.is_dir() => path.clone(),
                Some(path) => path.parent().map_or_else(|| path.clone(), Path::to_owned),
                None => canonical(Path::new("."))?,
            };
            start
                .ancestors()
                .find(|dir| dir.join(check::CONFIG_FILE).is_file() || dir.join(".git").exists())
                .map_or(start.clone(), Path::to_owned)
        };
        let mut scope = Vec::new();
        for path in &paths {
            let relative = path.strip_prefix(&root).map_err(|_| {
                Error::Invalid(format!("{} is outside the root {}", path.display(), root.display()))
            })?;
            let Some(relative) = relative.to_str() else {
                return Err(Error::Invalid(format!("{} is not valid UTF-8", path.display())));
            };
            if relative.is_empty() {
                // The whole tree.
                return Ok(Self { root, scope: Vec::new() });
            }
            scope.push(relative.replace('\\', "/"));
        }
        scope.sort();
        scope.dedup();
        Ok(Self { root, scope })
    }
}

/// Whether `path` is one of the sorted `scope` or below one of them, as [`within`] for a
/// non-empty scope, in time logarithmic in the size of the scope: one binary search for the
/// path and for each of its directories.
pub(crate) fn within_sorted(scope: &[String], path: &str) -> bool {
    let found = |prefix: &str| scope.binary_search_by(|s| s.as_str().cmp(prefix)).is_ok();
    found(path) || path.match_indices('/').any(|(i, _)| found(&path[..i]))
}

/// After a message that took long to handle, and so likely freed much memory, gives free
/// memory back to the system, so that a waiting server stays small. Quick messages, such as
/// the edits of a typing user, skip it.
pub(crate) fn release_after(started: Instant) {
    if started.elapsed() >= std::time::Duration::from_millis(20) {
        tx0_sys::heap::release_free_memory();
    }
}

/// Times a step and reports it on standard error if asked to.
/// With the processor time, which a busy machine does not inflate as much as the elapsed time.
pub(crate) fn timed<T>(context: &Context, step: &str, f: impl FnOnce() -> T) -> T {
    let cpu = || tx0_sys::usage::process_time().map(|(user, system)| user + system);
    let before = if context.timings { cpu() } else { None };
    let start = Instant::now();
    let value = f();
    if context.timings {
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        match before.zip(cpu()) {
            Some((before, after)) => {
                eprintln!("{step}: {elapsed:.1} ms (cpu {} ms)", after.saturating_sub(before).as_millis());
            }
            None => eprintln!("{step}: {elapsed:.1} ms"),
        }
    }
    value
}

/// The state kept for one root: its index file and the probe that gives the scan clock.
///
/// The probe has to be on the same file system as the files. It lives next to the index when
/// the cache is on that file system; otherwise there is none, and the index takes the system
/// clock with a margin. Nothing is ever written into the tree. A cache directory that cannot
/// be written leaves the index in memory for one run.
pub(crate) struct State {
    pub(crate) index: PathBuf,
    /// The findings of the last check, for comparing with the next one.
    pub(crate) last: PathBuf,
    pub(crate) probe: PathBuf,
}

impl State {
    pub(crate) fn for_root(root: &Path, context: &Context) -> Self {
        let key = Fingerprint::of("tx0 cli root v1", &root.to_string_lossy().into_owned());
        let name = &key.to_hex()[..20];
        // Sandboxes of coding agents and read-only home directories in CI often allow
        // writing only the workspace and the temporary directory. The state is a cache, so
        // it moves there rather than failing the command.
        let primary = context.cache.join("roots").join(name);
        let dir = if writable(&primary, "clock").is_ok() {
            primary
        } else {
            let user = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default();
            let fallback = std::env::temp_dir().join(format!("tx0-{user}")).join("roots").join(name);
            if writable(&fallback, "clock").is_err() {
                // Nothing can be written: the index lives in memory for this run and takes
                // the system clock.
                return Self {
                    index: primary.join("index"),
                    last: primary.join("last"),
                    probe: PathBuf::new(),
                };
            }
            fallback
        };
        // Held for as long as this process runs, so the tree's state is not removed under it.
        roots::hold(&dir);
        let git = root.join(".git");
        let probe = if same_device(root, &dir) || !git.is_dir() || writable(&git, "tx0-clock").is_err() {
            dir.join("clock")
        } else {
            git.join("tx0-clock")
        };
        Self { index: dir.join("index"), last: dir.join("last"), probe }
    }

    pub(crate) fn load(&self) -> Index {
        fs::read(&self.index).ok().and_then(|bytes| Index::decode(&bytes).ok()).unwrap_or_default()
    }

    /// Writes the index through a file of its own, so processes saving at once do not take
    /// each other's files away.
    pub(crate) fn save(&self, index: &Index) -> Result<(), Error> {
        write_index(&self.index, &index.encode())
    }

    /// Writes the index on a thread of its own and returns the thread, so that a large
    /// index being written holds up nothing else.
    pub(crate) fn save_in_background(&self, index: &Index) -> std::thread::JoinHandle<Result<(), Error>> {
        let (path, bytes) = (self.index.clone(), index.encode());
        std::thread::spawn(move || write_index(&path, &bytes))
    }
}

/// Replaces the index file through a file of its own, so readers see the old or the new and
/// processes saving at once do not take each other's files away.
fn write_index(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    atomic::replace(path, bytes, false).map_err(|e| Error::Io(path.to_owned(), e))
}

/// Whether the file `name` can be written in `dir`, which is created if need be. The file
/// is opened to append, so neither its content nor its time changes.
fn writable(dir: &Path, name: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    fs::OpenOptions::new().create(true).append(true).open(dir.join(name)).map(drop)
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

pub(crate) fn canonical(path: &Path) -> Result<PathBuf, Error> {
    tx0_sys::path::canonicalize(path).map_err(|e| Error::Io(path.to_owned(), e))
}

pub(crate) fn refreshed(root: &Path, context: &Context) -> Result<(Index, Changes), Error> {
    refreshed_with(root, context, crate::check::index_options())
}

/// [`refreshed`] with the given options, such as leaving files to the check to hash.
pub(crate) fn refreshed_with(
    root: &Path,
    context: &Context,
    options: tx0_index::Options,
) -> Result<(Index, Changes), Error> {
    let progress = progress::current();
    if let Some(progress) = &progress {
        progress.set_phase(tx0_check::Phase::Scanning);
    }
    let state = State::for_root(root, context);
    let mut index = timed(context, "load index", || state.load());
    let counts = progress.as_deref().map(tx0_check::Progress::scan);
    let changes = timed(context, "refresh", || index.refresh_counted(root, &state.probe, options, counts))
        .map_err(|e| Error::Io(root.to_owned(), e))?;
    if !changes.is_empty() || changes.read > 0 {
        // The index is only a cache: the next run refreshes what it lacks.
        if let Err(error) = timed(context, "save index", || state.save(&index)) {
            eprintln!("tx0: warning: the index was not saved: {error}");
        }
    }
    Ok((index, changes))
}

fn status(path: &Path, context: &Context, out: &mut dyn Write) -> Result<(), Error> {
    let root = canonical(path)?;
    let (index, changes) = refreshed(&root, context)?;
    let io = Error::output;
    for (mark, list) in [("A", &changes.added), ("M", &changes.modified), ("D", &changes.removed)] {
        for path in list {
            writeln!(out, "{mark} {path}").map_err(io)?;
        }
    }
    for path in &changes.skipped {
        writeln!(out, "? {path} (name is not valid UTF-8, not indexed)").map_err(io)?;
    }
    for (dir, reason) in &changes.unreadable {
        writeln!(out, "? {dir} (could not read: {reason}, not indexed)").map_err(io)?;
    }
    writeln!(
        out,
        "{} {}, {} added, {} modified, {} removed, {} read",
        index.entries().len(),
        crate::console::noun(index.entries().len(), "file", "files"),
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
    let io = Error::output;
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
    let io = Error::output;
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
    let state = State::for_root(&root, context);
    let io_error = |e| Error::Io(root.clone(), e);
    let options = crate::check::index_options();
    let mut index = state.load();
    index.refresh_with(&root, &state.probe, options).map_err(io_error)?;
    // The saved index only spares the next refresh work; watching goes on without it.
    let _ = state.save(&index);
    let mut watched = watched::Watched::start(&root).map_err(io_error)?;
    let output = Error::output;
    let (files, dirs) = (index.entries().len(), watched.watcher.len());
    let noun = crate::console::noun;
    writeln!(
        out,
        "watching {files} {} in {dirs} {}",
        noun(files, "file", "files"),
        noun(dirs, "directory", "directories")
    )
    .map_err(output)?;
    out.flush().map_err(output)?;
    // The scan read and hashed every file on all cores; what it freed is not needed while
    // waiting.
    tx0_sys::heap::release_free_memory();

    let mut remaining = batches;
    // The index is written when the changes pause, on a thread of its own, so a burst of
    // saves is answered at once and writing a large index never holds up the next change.
    let mut unsaved = false;
    let mut saving: Option<std::thread::JoinHandle<Result<(), Error>>> = None;
    let finish = |saving: Option<std::thread::JoinHandle<Result<(), Error>>>| {
        saving.map_or(Ok(()), |thread| thread.join().unwrap_or(Ok(())))
    };
    while remaining != Some(0) {
        let events = if unsaved { watched.watcher.wait_for(QUIET) } else { watched.watcher.wait() }
            .map_err(io_error)?;
        if events.is_empty() {
            if unsaved {
                finish(saving.take())?;
                saving = Some(state.save_in_background(&index));
                unsaved = false;
                tx0_sys::heap::release_free_memory();
            }
            continue;
        }
        let start = Instant::now();
        let changes = watched.apply(&mut index, &state.probe, events).map_err(io_error)?;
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
        unsaved = true;
        remaining = remaining.map(|n| n - 1);
    }
    finish(saving)?;
    if unsaved {
        state.save(&index)?;
    }
    Ok(())
}

/// How long `tx0 watch` waits for more changes before it writes the index.
const QUIET: std::time::Duration = std::time::Duration::from_millis(150);

const CONFIG_TEMPLATE: &str = r#"# Configuration of tx0. Every setting is optional.

# Which rules run: "default" (bugs and security problems with measured precision),
# "recommended", "strict" or "all". Each tier includes the ones before it. Left out, it
# is "default" and a profile such as `--profile ci` chooses its own; set here, it wins
# over every profile.
# tier = "recommended"

# Presets turn on the rules of a published list of weaknesses, whatever their tier:
# "owasp-top-10" (2021) and "cwe-top-25" (2024). `tx0 rules --preset NAME` lists them.
# presets = ["owasp-top-10"]

# A profile chooses packs, depth and a tier for one use: "agent", "ci", "audit" or
# "none". tx0.toml wins over it. It applies to every command, `tx0 hook` included.
# profile = "ci"

# The profile `tx0 hook` uses in place of the one above, such as "agent" to leave out
# the rules that follow values across files while an agent edits.
# [hook]
# profile = "agent"
# The checks of an agent's own changes (the hook, check_changed and
# tx0 check --hints) also run the security packs at the tier
# "recommended", as hints, where no profile or tier is set. This turns that off:
# security-hints = false

# Paths that are not checked, as in .gitignore.
# exclude = ["vendor/**", "third_party/**"]

# Packs choose a tier per topic, over the tier above: a theme such as "security", a
# pack such as "security/injection", or "*". `tx0 packs` lists them. A table also
# sets the deepest rules of the packs that run: "fast" (one file), "project"
# (declarations across files) or "deep" (values followed across functions and files).
# [packs]
# security = "all"
# style = "off"
# "reliability/null-safety" = { tier = "strict", depth = "project" }

# The deepest rules that run where no pack says, and the tier of the rules of a depth.
# [depth]
# default = "deep"
# deep = "recommended"

# When `tx0 check` fails: the most findings it may report, by level or in total.
# Without this table, any finding fails it.
# [gate]
# errors = 0
# warnings = 20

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
    let output = Error::output;
    if path.exists() {
        writeln!(out, "{} exists; nothing written", path.display()).map_err(output)?;
    } else {
        fs::write(&path, CONFIG_TEMPLATE).map_err(|e| Error::Io(path.clone(), e))?;
        writeln!(out, "wrote {}", path.display()).map_err(output)?;
    }
    write!(
        out,
        "\nnext:\n  tx0 check                  check the tree\n  tx0 check --since main     only findings that are new since main\n\neditors: run `tx0 lsp` as the language server\nagents:  add `tx0 mcp` as a tool server, for example `claude mcp add tx0 -- tx0 mcp`;\n         `tx0 setup` configures the coding agents it finds\n"
    )
    .map_err(output)
}

#[cfg(test)]
mod tests {
    use super::civil_date;
    use tx0_diagnostics::suppress::Date;

    #[test]
    fn days_become_dates() {
        assert_eq!(civil_date(0), Date { year: 1970, month: 1, day: 1 });
        assert_eq!(civil_date(11_016), Date { year: 2000, month: 2, day: 29 });
        assert_eq!(civil_date(20_783), Date { year: 2026, month: 11, day: 26 });
    }
}
