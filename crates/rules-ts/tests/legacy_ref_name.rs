mod common;

use common::example_tsx;

#[test]
fn legacy_ref_name() {
    example_tsx(
        "legacy-ref-name",
        r#"
import { useRef } from "react";
export function Old() {
  return <input ref="field" />; // want "string refs are removed in current React"
}

export function Current() {
  const field = useRef(null);
  return <input ref={field} />;
}
"#,
    );
}
