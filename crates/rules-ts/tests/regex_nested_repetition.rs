mod common;

use common::example;

#[test]
fn regex_nested_repetition() {
    example(
        "regex-nested-repetition",
        r#"
const a = /(a+)+$/; // want "a repeated group in this pattern contains another unbounded repetition"
const b = /^(?:\w*\s?)*$/; // want "a repeated group in this pattern contains another unbounded repetition"
const c = /(ab)+/;
const d = /(a{1,3})+/;
const e = /\d+(?:\.\d+)?/;
const f = /("[^"]*"|[^;])+;/; // want "a repeated group in this pattern contains another unbounded repetition"
const subject = /^((re|fwd?|aw|wg)\s*:\s*)+/i;
const host = /([a-z0-9-]+\.)+[a-z]{2,}/;
const word = /[\w-]+(?:\.[\w-]+)+/;
const parens = /\((?:[^()]|\([^()]*\))*\)/;
"#,
    );
}
