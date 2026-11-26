//! Pathological inputs: deep nesting must not exhaust the stack, long flat chains must
//! parse without errors, and the work must grow linearly with the input.

mod support;

use std::thread;

use support::check;

/// Parses on a thread with a small stack: deep input must not depend on a big one.
fn parse_with_small_stack(text: String) -> tx0_syntax::SyntaxTree {
    thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || check(text.as_bytes()))
        .expect("spawn a parser thread")
        .join()
        .expect("the parser thread finished")
}

fn assert_clean(text: String) {
    let tree = parse_with_small_stack(text);
    assert!(tree.errors().is_empty(), "{}", support::error_list(&tree));
}

fn assert_too_deep(text: String) {
    let tree = parse_with_small_stack(text);
    assert!(
        tree.errors().iter().any(|error| error.message == "nesting is too deep"),
        "{}",
        support::error_list(&tree)
    );
}

/// A block nested `n` levels deep.
fn blocks(n: usize, line: &str) -> String {
    let mut text = String::new();
    for depth in 0..=n {
        text.push_str(&" ".repeat(depth));
        text.push_str(if depth < n { line } else { "pass" });
        text.push('\n');
    }
    text
}

#[test]
fn deep_nesting_becomes_an_error_node() {
    let n = 100_000;
    assert_too_deep(format!("x = {}1{}", "(".repeat(n), ")".repeat(n)));
    assert_too_deep("(".repeat(n));
    assert_too_deep("[".repeat(n));
    assert_too_deep("{".repeat(n));
    assert_too_deep(format!("x = {}1", "-".repeat(n)));
    assert_too_deep(format!("x = {}1", "not ".repeat(n)));
    assert_too_deep(format!("x = {}1", "lambda: ".repeat(n)));
    assert_too_deep(format!("x = 1{}", " if 1 else 1".repeat(n)));
    assert_too_deep(format!("x = 2{}", " ** 2".repeat(n)));
    assert_too_deep(format!("x = {}", "f'{".repeat(n)));
    assert_too_deep(format!("x = {}", "f\"{".repeat(n)));
    assert_too_deep(format!("match x:\n case {}: pass", "[".repeat(n)));
    assert_too_deep(blocks(3_000, "if x:"));
    assert_too_deep(blocks(3_000, "def f():"));
    assert_too_deep(format!("if x: {}pass", "if x: ".repeat(n)));
}

#[test]
fn nesting_below_the_limit_is_fine() {
    assert_clean(format!("x = {}1{}", "(".repeat(200), ")".repeat(200)));
    assert_clean(format!("x = {}{}", "[".repeat(200), "]".repeat(200)));
    assert_clean(format!("x = {}1", "-".repeat(900)));
    assert_clean(format!("x = {}1", "lambda: ".repeat(500)));
    assert_clean(format!("x = 1{}", " if 1 else 1".repeat(500)));
    assert_clean(format!("x = {}x{}", "f'{".repeat(100), "}'".repeat(100)));
    assert_clean(blocks(99, "if x:"));
}

#[test]
fn long_flat_chains_are_not_nesting() {
    let n = 100_000;
    assert_clean(format!("x = 1{}", " + 1".repeat(n)));
    assert_clean(format!("x = 1{}", " < 1".repeat(n)));
    assert_clean(format!("x = 1{}", " and 1".repeat(n)));
    assert_clean(format!("x = a{}", ".b".repeat(n)));
    assert_clean(format!("f{}", "()".repeat(n)));
    assert_clean(format!("x = a{}", "[0]".repeat(n)));
    assert_clean(format!("x = ''{}", " ''".repeat(n)));
    assert_clean(format!("if a: pass\n{}", "elif b: pass\n".repeat(n)));
    assert_clean("x += 1\n".repeat(n));
    assert_clean(format!("{}def f(): pass\n", "@d\n".repeat(n)));
    assert_clean(format!("def f():\n{}", "    x = 1\n".repeat(n)));
}

#[test]
fn one_long_line() {
    assert_clean(format!("x = [{}]", "1, ".repeat(250_000)));
    assert_clean(format!("{}x = 1", "x = 1; ".repeat(100_000)));
}

fn steps(text: &str) -> u64 {
    let (tree, steps) = tx0_python::parse_counting(text.as_bytes());
    tree.validate().unwrap();
    steps
}

/// Doubling the input may at most double the work, plus a margin for constant overhead.
#[test]
fn work_grows_linearly() {
    let shapes: [fn(usize) -> String; 10] = [
        |n| "x = y + z * 2\n".repeat(n),
        |n| "(".repeat(n),
        |n| "if x:\n".repeat(n),
        |n| format!("f({}", "a, ".repeat(n)),
        |n| "x [ ] ) } { ( , ; := 0x 'a f'{ \\ \n".repeat(n),
        |n| "match (x):\n".repeat(n),
        |n| "match x; ".repeat(n),
        |n| "with (a, b) as c, (d, e):\n    pass\n".repeat(n),
        |n| format!("def f(a{}", ", a".repeat(n)),
        |n| format!("x = ({}", "a for a in b ".repeat(n)),
    ];
    for (index, shape) in shapes.iter().enumerate() {
        let small = steps(&shape(2_000));
        let large = steps(&shape(4_000));
        assert!(large * 10 <= small * 22, "shape {index}: {small} steps, then {large} after doubling");
    }
}
