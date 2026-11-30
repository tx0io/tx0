mod common;

use common::example;

#[test]
fn explicit_any() {
    example(
        "explicit-any",
        r#"
function parse(input: any): unknown { // want "`any` switches off type checking here"
  const data = JSON.parse(input) as any; // want "`any` switches off type checking here"
  const safe: unknown = data;
  return safe;
}
"#,
    );
}

#[test]
fn explicit_any_in_flow() {
    // Flow's counterpart of `unknown` is `mixed`. Code before the pragma would end the
    // comments it must stand in, so that variant does not apply.
    common::example_in(
        "explicit-any",
        tx0_ts::Dialect::FLOW,
        &tx0_rule::testing::Setup { path: "a.js", ..tx0_rule::testing::Setup::default() },
        &["declarations before"],
        r#"// @flow
function parse(input: any): mixed { // want "`any` switches off type checking here; `mixed` keeps it"
  const data = (JSON.parse(input): any); // want "`mixed` keeps it"
  return data;
}
"#,
    );
}
