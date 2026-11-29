//! Pathological inputs: deep nesting must not exhaust the stack, long flat chains must
//! parse without errors, and the work must grow linearly with the input.

mod support;

use std::fmt::Write as _;
use std::thread;

use tx0_sql::Dialect;

/// Parses on a thread with a small stack: deep input must not depend on a big one.
fn parse_with_small_stack(text: String, dialect: Dialect) -> tx0_syntax::SyntaxTree {
    thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || support::check(text.as_bytes(), dialect))
        .expect("spawn a parser thread")
        .join()
        .expect("the parser thread finished")
}

fn assert_clean(text: String, dialect: Dialect) {
    let tree = parse_with_small_stack(text, dialect);
    assert!(tree.errors().is_empty(), "{}", support::error_list(&tree));
}

fn assert_too_deep(text: String, dialect: Dialect) {
    let tree = parse_with_small_stack(text, dialect);
    assert!(
        tree.errors().iter().any(|error| error.message == "nesting is too deep"),
        "{}",
        support::error_list(&tree)
    );
}

#[test]
fn deep_nesting_becomes_an_error_node() {
    let n = 100_000;
    assert_too_deep(format!("SELECT {}1{};", "(".repeat(n), ")".repeat(n)), Dialect::Ansi);
    assert_too_deep(format!("SELECT {}", "(".repeat(n)), Dialect::Ansi);
    assert_too_deep(format!("SELECT {}1", "- ".repeat(n)), Dialect::Ansi);
    assert_too_deep(format!("SELECT {}1", "NOT ".repeat(n)), Dialect::Ansi);
    assert_too_deep(format!("SELECT * FROM {}", "(SELECT * FROM ".repeat(n)), Dialect::Ansi);
    assert_too_deep(format!("SELECT {}", "CASE WHEN ".repeat(n)), Dialect::Ansi);
    assert_too_deep("BEGIN ".repeat(n), Dialect::PlSql);
    assert_too_deep("IF 1 = 1 ".repeat(n), Dialect::TSql);
    assert_too_deep("IF x THEN ".repeat(n), Dialect::MySql);
    assert_too_deep(format!("SELECT {}", "f(".repeat(n)), Dialect::Postgres);
}

#[test]
fn nesting_below_the_limit_is_fine() {
    let n = 200;
    assert_clean(format!("SELECT {}1{};", "(".repeat(n), ")".repeat(n)), Dialect::Ansi);
    assert_clean(format!("SELECT {}1{};", "f(".repeat(n), ")".repeat(n)), Dialect::Postgres);
    assert_clean(format!("{}NULL;{}", "BEGIN ".repeat(n), "END; ".repeat(n)), Dialect::PlSql);
    assert_clean(format!("{}PRINT 1{}", "BEGIN ".repeat(n), " END".repeat(n)), Dialect::TSql);
}

#[test]
fn long_flat_chains_are_not_nesting() {
    let n = 100_000;
    assert_clean(format!("SELECT 1{};", " + 1".repeat(n)), Dialect::Ansi);
    assert_clean(format!("SELECT a{};", " AND b".repeat(n)), Dialect::Ansi);
    assert_clean(format!("SELECT 1{};", ", 1".repeat(n)), Dialect::Ansi);
    assert_clean(format!("INSERT INTO t VALUES (1){};", ", (1)".repeat(n)), Dialect::MySql);
    assert_clean(format!("SELECT 1 FROM a{};", " JOIN b ON 1 = 1".repeat(n)), Dialect::Ansi);
    assert_clean(format!("SELECT 1{};", " UNION SELECT 1".repeat(n)), Dialect::Ansi);
    assert_clean("SELECT 1;\n".repeat(n), Dialect::Sqlite);
    assert_clean(format!("BEGIN\n{}END;\n", "  x := x + 1;\n".repeat(n)), Dialect::PlSql);
    assert_clean(format!("{}GO\n", "PRINT 1\n".repeat(n)), Dialect::TSql);
}

#[test]
fn one_long_line() {
    assert_clean(format!("INSERT INTO t VALUES ({});", "1, ".repeat(250_000) + "1"), Dialect::Ansi);
}

fn steps(text: &str, dialect: Dialect) -> u64 {
    let (tree, steps) = tx0_sql::parse_counting(text.as_bytes(), dialect);
    tree.validate().unwrap();
    steps
}

/// Doubling the input may at most double the work, plus a margin for constant overhead.
#[test]
fn work_grows_linearly() {
    type Shape = (fn(usize) -> String, Dialect);
    let shapes: [Shape; 9] = [
        (|n| "SELECT a, b FROM t WHERE x = 1;\n".repeat(n), Dialect::Ansi),
        (|n| "(".repeat(n), Dialect::Ansi),
        (|n| format!("SELECT {}", "f(a, ".repeat(n)), Dialect::Postgres),
        (|n| "BEGIN IF x THEN ".repeat(n), Dialect::PlSql),
        (|n| "IF @x = 1 BEGIN ".repeat(n), Dialect::TSql),
        (|n| ") ( , ; 'a' \"b\" [c] END BEGIN SELECT FROM".repeat(n), Dialect::TSql),
        (|n| "CREATE TABLE t (a INT, b INT, ".repeat(n), Dialect::MySql),
        (|n| "SELECT * FROM a JOIN (b JOIN c ".repeat(n), Dialect::Ansi),
        (|n| "DECLARE x NUMBER; ".repeat(n), Dialect::PlSql),
    ];
    for (index, (shape, dialect)) in shapes.iter().enumerate() {
        let small = steps(&shape(2_000), *dialect);
        let large = steps(&shape(4_000), *dialect);
        assert!(large * 10 <= small * 22, "shape {index}: {small} steps, then {large} after doubling");
    }
}

/// Routine bodies inside routine bodies, each with its own tag: the lexer reads the outer
/// ones as code and, past a few levels, the inner ones as strings, on a small stack and in
/// linear time.
#[test]
fn dollar_quoted_bodies_nested_deeply() {
    let n = 20_000;
    let mut text = String::new();
    for i in 0..n {
        let _ = write!(text, "CREATE FUNCTION f() AS $t{i}$ BEGIN ");
    }
    for i in (0..n).rev() {
        let _ = write!(text, " END $t{i}$;");
    }
    let started = std::time::Instant::now();
    let _ = parse_with_small_stack(text, Dialect::Postgres);
    assert!(started.elapsed() < std::time::Duration::from_secs(20), "took {:?}", started.elapsed());
}
