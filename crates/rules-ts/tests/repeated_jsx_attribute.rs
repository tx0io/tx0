mod common;

use common::example_tsx;

#[test]
fn repeated_jsx_attribute() {
    example_tsx(
        "repeated-jsx-attribute",
        r#"
export function Field({ a, b }: { a: string; b: string }) {
  return <input value={a} onChange={() => {}} value={b} />; // want "`value` is already set on this element; this one wins"
}

export function Single({ a }: { a: string }) {
  return <input value={a} onChange={() => {}} />;
}
"#,
    );
}
