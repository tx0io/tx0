mod common;

use common::example;

#[test]
fn case_scoped_declaration() {
    example(
        "case-scoped-declaration",
        r#"
export function label(kind: string) {
  switch (kind) {
    case "a":
      const value = 1; // want "this declaration belongs to the whole `switch`"
      return value;
    case "b": {
      const other = 2;
      return other;
    }
    default:
      return 0;
  }
}
"#,
    );
}
