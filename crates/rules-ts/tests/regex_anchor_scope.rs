mod common;

use common::example;

#[test]
fn regex_anchor_scope() {
    example(
        "regex-anchor-scope",
        r#"
const a = /^yes|no$/; // want "the anchors in this pattern apply only to the first or last alternative"
const b = /^(?:yes|no)$/;
const c = /^a$|^b$/;
const d = /cat|dog/;
const e = /^yes|no$/i; // want "the anchors in this pattern apply only"
const f = /^(a|b)|c/; // want "the anchors in this pattern apply only"
export function trim(s: string) {
  return s.replace(/^"|"$/g, "").replace(/^-+|-+$/g, "").replace(/^\n+|\s+$/g, "");
}
const g = /^b$|base64/i;
"#,
    );
}
