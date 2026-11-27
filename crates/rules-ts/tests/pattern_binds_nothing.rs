mod common;

use common::example;

#[test]
fn pattern_binds_nothing() {
    example(
        "pattern-binds-nothing",
        r#"
function read(config: any, list: number[]) {
  const { options: {} } = config; // want "the pattern `{}` binds nothing"
  const [] = list; // want "the pattern `[]` binds nothing"
  const { options = {} } = config;
  return options;
}
function Page({}: { title?: string }) {
  return null;
}
"#,
    );
}
