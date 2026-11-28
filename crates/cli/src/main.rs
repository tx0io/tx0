use std::env;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use tx0::{Context, error_text, exit_code, parse_size, run, today};

/// musl's allocator, used by the static Linux builds, is several times slower than glibc's
/// under many threads; this one is faster than both. Elsewhere it is the system allocator.
#[global_allocator]
static ALLOCATOR: tx0_sys::alloc::Allocator = tx0_sys::alloc::Allocator;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let cache_budget = env::var("TX0_CACHE_BUDGET").ok().and_then(|text| parse_size(&text));
    let context =
        Context { cache: cache_dir(), no_cache: false, cache_budget, timings: false, today: today() };
    if let Some(code) = tx0::daemon::client(&args, &context) {
        return ExitCode::from(code);
    }
    let stdout = io::stdout();
    let Err(error) = run(&args, &context, &mut stdout.lock()) else { return ExitCode::SUCCESS };
    eprint!("{}", error_text(&error));
    ExitCode::from(exit_code(&error))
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
