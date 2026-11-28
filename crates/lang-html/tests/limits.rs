//! Pathological inputs: deep nesting must not exhaust the stack, long flat runs must parse
//! without errors, and the work must grow linearly with the input.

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

#[test]
fn deep_nesting_is_cut_off() {
    let n = 100_000;
    let tree = parse_with_small_stack("<div>".repeat(n));
    assert!(tree.errors().iter().any(|e| e.message == "nesting is too deep"));
    let tree = parse_with_small_stack(format!("{}{}", "<span>".repeat(n), "</span>".repeat(n)));
    assert!(tree.errors().iter().any(|e| e.message == "nesting is too deep"));
}

#[test]
fn nesting_below_the_limit_is_fine() {
    let n = 900;
    let tree = parse_with_small_stack(format!("{}x{}", "<div>".repeat(n), "</div>".repeat(n)));
    assert!(tree.errors().is_empty(), "{}", support::error_list(&tree));
}

#[test]
fn long_flat_runs_are_not_nesting() {
    let n = 100_000;
    for text in [
        "<p>a".repeat(n),
        "<li>x".repeat(n),
        "<br>".repeat(n),
        format!("<div{}>", " a=b".repeat(n)),
        "x &amp; y ".repeat(n),
        "<!-- c -->".repeat(n),
    ] {
        let tree = parse_with_small_stack(text);
        assert!(tree.errors().is_empty(), "{}", support::error_list(&tree));
    }
}

fn steps(text: &str) -> u64 {
    let (tree, steps) = tx0_html::parse_counting(text.as_bytes());
    tree.validate().unwrap();
    steps
}

/// Doubling the input may at most double the work, plus a margin for constant overhead.
#[test]
fn work_grows_linearly() {
    let shapes: [fn(usize) -> String; 7] = [
        |n| "<div class=a><p>text <b>bold</b></p></div>\n".repeat(n),
        |n| "<div>".repeat(n),
        |n| "</div>".repeat(n),
        |n| "<td>".repeat(n),
        |n| format!("<script>{}</script>", "a < b; </scrip ".repeat(n)),
        |n| "< <a <!x </ > / = \" '".repeat(n),
        |n| "<svg><g/><path d=x/></svg>".repeat(n),
    ];
    for (index, shape) in shapes.iter().enumerate() {
        let small = steps(&shape(2_000));
        let large = steps(&shape(4_000));
        assert!(large * 10 <= small * 22, "shape {index}: {small} steps, then {large} after doubling");
    }
}
