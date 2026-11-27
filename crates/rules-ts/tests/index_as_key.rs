mod common;

use common::example_tsx;

#[test]
fn index_as_key() {
    example_tsx(
        "index-as-key",
        r#"
export function Rows({ rows }: { rows: string[] }) {
  return rows.map((row, i) => <tr key={i}>{row}</tr>); // want "this key is the position in the list"
}
export function Ids({ rows }: { rows: { id: string }[] }) {
  return rows.map((row, i) => <tr key={row.id}>{i}</tr>);
}
"#,
    );
}
