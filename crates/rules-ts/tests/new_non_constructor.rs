mod common;
mod fixes;

use common::example;

#[test]
fn new_non_constructor() {
    example(
        "new-non-constructor",
        r#"
const id = new Symbol("id"); // want "`new Symbol` throws a `TypeError`; `Symbol` is called without `new`"
const big = new BigInt(1); // want "`new BigInt` throws"
const bare = new Symbol; // want "`new Symbol` throws"
const ok = Symbol("id");
const map = new Map();

function shadowed(Symbol: new (name: string) => object) {
  return new Symbol("x");
}
"#,
    );
}

#[test]
fn new_non_constructor_fixes() {
    use tx0_diagnostics::Applicability::Unsafe;
    let (out, applicabilities) =
        fixes::fixed("new-non-constructor", "const a = new Symbol(\"a\");\nconst b = new  BigInt(2);\n");
    assert_eq!(out, "const a = Symbol(\"a\");\nconst b = BigInt(2);\n");
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}
