//! Pathological inputs: deep nesting must not exhaust the stack, long flat runs must parse
//! without errors, and the work must grow linearly with the input.

mod support;

use std::thread;

use support::check;

fn parse_with_small_stack(text: String) -> tx0_syntax::SyntaxTree {
    thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || check(text.as_bytes()))
        .expect("spawn a parser thread")
        .join()
        .expect("the parser thread finished")
}

#[test]
fn deep_nesting_becomes_an_error_node() {
    let n = 100_000;
    for text in [
        format!("a {{ width: {}1{}; }}", "calc(".repeat(n), ")".repeat(n)),
        format!("{}{}", "a { ".repeat(n), "}".repeat(n)),
        "(".repeat(n),
        format!("a {{ b: {} }}", "[".repeat(n)),
        format!("a:not({}) {{}}", ":not(".repeat(n)),
    ] {
        let tree = parse_with_small_stack(text);
        assert!(tree.errors().iter().any(|e| e.message == "nesting is too deep"));
    }
}

#[test]
fn nesting_below_the_limit_is_fine() {
    let n = 900;
    for text in [
        format!("a {{ width: {}1px{}; }}", "calc(".repeat(n), ")".repeat(n)),
        format!("{}color: red;{}", "a { ".repeat(n), "}".repeat(n)),
    ] {
        let tree = parse_with_small_stack(text);
        assert!(tree.errors().is_empty(), "{}", support::error_list(&tree));
    }
}

#[test]
fn long_flat_runs_are_not_nesting() {
    let n = 100_000;
    for text in [
        "a { color: red; }\n".repeat(n),
        format!("a {{ {} }}", "color: red; ".repeat(n)),
        format!("{} {{}}", "a, ".repeat(n) + "b"),
        format!("a {{ margin: {}; }}", "1px ".repeat(n)),
    ] {
        let tree = parse_with_small_stack(text);
        assert!(tree.errors().is_empty(), "{}", support::error_list(&tree));
    }
}

fn steps(text: &str) -> u64 {
    let (tree, steps) = tx0_css::parse_counting(text.as_bytes(), tx0_css::Dialect::SCSS);
    tree.validate().unwrap();
    steps
}

/// Doubling the input may at most double the work, plus a margin for constant overhead.
#[test]
fn work_grows_linearly() {
    let shapes: [fn(usize) -> String; 7] = [
        |n| ".a > b:hover, #c { color: red; margin: 0 auto !important; }\n".repeat(n),
        |n| "a { ".repeat(n),
        |n| "(".repeat(n),
        |n| "a:b c:d e:f ".repeat(n),
        |n| "} ; { : ( ) [ ] #{ @x url( \" ' /* ".repeat(n),
        |n| format!("a {{ {} }}", "$x: 1; ".repeat(n)),
        |n| format!("@media {} {{}}", "(min-width: 1px) and ".repeat(n)),
    ];
    for (index, shape) in shapes.iter().enumerate() {
        let small = steps(&shape(2_000));
        let large = steps(&shape(4_000));
        assert!(large * 10 <= small * 22, "shape {index}: {small} steps, then {large} after doubling");
    }
}
