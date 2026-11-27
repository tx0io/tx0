mod common;

use common::example_tsx;

#[test]
fn legacy_ref_name() {
    example_tsx(
        "legacy-ref-name",
        r#"
export function Old() {
  return <input ref="field" />; // want "string refs are removed in current React"
}
"#,
    );
}
