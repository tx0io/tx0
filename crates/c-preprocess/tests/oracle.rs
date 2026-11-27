//! Agreement with GCC on real code. Each test compares our output with `gcc -E -P`,
//! token by token after whitespace is normalized, and where the tokens agree, compares
//! the presumed lines with those of `gcc -E`. The tests need GCC and the corpora, so they
//! run on request:
//!
//! ```text
//! cargo test --release -p tx0-c-preprocess --test oracle -- --ignored --nocapture
//! ```
//!
//! The corpora are looked for under `TX0_BENCH` (default `~/.cache/tx0-bench`): the GCC
//! sources with their testsuite, the SQLite amalgamation, curl and Redis in `c-corpus`,
//! and the Linux kernel in `linux`. `TX0_PP_SHOW=n` lists the first n differences, and
//! `TX0_PP_SAMPLE=n` sets how many kernel files are taken.
//!
//! Of GCC's preprocessor testsuite, every file whose options are implemented and on which
//! `gcc -E` succeeds gives GCC's tokens. Files that need one of the options in
//! [`UNSUPPORTED`] are left out:
//!
//! - `-C` and `-CC` keep comments in the output, as tokens of their own, which this
//!   preprocessor does not have; the comparison drops comments, so it could not check
//!   them either.
//! - `-dU` prints definitions where macros are used or tested, in an order GCC derives
//!   from its own bookkeeping.
//! - `-M` and `-MM` print dependencies instead of tokens; `-fdebug-cpp` prints GCC's
//!   internal locations.
//! - `-traditional-cpp`, `-fpreprocessed` and `-fdirectives-only` are other
//!   preprocessors: the pre-standard one, one for text already preprocessed, and one that
//!   carries out directives without replacing macros.
//!
//! Lines are compared where the tokens agree. The line of a token after a string with a
//! line splice in it is where `gcc -E` prints it, which is the line the string starts on,
//! not the line the token is on; this is the only kind of line difference left.

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use support::gcc;
use tx0_c_preprocess::{Profile, Session, split_command};

fn bench() -> PathBuf {
    std::env::var_os("TX0_BENCH").map_or_else(
        || PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache/tx0-bench"),
        PathBuf::from,
    )
}

fn env_number(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn ready(path: &Path) -> bool {
    if !gcc::available() {
        println!("skipped: gcc is not available");
        return false;
    }
    if !path.exists() {
        println!("skipped: {} does not exist", path.display());
        return false;
    }
    true
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| (*s).to_owned()).collect()
}

fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(dir)
        .map(|entries| entries.filter_map(Result::ok).map(|e| e.path()).collect())
        .unwrap_or_default();
    out.retain(|p| p.extension().is_some_and(|e| e == "c"));
    out.sort();
    out
}

/// Options of the testsuite that this preprocessor does not implement, or that make GCC
/// print something other than preprocessed code.
const UNSUPPORTED: &[&str] = &[
    "-traditional",
    "-traditional-cpp",
    "-fpreprocessed",
    "-fdirectives-only",
    "-C",
    "-CC",
    "-dU",
    "-lang-asm",
    "-finput-charset",
    "-fexec-charset",
    "-fwide-exec-charset",
    "-M",
    "-MM",
    "-fworking-directory",
    "-fdebug-cpp",
];

/// The options of a testsuite file from its `dg-options` and `dg-additional-options`
/// lines, or `None` if it needs one this preprocessor does not implement.
fn dg_options(text: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(rest) = ["dg-options \"", "dg-additional-options \""]
            .iter()
            .find_map(|key| line.find(key).map(|at| &line[at + key.len()..]))
        else {
            continue;
        };
        let Some(end) = rest.find('"') else { continue };
        for option in split_command(&rest[..end]) {
            if UNSUPPORTED.iter().any(|u| option == *u || option.starts_with(&format!("{u}="))) {
                return None;
            }
            // Of the dumps, those of macros and includes are implemented.
            let dump = option.len() > 2
                && option.starts_with("-d")
                && option[2..].chars().all(|c| c.is_ascii_uppercase())
                && !option[2..].chars().all(|c| matches!(c, 'D' | 'N' | 'M' | 'I'));
            if dump
                || option.starts_with("-x")
                || option.starts_with("-std=c++")
                || option.starts_with("-std=gnu++")
            {
                return None;
            }
            if option == "-pedantic-errors" || option.starts_with("-Werror") {
                continue;
            }
            out.push(option);
        }
    }
    if text.contains("dg-do compile { target c++") {
        return None;
    }
    let epoch = "dg-set-compiler-env-var SOURCE_DATE_EPOCH \"";
    if let Some(at) = text.find(epoch) {
        let value = text[at + epoch.len()..].split('"').next().unwrap_or("");
        out.push(format!("{}{value}", gcc::EPOCH));
    }
    Some(out)
}

#[test]
#[ignore = "needs gcc and the GCC sources"]
fn gcc_testsuite() {
    let dir = bench().join("c-corpus/gcc/gcc/testsuite/gcc.dg/cpp");
    if !ready(&dir) {
        return;
    }
    let mut files = Vec::new();
    let mut unsupported = 0;
    for path in sources(&dir) {
        let text = String::from_utf8_lossy(&fs::read(&path).unwrap_or_default()).into_owned();
        match dg_options(&text) {
            Some(options) => files.push((path, options)),
            None => unsupported += 1,
        }
    }
    let profile = Arc::new(Profile::gcc());
    let mut session = Session::new();
    let report = gcc::compare(&mut session, &profile, &files, env_number("TX0_PP_SHOW", 10), true, false);
    println!("{unsupported} files need an option that is not implemented");
    report.print("gcc.dg/cpp");
}

#[test]
#[ignore = "needs gcc and the SQLite amalgamation"]
fn sqlite() {
    let dir = bench().join("c-corpus/sqlite-amalgamation");
    if !ready(&dir) {
        return;
    }
    let profile = Arc::new(Profile::gcc());
    let mut session = Session::new();
    let files: Vec<_> = [("-std=gnu17", "sqlite3.c"), ("-std=c99", "sqlite3.c"), ("-O2", "sqlite3.h")]
        .iter()
        .map(|(flag, name)| (dir.join(name), strings(&[flag])))
        .collect();
    let report = gcc::compare(&mut session, &profile, &files, env_number("TX0_PP_SHOW", 10), true, false);
    report.print("sqlite");
}

#[test]
#[ignore = "needs gcc, curl and Redis"]
fn curl_and_redis() {
    let corpus = bench().join("c-corpus");
    if !ready(&corpus.join("curl")) {
        return;
    }
    let profile = Arc::new(match gcc::capture() {
        Some(profile) => profile,
        None => Profile::gcc(),
    });
    let show = env_number("TX0_PP_SHOW", 10);
    let curl = corpus.join("curl");
    let args = strings(&[
        "-std=gnu11",
        "-O2",
        &format!("-I{}", curl.join("include").display()),
        &format!("-I{}", curl.join("lib").display()),
        "-DBUILDING_LIBCURL",
    ]);
    let files: Vec<_> = sources(&curl.join("lib")).into_iter().map(|p| (p, args.clone())).collect();
    let mut session = Session::new();
    gcc::compare(&mut session, &profile, &files, show, true, true).print("curl");
    let redis = corpus.join("redis");
    let deps =
        ["hiredis", "linenoise", "lua/src", "hdr_histogram", "fpconv", "xxhash", "croaring", "tre/lib"];
    let mut args = strings(&["-std=gnu11", "-O2", "-fPIC"]);
    args.extend(deps.iter().map(|d| format!("-I{}", redis.join("deps").join(d).display())));
    let files: Vec<_> = sources(&redis.join("src")).into_iter().map(|p| (p, args.clone())).collect();
    let mut session = Session::new();
    gcc::compare(&mut session, &profile, &files, show, true, true).print("redis");
}

/// The kernel's flags for x86-64, from the helper the C parser's comparison left.
fn kernel_args(linux: &Path) -> Option<Vec<String>> {
    let docs = PathBuf::from(std::env::var_os("HOME")?).join("code/tx0/docs/analyzer/c-oracle");
    let script = fs::read_to_string(docs.join("kflags.sh")).ok()?;
    let line = script.lines().find(|l| l.starts_with("echo "))?;
    let text = line
        .trim_start_matches("echo ")
        .trim_matches('"')
        .replace("\\\"", "\"")
        .replace("$L", &linux.to_string_lossy())
        .replace("$H", "/usr/src/linux-headers-7.0.0-43-generic");
    let mut args = split_command(&text);
    for arg in &mut args {
        if arg.starts_with("-I") && arg.ends_with("/kgen") {
            *arg = format!("-I{}", docs.join("kgen").display());
        }
    }
    Some(args)
}

/// A sample of kernel source files, every n-th of some directories.
fn kernel_sample(linux: &Path, count: usize) -> Vec<PathBuf> {
    let mut all = Vec::new();
    for dir in ["kernel", "mm", "fs", "lib", "net/core", "drivers/char", "block", "security", "crypto", "ipc"]
    {
        all.extend(sources(&linux.join(dir)));
    }
    let step = (all.len() / count.max(1)).max(1);
    all.into_iter().step_by(step).take(count).collect()
}

#[test]
#[ignore = "needs gcc and the Linux sources"]
fn linux() {
    let linux = bench().join("linux");
    if !ready(&linux) {
        return;
    }
    let Some(args) = kernel_args(&linux) else {
        println!("skipped: the kernel flags helper is missing");
        return;
    };
    let files: Vec<_> = kernel_sample(&linux, env_number("TX0_PP_SAMPLE", 40))
        .into_iter()
        .map(|p| (p, args.clone()))
        .collect();
    let profile = Arc::new(Profile::gcc());
    let mut session = Session::new();
    let report = gcc::compare(&mut session, &profile, &files, env_number("TX0_PP_SHOW", 10), true, true);
    report.print("linux");
    println!("  cache: {} entries; {} bytes read from disk", session.cached_headers(), session.bytes_read());
}
