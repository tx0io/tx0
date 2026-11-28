//! Pathological inputs: deep nesting must not exhaust the stack, long flat chains must
//! parse without errors, and the work must grow linearly with the input.

mod support;

use std::thread;

use support::check;

/// Parses on a thread with a small stack: deep input must not depend on a big one.
fn parse_with_small_stack(text: String) -> tx0_syntax::SyntaxTree {
    thread::Builder::new()
        .stack_size(2 << 20)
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
    let start: String = text.chars().take(60).collect();
    let tree = parse_with_small_stack(text);
    assert!(tree.errors().iter().any(|error| error.message == "nesting is too deep"), "{start}");
}

/// A method body around `body`.
fn in_method(body: &str) -> String {
    format!("class A {{ void F() {{ {body} }} }}")
}

#[test]
fn deep_nesting_becomes_an_error_node() {
    for garbage in ["(", "{", "[", "$\"{"] {
        assert!(!parse_with_small_stack(garbage.repeat(100_000)).errors().is_empty());
    }
    let n = 100_000;
    assert_too_deep(in_method(&format!("x = {}1{};", "(".repeat(n), ")".repeat(n))));
    assert_too_deep(in_method(&"{".repeat(n)));
    assert_too_deep(in_method(&format!("x = {}", "a[".repeat(n))));
    assert_too_deep(in_method(&format!("x = {}1", "- ".repeat(n))));
    assert_too_deep(in_method(&format!("x = {}1", "!".repeat(n))));
    assert_too_deep(in_method(&format!("x = {}1", "(int) ".repeat(n))));
    assert_too_deep(in_method(&format!("x = {}", "a ? b : ".repeat(n))));
    assert_too_deep(in_method(&format!("x = {}", "a = ".repeat(n))));
    assert_too_deep(in_method(&format!("x = {}", "() => ".repeat(n))));
    assert_too_deep(in_method(&format!("x = {}", "a => ".repeat(n))));
    assert_too_deep(in_method(&format!("x = {}", "new A(".repeat(n))));
    assert_too_deep(in_method(&format!("x = {}", "f(".repeat(n))));
    assert_too_deep(in_method(&format!("x = {}", "await ".repeat(n))));
    assert_too_deep(in_method(&format!("x = {}", "$\"{".repeat(n))));
    assert_too_deep(in_method(&format!("int[] x = {}", "{".repeat(n))));
    assert_too_deep(in_method(&format!("x = {}", "y switch { _ => ".repeat(n))));
    assert_too_deep(in_method(&format!("x = y is {}", "{ P: ".repeat(n))));
    assert_too_deep(in_method(&format!("x = y is {}", "not ".repeat(n))));
    assert_too_deep(in_method(&format!("x = y is {}", "[".repeat(n))));
    assert_too_deep(format!("class A {{ {}T{} x; }}", "List<".repeat(n), ">".repeat(n)));
    assert_too_deep("class A { ".repeat(n));
    assert_too_deep("namespace A { ".repeat(n));
    assert_too_deep(in_method(&"if (x) ".repeat(n)));
    assert_too_deep(in_method(&"L: ".repeat(n)));
    assert_too_deep(in_method(&"while (x) ".repeat(n)));
    assert_too_deep(in_method(&"try { ".repeat(n)));
    assert_too_deep(in_method(&format!("x = from a in {}", "from a in ".repeat(n))));
}

#[test]
fn nesting_below_the_limit_is_fine() {
    let n = 200;
    assert_clean(in_method(&format!("x = {}1{};", "(".repeat(n), ")".repeat(n))));
    assert_clean(in_method(&format!("{}{}", "{".repeat(n), "}".repeat(n))));
    assert_clean(in_method(&format!("int[] x = {}{};", "{".repeat(n), "}".repeat(n))));
    assert_clean(in_method(&format!("{}T{} x;", "List<".repeat(n), ">".repeat(n))));
    assert_clean(in_method(&format!("x = {}y{};", "f(".repeat(n), ")".repeat(n))));
    assert_clean(format!("{}{}", "class A { ".repeat(n), "}".repeat(n)));
    assert_clean(in_method(&format!("x = {}1;", "- ".repeat(n))));
}

#[test]
fn long_flat_chains_are_not_nesting() {
    let n = 100_000;
    assert_clean(in_method(&format!("x = 1{};", " + 1".repeat(n))));
    assert_clean(in_method(&format!("x = a{};", ".b".repeat(n))));
    assert_clean(in_method(&format!("F(){};", ".G()".repeat(n))));
    assert_clean(in_method(&format!("x = a{};", "[0]".repeat(n))));
    assert_clean(in_method(&format!("x = a{};", "?.b".repeat(n))));
    assert_clean(in_method(&format!("F(a{});", ", b".repeat(n))));
    assert_clean(in_method(&format!("if (a) {{}}{}", " else if (b) {}".repeat(n))));
    assert_clean(in_method(&"x++;\n".repeat(n)));
    assert_clean(format!("class A {{ {} }}", "void F() {}\n".repeat(n)));
    assert_clean(format!("class A {{ {} }}", "[A] ".repeat(n) + "int x;"));
    assert_clean(in_method(&format!("x = a{};", " is B && a".repeat(n))));
    assert_clean(in_method(&format!("switch (x) {{ {} }}", "case 1: break;\n".repeat(n))));
    assert_clean(in_method(&format!("x = y switch {{ {} _ => 0 }};", "1 => 1, ".repeat(n))));
    assert_clean(in_method(&format!("x = $\"{}\";", "a{b}".repeat(n))));
}

#[test]
fn one_long_line() {
    assert_clean(format!("class A {{ int[] x = {{{}}}; }}", "1, ".repeat(250_000)));
}

fn steps(text: &str) -> u64 {
    let (tree, steps) = tx0_csharp::parse_counting(text.as_bytes());
    tree.validate().unwrap();
    steps
}

/// Doubling the input may at most double the work, plus a margin for constant overhead.
/// The shapes include those that make the parser look ahead: types that turn out to be
/// comparisons, parentheses that could be casts, tuples or lambdas, and patterns.
#[test]
fn work_grows_linearly() {
    let shapes: [fn(usize) -> String; 18] = [
        |n| in_method(&"x = y + z * 2;\n".repeat(n)),
        |n| "(".repeat(n),
        |n| "{".repeat(n),
        |n| in_method(&format!("x = a{}", " < b".repeat(n))),
        |n| in_method(&format!("x = {}", "a < b, c > d ".repeat(n))),
        |n| in_method(&format!("x = {}", "F(a<b, ".repeat(n))),
        |n| in_method(&format!("x = {}", "(a, b".repeat(n))),
        |n| in_method(&format!("x = {}", "(a.b.c".repeat(n))),
        |n| in_method(&format!("x = {}", "(int[] ".repeat(n))),
        |n| in_method(&"a.b.C<D<E>>[] ".repeat(n)),
        |n| in_method(&format!("switch (x) {{ {} }}", "case (a, b".repeat(n))),
        |n| in_method(&"x ] ) } { ( , ; => 0x '\n".repeat(n)),
        |n| format!("class A {{ {} }}", "partial ".repeat(n)),
        |n| in_method(&format!("x = {}", "(x) => (".repeat(n))),
        |n| in_method(&format!("x = y is {}", "(a, ".repeat(n))),
        |n| in_method(&format!("x = {}", "[A(".repeat(n))),
        |n| in_method(&format!("x = {}", "((a, b) c, ".repeat(n))),
        |n| in_method(&format!("x = {}", "async (".repeat(n))),
    ];
    for (index, shape) in shapes.iter().enumerate() {
        let small = steps(&shape(2_000));
        let large = steps(&shape(4_000));
        assert!(large * 10 <= small * 22, "shape {index}: {small} steps, then {large} after doubling");
    }
}
