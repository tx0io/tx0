use std::env;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use tx0::{Context, Error, exit_code, parse_size, run};
use tx0_diagnostics::suppress::Date;

/// musl's allocator, used by the static Linux builds, is several times slower than glibc's
/// under many threads; this one is faster than both. Elsewhere it is the system allocator.
#[global_allocator]
static ALLOCATOR: tx0_sys::alloc::Allocator = tx0_sys::alloc::Allocator;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let cache_budget = env::var("TX0_CACHE_BUDGET").ok().and_then(|text| parse_size(&text));
    let context =
        Context { cache: cache_dir(), no_cache: false, cache_budget, timings: false, today: today() };
    let stdout = io::stdout();
    let Err(error) = run(&args, &context, &mut stdout.lock()) else { return ExitCode::SUCCESS };
    match &error {
        // The report on standard output already says why.
        Error::Gate(_) => {}
        Error::Config(..) | Error::Feedback(_) => eprint!("{error}"),
        Error::Usage(_) => eprintln!("{error}"),
        Error::Invalid(_) | Error::Io(..) | Error::Hook(_) => eprintln!("tx0: {error}"),
    }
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

/// The current date in UTC, the only place where the clock is read.
fn today() -> Date {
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
