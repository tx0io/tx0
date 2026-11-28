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
    assert!(tree.errors().iter().any(|error| error.message == "nesting is too deep"));
}

/// A function body around `body`.
fn in_fn(body: &str) -> String {
    format!("fn f() {{ {body} }}")
}

#[test]
fn deep_nesting_becomes_an_error_node() {
    for garbage in ["(", "{", "["] {
        assert!(!parse_with_small_stack(garbage.repeat(100_000)).errors().is_empty());
    }
    let n = 100_000;
    assert_too_deep(in_fn(&format!("x = {}1{};", "(".repeat(n), ")".repeat(n))));
    assert_too_deep(in_fn(&"{".repeat(n)));
    assert_too_deep(in_fn(&format!("x = {}", "a[".repeat(n))));
    assert_too_deep(in_fn(&format!("x = {}1", "- ".repeat(n))));
    assert_too_deep(in_fn(&format!("x = {}1", "!".repeat(n))));
    assert_too_deep(in_fn(&format!("x = {}1", "&".repeat(n))));
    assert_too_deep(in_fn(&format!("x = {}", "a = ".repeat(n))));
    assert_too_deep(in_fn(&format!("x = {}", "|a| ".repeat(n))));
    assert_too_deep(in_fn(&format!("x = {}", "f(".repeat(n))));
    assert_too_deep(in_fn(&format!("x = {}", "[".repeat(n))));
    assert_too_deep(in_fn(&format!("x = {}", "match a { _ => ".repeat(n))));
    assert_too_deep(in_fn(&format!("x = {}", "return ".repeat(n))));
    assert_too_deep(in_fn(&format!("let {} = 1;", "(".repeat(n))));
    assert_too_deep(in_fn(&format!("let {} = 1;", "&".repeat(n))));
    assert_too_deep(in_fn(&format!("let x: {} = 1;", "&".repeat(n))));
    assert_too_deep(in_fn(&format!("let x: {}", "Vec<".repeat(n))));
    assert_too_deep(in_fn(&format!("let x: {}", "(".repeat(n))));
    assert_too_deep(in_fn(&format!("m!{}", "(".repeat(n))));
    assert_too_deep(in_fn(&format!("vec!{}", "[".repeat(n))));
    assert_too_deep("mod a { ".repeat(n));
    assert_too_deep(format!("#[a({}", "(".repeat(n)));
    assert_too_deep(in_fn(&"if x { ".repeat(n)));
    assert_too_deep(in_fn(&"'a: loop { ".repeat(n)));
    assert_too_deep(in_fn(&"while x { ".repeat(n)));
    assert_too_deep(in_fn(&"unsafe { ".repeat(n)));
    assert_too_deep(in_fn(&format!("x = {}", "if a {} else ".repeat(n))));
}

#[test]
fn nesting_below_the_limit_is_fine() {
    let n = 200;
    assert_clean(in_fn(&format!("x = {}1{};", "(".repeat(n), ")".repeat(n))));
    assert_clean(in_fn(&format!("{}{}", "{".repeat(n), "}".repeat(n))));
    assert_clean(in_fn(&format!("let x: {}T{} = 1;", "Vec<".repeat(n), ">".repeat(n))));
    assert_clean(in_fn(&format!("x = {}y{};", "f(".repeat(n), ")".repeat(n))));
    assert_clean(format!("{}{}", "mod a { ".repeat(n), "}".repeat(n)));
    assert_clean(in_fn(&format!("x = {}1;", "- ".repeat(n))));
    assert_clean(in_fn(&format!("let {}x{} = 1;", "(".repeat(n), ")".repeat(n))));
    assert_clean(in_fn(&format!("m!{}{};", "(".repeat(n), ")".repeat(n))));
}

#[test]
fn long_flat_chains_are_not_nesting() {
    let n = 100_000;
    assert_clean(in_fn(&format!("x = 1{};", " + 1".repeat(n))));
    assert_clean(in_fn(&format!("x = a{};", ".b".repeat(n))));
    assert_clean(in_fn(&format!("f(){};", ".g()".repeat(n))));
    assert_clean(in_fn(&format!("x = a{};", "[0]".repeat(n))));
    assert_clean(in_fn(&format!("x = a{};", "?".repeat(n))));
    assert_clean(in_fn(&format!("f(a{});", ", b".repeat(n))));
    assert_clean(in_fn(&"x += 1;\n".repeat(n)));
    assert_clean("fn f() {}\n".repeat(n));
    assert_clean(format!("{}struct S;", "#[a] ".repeat(n)));
    assert_clean(in_fn(&format!("match x {{ {} }}", "1 => {}\n".repeat(n))));
    assert_clean(in_fn(&format!("m!({});", "a, ".repeat(n))));
    assert_clean(format!("use a::{{{}}};", "b, ".repeat(n)));
}

#[test]
fn one_long_line() {
    assert_clean(format!("const X: [u8; 250000] = [{}];", "1, ".repeat(250_000)));
}

fn steps(text: &str) -> u64 {
    let (tree, steps) = tx0_rust::parse_counting(text.as_bytes());
    tree.validate().unwrap();
    steps
}

/// Doubling the input may at most double the work, plus a margin for constant overhead.
#[test]
fn work_grows_linearly() {
    let shapes: [fn(usize) -> String; 12] = [
        |n| in_fn(&"let x = y + z * 2;\n".repeat(n)),
        |n| "(".repeat(n),
        |n| "{".repeat(n),
        |n| in_fn(&format!("x = a{}", " < b".repeat(n))),
        |n| in_fn(&format!("x = {}", "f(a<b, ".repeat(n))),
        |n| in_fn(&format!("x = {}", "(a, b".repeat(n))),
        |n| in_fn(&"a::b::<C<D>>::e ".repeat(n)),
        |n| in_fn(&"x ] ) } { ( , ; => 0x '\n".repeat(n)),
        |n| in_fn(&format!("vec![{}", "vec![a, ".repeat(n))),
        |n| format!("impl {}", "<".repeat(n)),
        |n| in_fn(&format!("x = {}", "m!(a; ".repeat(n))),
        |n| "unsafe ".repeat(n),
    ];
    for (index, shape) in shapes.iter().enumerate() {
        let small = steps(&shape(2_000));
        let large = steps(&shape(4_000));
        assert!(large * 10 <= small * 22, "shape {index}: {small} steps, then {large} after doubling");
    }
}
