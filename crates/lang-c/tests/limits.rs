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
fn in_function(body: &str) -> String {
    format!("void f(void) {{ {body} }}")
}

#[test]
fn deep_nesting_becomes_an_error_node() {
    // Brackets at the top level nest nothing; they become errors without any limit.
    for garbage in ["(", "{", "[", "#if x\n", "#endif\n"] {
        assert!(!parse_with_small_stack(garbage.repeat(100_000)).errors().is_empty());
    }
    let n = 100_000;
    assert_too_deep(in_function(&format!("x = {}1{};", "(".repeat(n), ")".repeat(n))));
    assert_too_deep(in_function(&"{".repeat(n)));
    assert_too_deep(in_function(&format!("x = {}", "a[".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}1", "- ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}1", "!".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}1", "(int) ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}1", "sizeof ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "a ? b : ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "a = ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "f(".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "({ ".repeat(n))));
    assert_too_deep(in_function(&format!("int x[] = {}", "{".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "(struct s){".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "_Generic(".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "sizeof(int[".repeat(n))));
    assert_too_deep(in_function(&"if (x) ".repeat(n)));
    assert_too_deep(in_function(&"while (x) ".repeat(n)));
    assert_too_deep(in_function(&"for (;;) ".repeat(n)));
    assert_too_deep(in_function(&"do ".repeat(n)));
    assert_too_deep(in_function(&"switch (x) ".repeat(n)));
    assert_too_deep(in_function(&"FOREACH(x) ".repeat(n)));
    assert_too_deep(format!("int {}x;", "*".repeat(n)));
    assert_too_deep(format!("int {}x;", "(".repeat(n)));
    assert_too_deep(format!("int x{};", "[1".repeat(n)));
    assert_too_deep(format!("int f{};", "(int (*)".repeat(n)));
    assert_too_deep("struct s { ".repeat(n));
    assert_too_deep(format!("typeof({}", "typeof(".repeat(n)));
    assert_too_deep(format!("int x = {}", "{".repeat(n)));
}

#[test]
fn nesting_below_the_limit_is_fine() {
    let n = 200;
    assert_clean(in_function(&format!("x = {}1{};", "(".repeat(n), ")".repeat(n))));
    assert_clean(in_function(&format!("{}{}", "{".repeat(n), "}".repeat(n))));
    assert_clean(in_function(&format!("int x[] = {}1{};", "{".repeat(n), "}".repeat(n))));
    assert_clean(in_function(&format!("x = {}y{};", "f(".repeat(n), ")".repeat(n))));
    assert_clean(format!("{}{};", "struct s { ".repeat(n), "int x; };".repeat(n)));
    assert_clean(in_function(&format!("x = {}1;", "- ".repeat(n))));
    assert_clean(format!("int {}x;", "*".repeat(n)));
    assert_clean(format!("int {}x{};", "(".repeat(n), ")".repeat(n)));
    assert_clean(in_function(&format!("{}x = 1;", "if (x) ".repeat(n))));
}

#[test]
fn long_flat_chains_are_not_nesting() {
    let n = 100_000;
    assert_clean(in_function(&format!("x = 1{};", " + 1".repeat(n))));
    assert_clean(in_function(&format!("x = a{};", ".b".repeat(n))));
    assert_clean(in_function(&format!("f(){};", "->g".repeat(n))));
    assert_clean(in_function(&format!("x = a{};", "[0]".repeat(n))));
    assert_clean(in_function(&format!("f(a{});", ", b".repeat(n))));
    assert_clean(in_function(&format!("if (a) {{}}{}", " else if (b) {}".repeat(n))));
    assert_clean(in_function(&"x++;\n".repeat(n)));
    assert_clean(in_function(&format!("switch (x) {{ {} }}", "case 1: ".repeat(n))));
    assert_clean(in_function(&format!("x = \"a\"{};", " \"b\"".repeat(n))));
    assert_clean("void f(void) {}\n".repeat(n));
    assert_clean(format!("int x{};", ", y".repeat(n)));
    assert_clean(format!("{} int x;", "static ".repeat(n)));
    assert_clean(format!("enum {{ {} }};", "A, ".repeat(n)));
    assert_clean("#define X 1\n".repeat(n));
    assert_clean(format!("{}int x;\n{}", "#ifdef A\n".repeat(n), "#endif\n".repeat(n)));
    assert_clean(format!("int x = 1{};", "\n#if 1\n + 2\n#endif\n".repeat(n / 10)));
}

#[test]
fn one_long_line() {
    assert_clean(format!("int x[] = {{{}}};", "1, ".repeat(250_000)));
}

fn steps(text: &str) -> u64 {
    let (tree, steps) = tx0_c::parse_counting(text.as_bytes());
    tree.validate().unwrap();
    steps
}

/// Doubling the input may at most double the work, plus a margin for constant overhead.
/// The shapes include those that make the parser look ahead: names that may be types,
/// parentheses that may be casts, macro arguments and K&R definitions.
#[test]
fn work_grows_linearly() {
    let shapes: [fn(usize) -> String; 18] = [
        |n| in_function(&"x = y + z * 2;\n".repeat(n)),
        |n| "(".repeat(n),
        |n| "{".repeat(n),
        |n| in_function(&format!("x = {}", "(a)(b".repeat(n))),
        |n| in_function(&format!("x = {}", "(a * b".repeat(n))),
        |n| in_function(&format!("x = {}", "(T)(".repeat(n))),
        |n| in_function(&format!("x = {}", "f(a b, ".repeat(n))),
        |n| in_function(&format!("x = {}", "f(struct s *x, ".repeat(n))),
        |n| in_function(&"T * x ".repeat(n)),
        |n| in_function(&"a b c d e f ".repeat(n)),
        |n| "int f(a, b, c".repeat(n),
        |n| "f(a) int a; ".repeat(n),
        |n| "M(x)\n".repeat(n),
        |n| "static int __init __user f(".repeat(n),
        |n| in_function(&"x ] ) } { ( , ; -> 0x '\n".repeat(n)),
        |n| "#if A\nint f(int a)\n#else\nint f(void)\n#endif\n{\n".repeat(n),
        |n| "#ifdef A\n{\n#else\n(\n".repeat(n),
        |n| in_function(&format!("x = {}", "sizeof(T".repeat(n))),
    ];
    for (index, shape) in shapes.iter().enumerate() {
        let small = steps(&shape(2_000));
        let large = steps(&shape(4_000));
        assert!(large * 10 <= small * 22, "shape {index}: {small} steps, then {large} after doubling");
    }
}
