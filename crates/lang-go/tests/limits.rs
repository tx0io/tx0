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

fn function(body: &str) -> String {
    format!("package p\n\nfunc f() {{\n\t{body}\n}}\n")
}

fn assert_clean(text: String) {
    let tree = parse_with_small_stack(text);
    assert!(tree.errors().is_empty(), "{}", support::error_list(&tree));
}

fn assert_too_deep(text: String) {
    let tree = parse_with_small_stack(text);
    assert!(tree.errors().iter().any(|error| error.message == "nesting is too deep"));
}

#[test]
fn deep_nesting_becomes_an_error_node() {
    let n = 100_000;
    assert_too_deep(function(&format!("x = {}1{}", "(".repeat(n), ")".repeat(n))));
    assert_too_deep(function(&"(".repeat(n)));
    assert_too_deep(function(&"{".repeat(n)));
    assert_too_deep(function(&format!("var x {}int", "[]".repeat(n))));
    assert_too_deep(function(&format!("var x {}int", "*".repeat(n))));
    assert_too_deep(function(&format!("var x {}int", "map[int]".repeat(n))));
    assert_too_deep(function(&format!("x = {}1", "- ".repeat(n))));
    assert_too_deep(function(&format!("x = T{}{}", "{".repeat(n), "}".repeat(n))));
    assert_too_deep(function(&"func() {".repeat(n)));
    assert_too_deep(function(&"L: ".repeat(n)));
    assert_too_deep(function(&"if x {".repeat(n)));
}

#[test]
fn nesting_below_the_limit_is_fine() {
    let n = 900;
    assert_clean(function(&format!("x = {}1{}", "(".repeat(n), ")".repeat(n))));
    assert_clean(function(&format!("{}{}", "{".repeat(n), "}".repeat(n))));
    assert_clean(function(&format!("var x {}int", "[]".repeat(n))));
    assert_clean(function(&format!("x = T{}{}", "{".repeat(n), "}".repeat(n))));
}

#[test]
fn long_flat_chains_are_not_nesting() {
    let n = 100_000;
    assert_clean(function(&format!("x = 1{}", " + 1".repeat(n))));
    assert_clean(function(&format!("x = a{}", ".b".repeat(n))));
    assert_clean(function(&format!("f{}", "()".repeat(n))));
    assert_clean(function(&format!("x = a{}", "[0]".repeat(n))));
    assert_clean(function(&format!("if a {{}}{}", " else if b {}".repeat(n))));
    assert_clean(function(&"x++\n\t".repeat(n)));
    assert_clean(format!("package p\n\n{}", "func f() {}\n".repeat(n)));
}

#[test]
fn one_long_line() {
    let line = format!("package p; var x = []int{{{}}}", "1, ".repeat(250_000));
    assert_clean(line);
}

fn steps(text: &str) -> u64 {
    let (tree, steps) = tx0_go::parse_counting(text.as_bytes());
    tree.validate().unwrap();
    steps
}

/// Doubling the input may at most double the work, plus a margin for constant overhead.
#[test]
fn work_grows_linearly() {
    let shapes: [fn(usize) -> String; 8] = [
        |n| function(&"x := y + z*2\n\t".repeat(n)),
        |n| function(&"(".repeat(n)),
        |n| function(&"{".repeat(n)),
        |n| function(&"if x {".repeat(n)),
        |n| function(&"f(a, b, ".repeat(n)),
        |n| function(&"x [ ] ) } { ( , ; := 0x 'a".repeat(n)),
        |n| format!("package p\n{}", "type T[P *C | D, Q any] struct{}\n".repeat(n)),
        |n| format!("package p\nfunc f(a, b, c{}", ", x".repeat(n)),
    ];
    for (index, shape) in shapes.iter().enumerate() {
        let small = steps(&shape(2_000));
        let large = steps(&shape(4_000));
        assert!(large * 10 <= small * 22, "shape {index}: {small} steps, then {large} after doubling");
    }
}
