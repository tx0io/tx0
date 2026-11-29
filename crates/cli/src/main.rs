use std::env;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use tx0::console::Console;
use tx0::{Context, Error, error_text, exit_code, parse_size, run, today};

/// musl's allocator, used by the static Linux builds, is several times slower than glibc's
/// under many threads; this one is faster than both. Elsewhere it is the system allocator.
/// Without the `tx0-alloc` feature the system's allocator is used everywhere.
#[cfg(feature = "tx0-alloc")]
#[global_allocator]
static ALLOCATOR: tx0_sys::alloc::Allocator = tx0_sys::alloc::Allocator;

fn main() -> ExitCode {
    // The budget of memory of each file counts what the thread analysing it holds.
    #[cfg(feature = "tx0-alloc")]
    tx0_budget::set_meter(tx0_sys::alloc::thread_live);
    let args: Vec<String> = env::args().skip(1).collect();
    let cache_budget = env::var("TX0_CACHE_BUDGET").ok().and_then(|text| parse_size(&text));
    let context = Context {
        cache: cache_dir(),
        no_cache: false,
        cache_budget,
        timings: false,
        today: today(),
        console: Console::detect(),
    };
    // Only the commands a person runs in a terminal look for a newer version; for every
    // other command this compares a few strings and returns.
    let update = tx0::update::start(&args, &context);
    let finish = |code: ExitCode| {
        if let Some(update) = update {
            update.finish();
        }
        code
    };
    if let Some(code) = tx0::daemon::client(&args, &context) {
        return finish(ExitCode::from(code));
    }
    // One buffer for all output: a report is written in a few large writes rather than one
    // per line. Commands that talk to a peer or show progress flush after each message.
    let mut out = io::BufWriter::with_capacity(64 * 1024, io::stdout().lock());
    let result = run(&args, &context, &mut out);
    let flushed = out.flush().map_err(Error::output);
    let Err(error) = result.and(flushed) else { return finish(ExitCode::SUCCESS) };
    eprint!("{}", error_text(&error));
    finish(ExitCode::from(exit_code(&error)))
}

/// `TX0_CACHE`, else the platform cache directory, else a directory in the system's
/// temporary directory: never the working directory, which is usually a checkout.
fn cache_dir() -> PathBuf {
    if let Some(dir) = env::var_os("TX0_CACHE") {
        return PathBuf::from(dir);
    }
    if let Some(dir) = env::var_os("XDG_CACHE_HOME") {
        return PathBuf::from(dir).join("tx0");
    }
    let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")).map(PathBuf::from) else {
        return env::temp_dir().join("tx0-cache");
    };
    if cfg!(target_os = "macos") { home.join("Library/Caches/tx0") } else { home.join(".cache/tx0") }
}
