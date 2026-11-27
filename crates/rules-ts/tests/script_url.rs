mod common;

use common::example_tsx;

#[test]
fn script_url() {
    example_tsx(
        "script-url",
        r#"
export function Link({ code }: { code: string }) {
  const a = <a href="javascript:void(0)">x</a>; // want "this `javascript:` URL runs code when followed"
  location.href = "javascript:" + code; // want "this `javascript:` URL runs code when followed"
  const safe = code.startsWith("javascript:");
  return [a, safe];
}
"#,
    );
}
