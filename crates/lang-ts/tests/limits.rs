//! Pathological inputs: deep nesting must not exhaust the stack, long flat chains must
//! parse without errors, and the work must grow linearly with the input.

mod support;

use std::thread;

use support::check;
use tx0_ts::Dialect;

/// Parses on a thread with a small stack: deep input must not depend on a big one.
fn parse_with_small_stack(text: String, dialect: Dialect) -> tx0_syntax::SyntaxTree {
    thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || check(text.as_bytes(), dialect))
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
    assert!(tree.errors().iter().any(|error| error.message == "nesting is too deep"));
}

#[test]
fn deep_nesting_becomes_an_error_node() {
    let n = 100_000;
    let ts = Dialect::TYPESCRIPT;
    assert_too_deep(format!("x = {}1{}", "(".repeat(n), ")".repeat(n)), ts);
    assert_too_deep("(".repeat(n), ts);
    assert_too_deep("{".repeat(n), ts);
    assert_too_deep("[".repeat(n), ts);
    assert_too_deep(format!("x = {}1", "- ".repeat(n)), ts);
    assert_too_deep(format!("x = {}1", "!".repeat(n)), ts);
    assert_too_deep(format!("x = {}", "a ? b : ".repeat(n)), ts);
    assert_too_deep(format!("x = {}", "a = ".repeat(n)), ts);
    assert_too_deep(format!("x = {}", "() => ".repeat(n)), ts);
    assert_too_deep(format!("x = {}", "new ".repeat(n)), ts);
    assert_too_deep(format!("x = {}", "{a:".repeat(n)), ts);
    assert_too_deep(format!("let x: {}", "Array<".repeat(n)), ts);
    assert_too_deep(format!("let x: {}", "(".repeat(n)), ts);
    assert_too_deep(format!("let x: {}", "keyof ".repeat(n)), ts);
    assert_too_deep(format!("let x: {}", "{a:".repeat(n)), ts);
    assert_too_deep("function f() {".repeat(n), ts);
    assert_too_deep("if (x) ".repeat(n), ts);
    assert_too_deep("L: ".repeat(n), ts);
    assert_too_deep(format!("x = {}", "<a>".repeat(n)), Dialect::TSX);
    assert_too_deep(format!("x = {}", "`${".repeat(n)), ts);
    assert_too_deep(format!("{}class A {{}}", "@ ".repeat(n)), ts);
    assert_too_deep(format!("x = {}class {{}}", "@ ".repeat(n)), ts);
    assert_too_deep(format!("class A {{ {}m() {{}} }}", "@ ".repeat(n)), ts);
}

#[test]
fn nesting_below_the_limit_is_fine() {
    let n = 300;
    let ts = Dialect::TYPESCRIPT;
    assert_clean(format!("x = {}1{}", "(".repeat(n), ")".repeat(n)), ts);
    assert_clean(format!("{}{}", "{".repeat(n), "}".repeat(n)), ts);
    assert_clean(format!("x = {}{}", "[".repeat(n), "]".repeat(n)), ts);
    assert_clean(format!("let x: {}T{}", "Array<".repeat(n), ">".repeat(n)), ts);
    assert_clean(format!("x = {}{}", "<a>".repeat(n), "</a>".repeat(n)), Dialect::TSX);
    assert_clean(format!("x = {}y{}", "`${".repeat(n), "}`".repeat(n)), ts);
}

#[test]
fn long_flat_chains_are_not_nesting() {
    let n = 100_000;
    let ts = Dialect::TYPESCRIPT;
    assert_clean(format!("x = 1{}", " + 1".repeat(n)), ts);
    assert_clean(format!("x = a{}", ".b".repeat(n)), ts);
    assert_clean(format!("f{}", "()".repeat(n)), ts);
    assert_clean(format!("x = a{}", "[0]".repeat(n)), ts);
    assert_clean(format!("x = a{}", ", b".repeat(n)), ts);
    assert_clean(format!("if (a) {{}}{}", " else if (b) {}".repeat(n)), ts);
    assert_clean("x++\n".repeat(n), ts);
    assert_clean("function f() {}\n".repeat(n), ts);
    assert_clean(format!("let x: A{}", " | A".repeat(n)), ts);
    assert_clean(format!("x = <a>{}</a>", "<b />".repeat(n)), Dialect::TSX);
}

#[test]
fn one_long_line() {
    assert_clean(format!("var x = [{}];", "1, ".repeat(250_000)), Dialect::JAVASCRIPT);
}

fn steps(text: &str, dialect: Dialect) -> u64 {
    let (tree, steps) = tx0_ts::parse_counting(text.as_bytes(), dialect);
    tree.validate().unwrap();
    steps
}

/// Doubling the input may at most double the work, plus a margin for constant overhead.
/// The shapes include those that make the TypeScript compiler's parser speculate: type
/// arguments that turn out to be comparisons, and parameters that turn out to be
/// parenthesized expressions.
#[test]
fn work_grows_linearly() {
    type Shape = (Dialect, fn(usize) -> String);
    let shapes: [Shape; 16] = [
        (Dialect::TYPESCRIPT, |n| "x = y + z * 2;\n".repeat(n)),
        (Dialect::TYPESCRIPT, |n| "(".repeat(n)),
        (Dialect::TYPESCRIPT, |n| "{".repeat(n)),
        (Dialect::TYPESCRIPT, |n| format!("x = a{}", " < b".repeat(n))),
        (Dialect::TYPESCRIPT, |n| format!("x = {}", "f<a<b, ".repeat(n))),
        (Dialect::TYPESCRIPT, |n| format!("x = {}", "(a = ".repeat(n))),
        (Dialect::TYPESCRIPT, |n| format!("x = {}", "(a, (b) => ".repeat(n))),
        (Dialect::TYPESCRIPT, |n| format!("x = {}", "c ? (a) : ".repeat(n))),
        (Dialect::TYPESCRIPT, |n| format!("x = {}", "<T>(a) ".repeat(n))),
        (Dialect::TSX, |n| format!("x = {}", "<a b={".repeat(n))),
        (Dialect::JAVASCRIPT, |n| "x = a / b / c; y = /re/g;\n".repeat(n)),
        (Dialect::TYPESCRIPT, |n| "x ] ) } { ( , ; => 0x '\n".repeat(n)),
        (Dialect::TYPESCRIPT, |n| "static ".repeat(n)),
        (Dialect::TYPESCRIPT, |n| format!("class C {{ {}", "async ".repeat(n))),
        (Dialect::TYPESCRIPT, |n| format!("let x: {{ {}", "readonly ".repeat(n))),
        (Dialect::TYPESCRIPT, |n| format!("x = {}", "a ? (b): c => d ".repeat(n))),
    ];
    for (index, (dialect, shape)) in shapes.iter().enumerate() {
        let small = steps(&shape(2_000), *dialect);
        let large = steps(&shape(4_000), *dialect);
        assert!(large * 10 <= small * 22, "shape {index}: {small} steps, then {large} after doubling");
    }
}
