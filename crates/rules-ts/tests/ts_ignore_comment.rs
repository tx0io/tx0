mod common;

use common::example;

#[test]
fn ts_ignore_comment() {
    example(
        "ts-ignore-comment",
        r#"
function f(x: number) {
  // @ts-ignore // want "`@ts-ignore` hides any error on the next line"
  return x.foo;
}
function g(x: number) {
  // @ts-expect-error property does not exist
  return x.bar;
}
"#,
    );
}
