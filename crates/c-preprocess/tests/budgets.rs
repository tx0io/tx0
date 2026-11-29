//! The budgets of a unit: input built to grow without bound, as macros that double at every
//! level or headers that include themselves twice, stops at a budget with a fatal error that
//! names it, in little time and memory and on a small stack, instead of exhausting the
//! machine.

mod support;

use std::fmt::Write as _;
use std::thread;
use std::time::{Duration, Instant};

use support::config;
use tx0_c_preprocess::{MAX_ARGUMENT_NESTING, Session, Severity, Unit};

/// The longest one unit may take, with the unoptimized build of the tests.
const LIMIT: Duration = Duration::from_secs(30);

/// Smaller than the stack of a checking thread, with the larger frames of the unoptimized
/// build.
const STACK: usize = 2 << 20;

/// Preprocesses `/p/main.c` with `files` on a thread with a small stack, and gives the
/// unit's budget and fatal errors.
fn run(files: Vec<(&'static str, String)>) -> (Option<String>, Vec<String>) {
    run_caching(files, true)
}

/// [`run`], with the cache of headers on or off.
fn run_caching(files: Vec<(&'static str, String)>, caching: bool) -> (Option<String>, Vec<String>) {
    let started = Instant::now();
    let outcome = thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let mut session = Session::new();
            session.set_caching(caching);
            for (path, text) in &files {
                session.add_file(path, text);
            }
            let mut config = config("gnu17");
            config.no_std_inc = true;
            let unit: Unit = session.preprocess(&config, "/p/main.c".as_ref());
            let fatal = unit
                .diagnostics
                .iter()
                .filter(|d| d.severity == Severity::Fatal)
                .map(|d| d.message.clone())
                .collect();
            (unit.exceeded, fatal)
        })
        .expect("spawn")
        .join()
        .expect("preprocessing came back");
    let elapsed = started.elapsed();
    assert!(elapsed < LIMIT, "took {elapsed:?}");
    outcome
}

fn exceeded(files: Vec<(&'static str, String)>, budget: &str) {
    exceeded_caching(files, budget, true);
}

fn exceeded_caching(files: Vec<(&'static str, String)>, budget: &str, caching: bool) {
    let (exceeded, fatal) = run_caching(files, caching);
    let exceeded = exceeded.expect("a budget was reached");
    assert!(exceeded.contains(budget), "{exceeded}");
    assert_eq!(fatal.iter().filter(|m| m.contains(budget)).count(), 1, "{fatal:?}");
}

#[test]
fn object_macros_that_double_at_every_level() {
    let mut text = String::from("#define A0 x\n");
    for i in 1..=48 {
        let _ = writeln!(text, "#define A{i} A{p} A{p}", p = i - 1);
    }
    text.push_str("A48\n");
    exceeded(vec![("/p/main.c", text)], "macro expansion");
}

#[test]
fn function_macros_that_double_their_argument() {
    let depth = 48;
    let text = format!("#define D(x) x x\n{}a{}\n", "D(".repeat(depth), ")".repeat(depth));
    exceeded(vec![("/p/main.c", text)], "macro expansion");
}

#[test]
fn stringizing_that_doubles_the_backslashes() {
    let depth = 40;
    let text =
        format!("#define S(x) #x\n#define T(x) S(x) S(x)\n{}a{}\n", "T(".repeat(depth), ")".repeat(depth));
    let (exceeded, _) = run(vec![("/p/main.c", text)]);
    assert!(exceeded.is_some());
}

#[test]
fn pasting_that_doubles_a_name() {
    let mut text = String::from("#define CAT(a, b) a ## b\n#define X(a) CAT(a, a)\n#define P0 z\n");
    for i in 1..=40 {
        let _ = writeln!(text, "#define P{i} X(P{p})", p = i - 1);
    }
    text.push_str("P40\n");
    // Pasting stops at names it cannot paste; whatever happens, it comes back in time.
    let _ = run(vec![("/p/main.c", text)]);
}

#[test]
fn arguments_nested_deeper_than_the_budget() {
    let depth = 100_000;
    let text = format!("#define F(x) x\n{}a{}\n", "F(".repeat(depth), ")".repeat(depth));
    exceeded(vec![("/p/main.c", text)], &format!("budget of {MAX_ARGUMENT_NESTING} levels"));
}

#[test]
fn arguments_nested_within_the_budget_are_replaced() {
    let mut session = Session::new();
    let depth = 64;
    let text = format!("#define F(x) x\n{}a{}\n", "F(".repeat(depth), ")".repeat(depth));
    session.add_file("/p/main.c", &text);
    let unit = session.preprocess(&config("gnu17"), "/p/main.c".as_ref());
    assert_eq!(unit.text(&session), "a");
    assert_eq!(unit.exceeded, None);
}

#[test]
fn a_header_that_includes_itself_twice() {
    let files = vec![
        ("/p/main.c", "#include \"a.h\"\n".to_owned()),
        ("/p/a.h", "x\n#include \"a.h\"\n#include \"a.h\"\n".to_owned()),
    ];
    // With the cache, each level replays the one below it once it has been read.
    let (exceeded, _) = run(files.clone());
    assert_eq!(exceeded, None);
    // Without it, every inclusion reads the file again: two to the power of the depth.
    exceeded_caching(files, "inclusions", false);
}

#[test]
fn wide_include_trees() {
    let mut files = vec![("/p/main.c", "#include \"w.h\"\n".to_owned())];
    // Each level includes the next one sixteen times, without a guard.
    files.push(("/p/w.h", "#include \"l0.h\"\n".repeat(16)));
    for i in 0..8 {
        let path: &'static str = Box::leak(format!("/p/l{i}.h").into_boxed_str());
        let next = if i + 1 < 8 { format!("#include \"l{}.h\"\n", i + 1).repeat(16) } else { "y\n".into() };
        files.push((path, next));
    }
    exceeded(files, "inclusions");
}

#[test]
fn include_cycles_stop_at_the_depth_of_gcc() {
    let files = vec![
        ("/p/main.c", "#include \"a.h\"\n".to_owned()),
        ("/p/a.h", "#include \"b.h\"\n".to_owned()),
        ("/p/b.h", "#include \"a.h\"\n".to_owned()),
    ];
    let (exceeded, fatal) = run(files);
    assert_eq!(exceeded, None);
    assert!(fatal.iter().any(|m| m.contains("nested too deeply")), "{fatal:?}");
}

#[test]
fn deeply_nested_conditions_and_expressions() {
    let depth = 100_000;
    let mut text = format!("#if {}1{}\n#endif\n", "(".repeat(depth), ")".repeat(depth));
    let _ = writeln!(text, "#if {}1\n#endif", "-".repeat(depth));
    text.push_str(&"#if 1\n".repeat(depth));
    text.push_str(&"#endif\n".repeat(depth));
    let (exceeded, fatal) = run(vec![("/p/main.c", text)]);
    assert_eq!(exceeded, None);
    assert!(fatal.is_empty(), "{fatal:?}");
}
