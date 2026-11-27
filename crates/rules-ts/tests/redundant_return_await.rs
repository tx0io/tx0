mod common;

use common::example;

#[test]
fn redundant_return_await() {
    example(
        "redundant-return-await",
        r#"
async function load(id: string) {
  return await fetch(id); // want "this `await` is not needed"
}
async function guarded(id: string) {
  try {
    return await fetch(id);
  } catch (e) {
    return null;
  }
}
async function cleaned(id: string) {
  try {
    return 1;
  } catch (e) {
    return await fetch(id);
  } finally {
    done();
  }
}
function done() {}
"#,
    );
}

mod fixes;

#[test]
fn redundant_return_await_fixes() {
    use tx0_diagnostics::Applicability::Unsafe;
    let (out, applicabilities) =
        fixes::fixed("redundant-return-await", "async function f() {\n  return await g();\n}\n");
    assert_eq!(out, "async function f() {\n  return g();\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}
