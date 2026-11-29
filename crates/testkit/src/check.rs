//! Running properties over seeded cases, shrinking failures and reporting them.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::env;
use std::fmt::{self, Write};
use std::panic::{self, AssertUnwindSafe, PanicHookInfo};
use std::sync::Once;

use crate::generate::{Gen, Rejected};
use crate::rng::split_mix;
use crate::shrink::shrink;

/// Replays spent shrinking one failure, unless configured otherwise.
const SHRINK_BUDGET: u64 = 5_000;

/// How many times its default a test runs at most when `TX0_CASES` asks for more.
const MAX_RAISE: u64 = 16;

/// Number of generated cases: `default`, or more when `TX0_CASES` asks for more. It never
/// lowers a test's default, and raises it to at most 16 times the default, since a test
/// with a small default has expensive cases.
///
/// # Panics
///
/// If `TX0_CASES` is set but not a number.
#[must_use]
pub fn cases(default: u64) -> u64 {
    match env::var("TX0_CASES") {
        Ok(value) => raised(default, value.parse().expect("TX0_CASES must be a number")),
        Err(_) => default,
    }
}

/// How many times its default a test whose cases are expensive runs at most when
/// `TX0_CASES` asks for more.
const MAX_RAISE_HEAVY: u64 = 2;

/// Number of generated cases for a test whose case starts processes, writes many segments or
/// damages them: `default`, or more when `TX0_CASES` asks for more, but at most twice the
/// default. Such a test covers depth by its seeds offline (`TX0_SEED`), not by running more
/// cases in every CI run, where a case takes milliseconds to seconds.
///
/// # Panics
///
/// If `TX0_CASES` is set but not a number.
#[must_use]
pub fn cases_heavy(default: u64) -> u64 {
    match env::var("TX0_CASES") {
        Ok(value) => {
            raised_towards(default, value.parse().expect("TX0_CASES must be a number"), MAX_RAISE_HEAVY)
        }
        Err(_) => default,
    }
}

/// `default` raised towards `asked`, at most `MAX_RAISE` times.
fn raised(default: u64, asked: u64) -> u64 {
    raised_towards(default, asked, MAX_RAISE)
}

/// `default` raised towards `asked`, at most `raise` times.
fn raised_towards(default: u64, asked: u64, raise: u64) -> u64 {
    asked.clamp(default, default.saturating_mul(raise))
}

/// Runs `case` once per seed. With `TX0_SEED` set, runs only that seed. A failing seed is
/// reported before the panic continues.
///
/// # Panics
///
/// When a case panics, or when `TX0_SEED` is not a number.
pub fn for_each_seed(default_cases: u64, mut case: impl FnMut(u64)) {
    let seeds: Vec<u64> = match env::var("TX0_SEED") {
        Ok(value) => vec![value.parse().expect("TX0_SEED must be a number")],
        Err(_) => (0..cases(default_cases)).collect(),
    };
    for seed in seeds {
        if let Err(panic) = panic::catch_unwind(AssertUnwindSafe(|| case(seed))) {
            eprintln!("failing case: TX0_SEED={seed}");
            panic::resume_unwind(panic);
        }
    }
}

/// Checks a property on generated cases.
///
/// `property` draws its input from the [`Gen`] it is given and panics if the property does
/// not hold. It runs on `cases` seeded cases (or `TX0_CASES`). The first failure is shrunk
/// to a minimal failing case, which is reported with every value passed through
/// [`Gen::draw`]. The report shows how to replay the case with `TX0_SEED`, which runs the
/// original case and shrinks it again, or with `TX0_REPLAY`, which runs the minimal case
/// directly.
///
/// Shrinking keeps any failing variant, so a property with two bugs may be reported with
/// the simpler one.
///
/// # Panics
///
/// When the property fails, when it rejects far more cases than it accepts, or when one of
/// the environment variables is malformed.
#[track_caller]
pub fn check(name: &str, cases: u64, property: impl FnMut(&mut Gen)) {
    if let Some(failure) = find_failure(name, &Config::from_env(cases), property) {
        panic!("{failure}");
    }
}

/// How [`find_failure`] runs a property.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Number of cases that must pass, not counting rejected ones.
    pub cases: u64,
    /// Run only the case with this seed.
    pub seed: Option<u64>,
    /// Run only this choice stream, without shrinking.
    pub replay: Option<Vec<u64>>,
    /// Replays spent shrinking a failure at most.
    pub shrink_budget: u64,
}

impl Config {
    #[must_use]
    pub fn new(cases: u64) -> Self {
        Self { cases, seed: None, replay: None, shrink_budget: SHRINK_BUDGET }
    }

    /// The configuration [`check`] uses: `default_cases` unless `TX0_CASES` is set, and the
    /// seed or stream from `TX0_SEED` or `TX0_REPLAY`.
    ///
    /// # Panics
    ///
    /// If one of these variables is set but malformed.
    #[must_use]
    pub fn from_env(default_cases: u64) -> Self {
        let var = |name| env::var(name).ok();
        Self {
            seed: var("TX0_SEED").map(|v| v.parse().expect("TX0_SEED must be a number")),
            replay: var("TX0_REPLAY")
                .map(|v| parse_choices(&v).expect("TX0_REPLAY must be numbers separated by commas")),
            ..Self::new(cases(default_cases))
        }
    }
}

/// A minimal failing case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub name: String,
    /// Seed of the original failing case, or `None` if it was replayed from a stream.
    pub seed: Option<u64>,
    /// The minimal failing stream.
    pub choices: Vec<u64>,
    /// `Debug` output of the values passed through [`Gen::draw`] in the minimal case.
    pub values: Vec<String>,
    /// Panic message and location of the minimal case.
    pub message: String,
    /// Replays spent shrinking.
    pub shrink_runs: u64,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let choices = self.choices.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        writeln!(f, "property `{}` failed", self.name)?;
        if let Some(seed) = self.seed {
            writeln!(f, "  seed     TX0_SEED={seed}")?;
        }
        writeln!(f, "  replay   TX0_REPLAY={choices}")?;
        writeln!(f, "  shrunk   to {} choices in {} runs", self.choices.len(), self.shrink_runs)?;
        for value in &self.values {
            writeln!(f, "  value    {}", indent(value))?;
        }
        write!(f, "  failure  {}", indent(&self.message))
    }
}

fn indent(text: &str) -> String {
    text.replace('\n', "\n           ")
}

/// Runs `property` as [`check`] does and returns the minimal failing case, if any. Panics
/// inside the property are captured instead of printed.
///
/// # Panics
///
/// When the property rejects far more cases than it accepts.
pub fn find_failure(name: &str, config: &Config, mut property: impl FnMut(&mut Gen)) -> Option<Failure> {
    let _quiet = Quiet::enter();
    if let Some(choices) = &config.replay {
        return match run(&mut property, Gen::replay(choices)) {
            Outcome::Fail(read) => Some(minimal(name, None, read, 0, &mut property)),
            Outcome::Pass | Outcome::Reject => None,
        };
    }
    let (mut index, mut passed, mut rejected) = (0, 0, 0u64);
    while passed < config.cases {
        let seed = config.seed.unwrap_or_else(|| case_seed(name, index));
        index += 1;
        match run(&mut property, Gen::from_seed(seed)) {
            Outcome::Pass => passed += 1,
            Outcome::Reject => {
                rejected += 1;
                let limit = config.cases.saturating_mul(10).saturating_add(100);
                assert!(rejected <= limit, "property `{name}` rejected {rejected} cases and passed {passed}");
            }
            Outcome::Fail(read) => {
                let (choices, runs) = shrink(read, config.shrink_budget, |candidate| {
                    match run(&mut property, Gen::replay(candidate)) {
                        Outcome::Fail(read) => Some(read),
                        Outcome::Pass | Outcome::Reject => None,
                    }
                });
                return Some(minimal(name, Some(seed), choices, runs, &mut property));
            }
        }
        if config.seed.is_some() {
            break;
        }
    }
    None
}

/// Seed of case `index` of the property `name`. Depending on the name means that adding or
/// changing one property leaves the cases of all others as they were.
fn case_seed(name: &str, index: u64) -> u64 {
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0100_0000_01b3;
    let hash = name.bytes().fold(FNV_OFFSET, |h, b| (h ^ u64::from(b)).wrapping_mul(FNV_PRIME));
    split_mix(&mut (hash ^ index))
}

fn parse_choices(text: &str) -> Option<Vec<u64>> {
    if text.trim().is_empty() {
        return Some(Vec::new());
    }
    text.split(',').map(|c| c.trim().parse().ok()).collect()
}

enum Outcome {
    Pass,
    Reject,
    /// The property panicked after reading these choices.
    Fail(Vec<u64>),
}

fn run(property: &mut impl FnMut(&mut Gen), mut generator: Gen) -> Outcome {
    match catch(property, &mut generator) {
        Ok(()) => Outcome::Pass,
        Err(payload) if payload.is::<Rejected>() => Outcome::Reject,
        Err(_) => Outcome::Fail(generator.into_choices()),
    }
}

fn catch(property: &mut impl FnMut(&mut Gen), generator: &mut Gen) -> Result<(), Box<dyn Any + Send>> {
    panic::catch_unwind(AssertUnwindSafe(|| property(generator)))
}

/// Replays the minimal stream once more to collect what the report shows.
fn minimal(
    name: &str,
    seed: Option<u64>,
    choices: Vec<u64>,
    shrink_runs: u64,
    property: &mut impl FnMut(&mut Gen),
) -> Failure {
    let mut generator = Gen::replay(&choices).showing();
    let message = match catch(property, &mut generator) {
        Err(payload) if !payload.is::<Rejected>() => LAST_PANIC.take(),
        _ => "the case passed when run again, so the property is not deterministic".to_owned(),
    };
    Failure { name: name.to_owned(), seed, choices, values: generator.take_shown(), message, shrink_runs }
}

thread_local! {
    static QUIET: Cell<bool> = const { Cell::new(false) };
    static LAST_PANIC: RefCell<String> = const { RefCell::new(String::new()) };
}

/// While alive, panics on this thread are recorded in `LAST_PANIC` instead of printed.
/// Shrinking may run a property thousands of times, and only the last failure matters.
struct Quiet(bool);

impl Quiet {
    fn enter() -> Self {
        static INSTALL: Once = Once::new();
        INSTALL.call_once(|| {
            let previous = panic::take_hook();
            panic::set_hook(Box::new(move |info| {
                if QUIET.try_with(Cell::get).unwrap_or(false) {
                    let _ = LAST_PANIC.try_with(|last| last.replace(describe(info)));
                } else {
                    previous(info);
                }
            }));
        });
        Self(QUIET.replace(true))
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        QUIET.set(self.0);
    }
}

fn describe(info: &PanicHookInfo<'_>) -> String {
    let mut text = info.payload_as_str().unwrap_or("panic without a message").to_owned();
    if let Some(location) = info.location() {
        let _ = write!(text, " (at {}:{})", location.file(), location.line());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::raised;

    #[test]
    fn asked_cases_never_lower_a_default_and_raise_it_at_most_sixteenfold() {
        assert_eq!(raised(300, 4096), 4096);
        assert_eq!(raised(4, 4096), 64);
        assert_eq!(raised(20_000, 4096), 20_000);
        assert_eq!(raised(0, 4096), 0);
    }
}
