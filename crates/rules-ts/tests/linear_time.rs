//! Checking a file takes time linear in its size, also for inputs that are far from
//! ordinary code: minified bundles, with thousands of functions on one line that all name
//! their parameters alike, and text in another language read as TypeScript, such as the
//! XML translation files of Qt, which share the `.ts` extension. Each shape is checked at
//! two sizes, and four times the input may take at most ten times as long, which leaves
//! room for a busy machine but not for quadratic time.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use tx0_config::{Effective, Level};
use tx0_rule::{Rule, analyze};
use tx0_ts::Dialect;
use tx0_ts_rules::{pack_with, rules};

/// The time to check `text` with every rule, the fastest of three runs.
fn check_time(rules: &[Box<dyn Rule>], dialect: Dialect, path: &str, text: &str) -> Duration {
    let effective: Vec<Effective> = rules
        .iter()
        .map(|rule| {
            let info = rule.info();
            let params =
                info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect::<BTreeMap<_, _>>();
            Effective { rule: info.id.clone(), level: Level::Warning, params, because: Vec::new() }
        })
        .collect();
    let pairs: Vec<(&dyn Rule, &Effective)> = rules.iter().map(Box::as_ref).zip(&effective).collect();
    let pack = pack_with(dialect, Vec::new());
    (0..3)
        .map(|_| {
            let start = Instant::now();
            drop(analyze(&pack, &pairs, path, text));
            start.elapsed()
        })
        .min()
        .unwrap_or_default()
}

/// A minified bundle of `n` modules on one line: functions with the same parameter names,
/// comma sequences and calls, as bundlers write them.
fn minified(n: usize) -> String {
    let mut text = String::from("!function(e){var t={};");
    for i in 0..n {
        let _ = write!(
            text,
            "t[{i}]=function(e,t,n){{var r=n({i}),o=e.exports;return o.a=r(t),o.b=function(e){{return e&&e.c,t(e,{i})}},void 0}};"
        );
    }
    text.push_str("e(t)}([]);");
    text
}

/// A Qt translation file with `n` messages.
fn qt_translations(n: usize) -> String {
    let mut text = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE TS>\n<TS version=\"2.1\" language=\"de\">\n<context>\n    <name>MainWindow</name>\n",
    );
    for i in 0..n {
        let _ = write!(
            text,
            "    <message>\n        <location filename=\"../main_window.cpp\" line=\"{i}\"/>\n        <source>Open &amp;Recent</source>\n        <translation>Zuletzt ge&amp;\u{f6}ffnet</translation>\n    </message>\n"
        );
    }
    text.push_str("</context>\n</TS>\n");
    text
}

#[test]
fn checking_takes_linear_time_on_unusual_input() {
    type Shape = (Dialect, &'static str, fn(usize) -> String, usize);
    let shapes: [Shape; 2] = [
        (Dialect::JAVASCRIPT, "bundle.js", minified, 1_500),
        (Dialect::TYPESCRIPT, "app_de.ts", qt_translations, 1_000),
    ];
    let rules = rules();
    for (dialect, path, shape, n) in shapes {
        let small = check_time(&rules, dialect, path, &shape(n));
        let large = check_time(&rules, dialect, path, &shape(4 * n));
        assert!(
            large <= small * 10 + Duration::from_millis(50),
            "{path}: {small:?} for {n} units, {large:?} for four times as many"
        );
    }
}
