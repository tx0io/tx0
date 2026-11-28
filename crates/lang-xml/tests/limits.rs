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
fn deep_nesting_is_cut_off() {
    let n = 100_000;
    let tree = parse_with_small_stack(format!("{}{}", "<a>".repeat(n), "</a>".repeat(n)));
    assert!(tree.errors().iter().any(|e| e.message == "nesting is too deep"));
}

#[test]
fn nesting_below_the_limit_is_fine() {
    let n = 900;
    let tree = parse_with_small_stack(format!("{}x{}", "<a>".repeat(n), "</a>".repeat(n)));
    assert!(tree.errors().is_empty(), "{}", support::error_list(&tree));
}

#[test]
fn long_flat_runs_are_not_nesting() {
    let n = 100_000;
    for text in [
        format!("<r>{}</r>", "<a/>".repeat(n)),
        format!("<r{}/>", (0..n).fold(String::new(), |out, i| out + &format!(" a{i}=\"b\""))),
        format!("<r>{}</r>", "x &amp; y ".repeat(n)),
        format!("<r>{}</r>", "<!-- c -->".repeat(n)),
    ] {
        let tree = parse_with_small_stack(text);
        assert!(tree.errors().is_empty(), "{}", support::error_list(&tree));
    }
}

fn steps(text: &str) -> u64 {
    let (tree, steps) = tx0_xml::parse_counting(text.as_bytes());
    tree.validate().unwrap();
    steps
}

/// Doubling the input may at most double the work, plus a margin for constant overhead.
#[test]
fn work_grows_linearly() {
    let shapes: [fn(usize) -> String; 6] = [
        |n| format!("<r>{}</r>", "<a b=\"c\"><d>text</d><e/></a>\n".repeat(n)),
        |n| "<a>".repeat(n),
        |n| "</a>".repeat(n),
        |n| "< <a = \" ' / > </ <? <! ]]>".repeat(n),
        |n| format!("<!DOCTYPE r [{}]><r/>", "<!ENTITY e \"x\">".repeat(n)),
        |n| "<a><b></a>".repeat(n),
    ];
    for (index, shape) in shapes.iter().enumerate() {
        let small = steps(&shape(2_000));
        let large = steps(&shape(4_000));
        assert!(large * 10 <= small * 22, "shape {index}: {small} steps, then {large} after doubling");
    }
}
