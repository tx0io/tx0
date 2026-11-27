mod common;

use common::example_tsx;

#[test]
fn comment_in_jsx_text() {
    example_tsx(
        "comment-in-jsx-text",
        r#"
export function Box() {
  const a = <div>// TODO remove this</div>; // want "this text is rendered"
  const b = <div>{/* a real comment */}</div>;
  const c = <span>see http://example.com</span>;
  return [a, b, c];
}
"#,
    );
}
