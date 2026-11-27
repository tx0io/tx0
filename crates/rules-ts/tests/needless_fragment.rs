mod common;

use common::example_tsx;

#[test]
fn needless_fragment() {
    example_tsx(
        "needless-fragment",
        r#"
export function Title({ title }: { title: string }) {
  const a = <><h1>{title}</h1></>; // want "this fragment groups nothing"
  const b = <div><>{title}</></div>; // want "this fragment groups nothing"
  const c = <><h1>{title}</h1><p>sub</p></>;
  const d = <>{title}</>;
  return [a, b, c, d];
}
"#,
    );
}
