//! Running, rejecting, replaying and reporting cases.

use std::cell::Cell;
use std::panic::{self, AssertUnwindSafe};

use tx0_testkit::{Config, Gen, check, find_failure};

fn over_100(g: &mut Gen) {
    let n = g.draw(tx0_testkit::Gen::int::<u32>);
    let tag = g.draw(|g| g.string_of(1..=3, "ab"));
    assert!(n <= 100 || tag.len() > 5, "too large: {n}");
}

#[test]
fn passing_property_runs_every_case() {
    let runs = Cell::new(0);
    let failure = find_failure("count", &Config::new(321), |g| {
        runs.set(runs.get() + 1);
        g.int::<u64>();
    });
    assert_eq!(failure, None);
    assert_eq!(runs.get(), 321);
}

#[test]
fn rejected_cases_do_not_count() {
    let (runs, seen) = (Cell::new(0), Cell::new(0));
    let failure = find_failure("reject", &Config::new(200), |g| {
        runs.set(runs.get() + 1);
        let n = g.int_in(0..=9u8);
        g.assume(n % 2 == 0);
        assert_eq!(n % 2, 0);
        seen.set(seen.get() + 1);
    });
    assert_eq!(failure, None);
    assert_eq!(seen.get(), 200);
    assert!(runs.get() > 200);
}

#[test]
fn rejecting_everything_is_an_error() {
    let result = panic::catch_unwind(|| find_failure("reject_all", &Config::new(10), |g| g.reject()));
    let message = result.expect_err("too many rejections panic");
    assert!(message.downcast_ref::<String>().unwrap().contains("rejected"));
}

#[test]
fn rejection_while_shrinking_is_not_a_failure() {
    let failure = find_failure("reject_shrink", &Config::new(1_000), |g| {
        let n = g.draw(tx0_testkit::Gen::int::<u16>);
        g.assume(n >= 50);
        assert!(n < 1000);
    })
    .unwrap();
    assert_eq!(failure.values, ["1000"]);
}

#[test]
fn failures_are_deterministic() {
    let first = find_failure("determinism", &Config::new(500), over_100).unwrap();
    let second = find_failure("determinism", &Config::new(500), over_100).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.values, ["101", "\"a\""]);
}

#[test]
fn cases_depend_on_the_name() {
    let streams = |name| {
        let streams = std::cell::RefCell::new(Vec::new());
        find_failure(name, &Config::new(20), |g| {
            g.int::<u64>();
            streams.borrow_mut().push(g.choices().to_vec());
        });
        streams.into_inner()
    };
    assert_eq!(streams("one"), streams("one"));
    assert_ne!(streams("one"), streams("two"));
}

#[test]
fn reported_seed_reproduces_the_failure() {
    let failure = find_failure("seed", &Config::new(500), over_100).unwrap();
    let config = Config { seed: failure.seed, ..Config::new(1) };
    assert_eq!(find_failure("seed", &config, over_100), Some(failure));
}

#[test]
fn reported_choices_replay_the_minimal_case_without_shrinking() {
    let failure = find_failure("replay", &Config::new(500), over_100).unwrap();
    let config = Config { replay: Some(failure.choices.clone()), ..Config::new(1) };
    let replayed = find_failure("replay", &config, over_100).unwrap();
    assert_eq!(replayed.seed, None);
    assert_eq!(replayed.shrink_runs, 0);
    assert_eq!(replayed.choices, failure.choices);
    assert_eq!(replayed.values, failure.values);
    assert_eq!(replayed.message, failure.message);
}

#[test]
fn replaying_a_passing_stream_finds_nothing() {
    let config = Config { replay: Some(vec![]), ..Config::new(1) };
    assert_eq!(find_failure("replay_pass", &config, over_100), None);
}

#[test]
fn report_shows_everything_needed_to_replay() {
    let failure = find_failure("report", &Config::new(500), over_100).unwrap();
    assert!(failure.message.starts_with("too large: 101 (at "), "{}", failure.message);
    let report = failure.to_string();
    let choices: Vec<String> = failure.choices.iter().map(u64::to_string).collect();
    assert!(report.starts_with("property `report` failed\n"));
    assert!(report.contains(&format!("TX0_SEED={}", failure.seed.unwrap())));
    assert!(report.contains(&format!("TX0_REPLAY={}", choices.join(","))));
    assert!(report.contains("  value    101\n  value    \"a\"\n"));
}

#[test]
fn check_panics_with_the_report() {
    // Fails on every case, so that it also fails under any TX0_SEED, TX0_REPLAY or TX0_CASES.
    let result = panic::catch_unwind(|| {
        check("check_panics", 200, |g| {
            let n = g.draw(Gen::int::<u8>);
            panic!("always fails, here with {n}");
        });
    });
    let payload = result.expect_err("the property fails");
    let report = payload.downcast_ref::<String>().unwrap();
    assert!(report.starts_with("property `check_panics` failed"));
    assert!(report.contains("always fails, here with 0"));
}

#[test]
fn nondeterministic_property_is_reported_as_such() {
    let calls = Cell::new(0u32);
    let failure = find_failure("flaky", &Config::new(10), |_| {
        calls.set(calls.get() + 1);
        assert!(calls.get() != 1);
    })
    .unwrap();
    assert!(failure.message.contains("not deterministic"), "{}", failure.message);
}

#[test]
fn nested_checks_restore_panic_output() {
    let outer = find_failure("outer", &Config::new(10), |g| {
        let inner = find_failure("inner", &Config::new(10), |g| assert!(g.int::<u8>() < 5));
        assert!(inner.is_some());
        assert!(g.int::<u8>() < 5);
    });
    assert!(outer.is_some());
    // Panics outside any check reach the default hook again; this one is caught.
    assert!(panic::catch_unwind(AssertUnwindSafe(|| panic!("visible"))).is_err());
}

#[test]
fn check_runs_on_its_own_cases() {
    check("in_range", 2_000, |g| {
        let (a, b) = (g.int::<i64>(), g.int::<i64>());
        let (lo, hi) = (a.min(b), a.max(b));
        let n = g.int_in(lo..=hi);
        assert!(lo <= n && n <= hi);
    });
}
