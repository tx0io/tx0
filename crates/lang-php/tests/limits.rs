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
    let head: String = text.chars().take(40).collect();
    let tree = parse_with_small_stack(text);
    assert!(tree.errors().iter().any(|error| error.message == "nesting is too deep"), "{head}");
}

fn code(body: &str) -> String {
    format!("<?php\n{body}\n")
}

#[test]
fn deep_nesting_becomes_an_error_node() {
    for garbage in ["(", "{", "[", "\"{$", "#["] {
        assert!(!parse_with_small_stack(code(&garbage.repeat(100_000))).errors().is_empty());
    }
    let n = 100_000;
    assert_too_deep(code(&format!("$x = {}1{};", "(".repeat(n), ")".repeat(n))));
    assert_too_deep(code(&"{".repeat(n)));
    assert_too_deep(code(&format!("$x = {}", "[".repeat(n))));
    assert_too_deep(code(&format!("$x = {}1", "- ".repeat(n))));
    assert_too_deep(code(&format!("$x = {}1", "!".repeat(n))));
    assert_too_deep(code(&format!("$x = {}1", "(int) ".repeat(n))));
    assert_too_deep(code(&format!("$x = {}", "$a ? ".repeat(n))));
    assert_too_deep(code(&format!("$x = {}", "$a = ".repeat(n))));
    assert_too_deep(code(&format!("$x = {}", "fn() => ".repeat(n))));
    assert_too_deep(code(&format!("$x = {}", "f(".repeat(n))));
    assert_too_deep(code(&format!("$x = {}", "new A(".repeat(n))));
    assert_too_deep(code(&format!("$x = {}", "\"{$a . ".repeat(n))));
    assert_too_deep(code(&format!("$x = {}", "$".repeat(n))));
    assert_too_deep(code(&"if ($a) ".repeat(n)));
    assert_too_deep(code(&"class A { function f() { ".repeat(n)));
    assert_too_deep(code(&format!("function f({}", "?(".repeat(n))));
}

#[test]
fn long_flat_input_parses_without_errors() {
    let n = 100_000;
    assert_clean(code(&format!("$x = 1{};", " + 1".repeat(n))));
    assert_clean(code(&format!("$x = $a{};", "->b()".repeat(n))));
    assert_clean(code(&format!("$x = [{}];", "1, ".repeat(n))));
    assert_clean(code(&"$x = 1;\n".repeat(n)));
    assert_clean(format!("{}<?php\n", "<p>html</p>\n".repeat(n)));
    assert_clean(code(&format!("$x = \"{}\";", "$a and {$b} ".repeat(n))));
    assert_clean(code(&"?>html<?php ".repeat(n)));
}

/// Doubling the input at most a little more than doubles the work.
#[test]
fn work_grows_linearly() {
    let inputs = [
        "$x = f($a, [1, 2 => $b], fn($c) => $c * 2);\n",
        "if ($a): ?><p><?= $b ?></p><?php endif;\n",
        "class A { public function f(int $a = 1): ?string { return \"$a {$b->c}\"; } }\n",
    ];
    for input in inputs {
        let small = code(&input.repeat(1_000));
        let large = code(&input.repeat(2_000));
        let (_, a) = tx0_php::parse_counting(small.as_bytes());
        let (_, b) = tx0_php::parse_counting(large.as_bytes());
        assert!(b * 10 <= a * 22, "{a} steps, then {b} for twice the input: {input}");
    }
}
