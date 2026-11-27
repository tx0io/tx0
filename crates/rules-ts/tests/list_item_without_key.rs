mod common;

use common::example_tsx;

#[test]
fn list_item_without_key() {
    example_tsx(
        "list-item-without-key",
        r#"
export function List({ items }: { items: { id: string; name: string }[] }) {
  const a = items.map((item) => <li>{item.name}</li>); // want "this element in a list has no `key`"
  const b = items.map((item) => <li key={item.id}>{item.name}</li>);
  const c = items.map((item) => {
    return <span>{item.name}</span>; // want "this element in a list has no `key`"
  });
  const d = [
    <b>1</b>, // want "this element in a list has no `key`"
    <i>2</i>, // want "this element in a list has no `key`"
  ];
  return <ul>{a}{b}{c}{d}</ul>;
}
"#,
    );
}
