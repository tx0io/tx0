mod common;

use common::example;

#[test]
fn call_of_non_function() {
    example(
        "call-of-non-function",
        r#"
export function broken(a: number) {
  const make = () => ({ a });
  const x = "text"(a); // want "a literal is not a function, so this call throws"
  const y = new make(); // want "an arrow function cannot be called with `new`"
  function Real(this: { a: number }) {}
  return [x, y, new (Real as any)()];
}
"#,
    );
}
