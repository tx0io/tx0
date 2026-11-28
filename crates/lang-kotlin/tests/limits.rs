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
    let start: String = text.chars().take(60).collect();
    let tree = parse_with_small_stack(text);
    assert!(tree.errors().is_empty(), "{start}: {}", support::error_list(&tree).lines().next().unwrap_or(""));
}

fn assert_too_deep(text: String) {
    let start: String = text.chars().take(60).collect();
    let tree = parse_with_small_stack(text);
    assert!(tree.errors().iter().any(|error| error.message == "nesting is too deep"), "{start}");
}

/// A function body around `body`.
fn in_function(body: &str) -> String {
    format!("class A {{ fun f() {{ {body} }} }}")
}

#[test]
fn deep_nesting_becomes_an_error_node() {
    for garbage in ["(", "{", "[", "\"${"] {
        assert!(!parse_with_small_stack(garbage.repeat(100_000)).errors().is_empty());
    }
    let n = 100_000;
    assert_too_deep(in_function(&format!("x = {}1{}", "(".repeat(n), ")".repeat(n))));
    assert_too_deep(in_function(&"{".repeat(n)));
    assert_too_deep(in_function(&format!("x = {}", "a[".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}1", "- ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}1", "! ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "f(".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "if (a) ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "when { a -> ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "\"${".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "l@ ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "try { ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "object : A { val x = ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "fun() = ".repeat(n))));
    assert_too_deep(in_function(&format!("x = {}", "return ".repeat(n))));
    assert_too_deep(in_function(&format!("val x: {}", "List<".repeat(n))));
    assert_too_deep(in_function(&format!("val x: {}", "(".repeat(n))));
    assert_too_deep(in_function(&format!("val x: {}", "() -> ".repeat(n))));
    assert_too_deep("class A { ".repeat(n));
    assert_too_deep(format!("@A({}", "@A(".repeat(n)));
    assert_too_deep(in_function(&"for (x in y) ".repeat(n)));
    assert_too_deep(in_function(&"while (x) ".repeat(n)));
    assert_too_deep(in_function(&"l@ while (x) ".repeat(n)));
}

#[test]
fn nesting_below_the_limit_is_fine() {
    let n = 200;
    assert_clean(in_function(&format!("x = {}1{}", "(".repeat(n), ")".repeat(n))));
    assert_clean(in_function(&format!("{}{}", "run {".repeat(n), "}".repeat(n))));
    assert_clean(in_function(&format!("val x: {}T{} = y", "List<".repeat(n), ">".repeat(n))));
    assert_clean(in_function(&format!("x = {}y{}", "f(".repeat(n), ")".repeat(n))));
    assert_clean(format!("{}{}", "class A { ".repeat(n), "}".repeat(n)));
    assert_clean(in_function(&format!("x = {}1", "- ".repeat(n))));
    assert_clean(in_function(&format!("x = {}a{}", "\"${".repeat(n), "}\"".repeat(n))));
}

#[test]
fn long_flat_chains_are_not_nesting() {
    let n = 100_000;
    assert_clean(in_function(&format!("x = 1{}", " + 1".repeat(n))));
    assert_clean(in_function(&format!("x = a{}", ".b".repeat(n))));
    assert_clean(in_function(&format!("x = a{}", " ?: a".repeat(n))));
    assert_clean(in_function(&format!("x = {}1", "@A ".repeat(n))));
    assert_clean(in_function(&format!("f(){}", ".g()".repeat(n))));
    assert_clean(in_function(&format!("x = a{}", "\n.b { it }".repeat(n))));
    assert_clean(in_function(&format!("x = a{}", "[0]".repeat(n))));
    assert_clean(in_function(&format!("f(a{})", ", b".repeat(n))));
    assert_clean(in_function(&format!("if (a) {{}}{}", " else if (b) {}".repeat(n))));
    assert_clean(in_function(&"x++\n".repeat(n)));
    assert_clean(format!("class A {{ {} }}", "fun f() {}\n".repeat(n)));
    assert_clean(format!("class A {{ {} val x = 1 }}", "@A ".repeat(n)));
    assert_clean(in_function(&format!("x = a{}", " is B && a".repeat(n))));
    assert_clean(in_function(&format!("when (x) {{ {} }}", "1 -> {}\n".repeat(n))));
    assert_clean(in_function(&format!("x = \"{}\"", "$a ${b}".repeat(n))));
    assert_clean(format!("enum class E {{ {} }}", "A, ".repeat(n)));
}

#[test]
fn one_long_line() {
    assert_clean(format!("val x = listOf({})", "1, ".repeat(250_000)));
}

fn steps(text: &str) -> u64 {
    let (tree, steps) = tx0_kotlin::parse_counting(text.as_bytes());
    tree.validate().unwrap();
    steps
}

/// Doubling the input may at most double the work, plus a margin for constant overhead.
/// The shapes include those that make the parser look ahead: type arguments that turn out
/// to be comparisons, lambdas with and without parameters, receiver types, modifiers that
/// turn out to be names and annotations before statements.
#[test]
fn work_grows_linearly() {
    let shapes: [fn(usize) -> String; 16] = [
        |n| in_function(&"x = y + z * 2\n".repeat(n)),
        |n| "(".repeat(n),
        |n| "{".repeat(n),
        |n| in_function(&format!("x = a{}", " < b".repeat(n))),
        |n| in_function(&format!("x = {}", "a < b, c > d ".repeat(n))),
        |n| in_function(&format!("x = {}", "f(a<b, ".repeat(n))),
        |n| in_function(&format!("x = {}", "{ a, b: (".repeat(n))),
        |n| in_function(&format!("x = {}", "{ a, b, c ".repeat(n))),
        |n| format!("fun {}", "a.b.C<D<E>>.".repeat(n)),
        |n| format!("val {}", "a.b.".repeat(n)),
        |n| in_function(&"data open value inner ".repeat(n)),
        |n| in_function(&"@A(x) @B ".repeat(n)),
        |n| in_function(&"x ] ) } { ( , ; -> 0x '\n".repeat(n)),
        |n| format!("class A {{ {} }}", "private ".repeat(n)),
        |n| format!("class A {{ val x = 1\n{} }}", "private @A ".repeat(n)),
        |n| in_function(&format!("x = {}", "\"${a\" ".repeat(n))),
    ];
    for (index, shape) in shapes.iter().enumerate() {
        let small = steps(&shape(2_000));
        let large = steps(&shape(4_000));
        assert!(large * 10 <= small * 22, "shape {index}: {small} steps, then {large} after doubling");
    }
}
