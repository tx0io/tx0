use std::env;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use tx0::{Context, Error, run};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let context = Context { cache: cache_dir(), timings: false };
    let stdout = io::stdout();
    match run(&args, &context, &mut stdout.lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error @ Error::Usage(_)) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
        Err(error) => {
            eprintln!("tx0: {error}");
            ExitCode::FAILURE
        }
    }
}

/// `TX0_CACHE`, else the platform cache directory.
fn cache_dir() -> PathBuf {
    if let Some(dir) = env::var_os("TX0_CACHE") {
        return PathBuf::from(dir);
    }
    if let Some(dir) = env::var_os("XDG_CACHE_HOME") {
        return PathBuf::from(dir).join("tx0");
    }
    let home = env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    if cfg!(target_os = "macos") { home.join("Library/Caches/tx0") } else { home.join(".cache/tx0") }
}
