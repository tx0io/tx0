mod common;

use common::example;

#[test]
fn cast_through_unknown() {
    example(
        "cast-through-unknown",
        r#"
interface Config {
  port: number;
}
function load(raw: string) {
  const a = raw as unknown as Config; // want "asserting through `unknown` forces the value into a type"
  const b = <Config>(<any>raw); // want "asserting through `any` forces the value into a type"
  const c = JSON.parse(raw) as Config;
  return [a, b, c];
}
"#,
    );
}
