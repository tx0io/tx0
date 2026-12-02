mod common;

use common::example;

#[test]
fn pattern_space_run() {
    example(
        "pattern-space-run",
        r#"
const a = /total:   (\d+)/; // want "this pattern has 3 spaces in a row"
const b = /a {3}b/;
const c = /[  ]/;
"#,
    );
}

mod fixes;
use tx0_diagnostics::Applicability;

#[test]
fn pattern_space_run_fixes() {
    let (out, applicabilities) = fixes::fixed("pattern-space-run", "const a = /x  y/;\n");
    assert!(applicabilities.iter().all(|a| *a == Applicability::Unsafe), "{applicabilities:?}");
    assert_eq!(out, "const a = /x {2}y/;\n");
}
