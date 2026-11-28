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
    let start: String = text.chars().take(40).collect();
    let tree = parse_with_small_stack(text);
    assert!(tree.errors().iter().any(|error| error.message == "nesting is too deep"), "{start}");
}

fn in_function(body: &str) -> String {
    format!("void f() {{ {body} }}")
}

#[test]
fn deep_nesting_becomes_an_error_node() {
    for garbage in ["(", "{", "[", "<", "#if x\n", "template <"] {
        assert!(!parse_with_small_stack(garbage.repeat(100_000)).errors().is_empty());
    }
    let n = 100_000;
    assert_too_deep(in_function(&format!("x = {}1{};", "(".repeat(n), ")".repeat(n))));
    assert_too_deep(in_function(&"{".repeat(n)));
    assert_too_deep(in_function(&format!("x = {}", "a[".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}1", "- ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}1", "(int) ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "a ? b : ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "f(".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "[&]{ return ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "new int[".repeat(n))));
    assert_too_deep(in_function(&"if (x) ".repeat(n)));
    assert_too_deep(in_function(&"try { ".repeat(n)));
    assert_too_deep(format!("int {}x;", "*".repeat(n)));
    assert_too_deep(format!("int {}x;", "&".repeat(n)));
    assert_too_deep(format!("A<{}int{}> x;", "A<".repeat(n), ">".repeat(n)));
    assert_too_deep("namespace a { ".repeat(n));
    assert_too_deep("struct s { ".repeat(n));
    assert_too_deep("template <class T> ".repeat(n));
    assert_too_deep(format!("int x = {}", "{".repeat(n)));
}

#[test]
fn nesting_below_the_limit_is_fine() {
    let n = 200;
    assert_clean(in_function(&format!("x = {}1{};", "(".repeat(n), ")".repeat(n))));
    assert_clean(in_function(&format!("{}{}", "{".repeat(n), "}".repeat(n))));
    assert_clean(format!("std::vector<{}int{}> v;", "std::vector<".repeat(n), ">".repeat(n)));
    assert_clean(format!("{}int x;{}", "namespace a { ".repeat(n), "}".repeat(n)));
    assert_clean(format!("{}{};", "struct s { ".repeat(n), "int x; };".repeat(n)));
    assert_clean(in_function(&format!("x = {}1{};", "[&] { return ".repeat(n), "; }()".repeat(n))));
}

#[test]
fn long_chains_parse() {
    let n = 50_000;
    assert_clean(in_function(&format!("x = {}1;", "a + ".repeat(n))));
    assert_clean(in_function(&format!("x = {}1;", "a < ".repeat(n))));
    assert_clean(in_function(&format!("x = a{};", "->b".repeat(n))));
    assert_clean(in_function(&format!("x = a{};", "::b".repeat(n))));
    assert_clean(in_function(&"x = 1; ".repeat(n)));
    assert_clean(in_function(&format!("if (a) b; {}else c;", "else if (a) b; ".repeat(n))));
    assert_clean("int x;\n".repeat(n));
}

/// Doubling the input may roughly double the work, never more.
#[test]
fn work_is_linear() {
    let shapes = [
        "a < b < c < d < ",
        "f<A<B<C>>>(x) + ",
        "(T)(U)(V) - ",
        "x.template y<z>() * ",
        "[&](auto a) { return a; }(1) + ",
        "a ? b : ",
    ];
    for shape in shapes {
        let steps = |count: usize| {
            let text = in_function(&format!("x = {}1;", shape.repeat(count)));
            tx0_cpp::parse_counting(text.as_bytes()).1
        };
        let (small, large) = (steps(2_000), steps(4_000));
        #[allow(clippy::cast_precision_loss)]
        let ratio = large as f64 / small as f64;
        assert!(ratio < 2.2, "{shape}: {small} then {large} steps");
    }
}
