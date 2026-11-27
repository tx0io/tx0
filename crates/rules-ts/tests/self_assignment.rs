mod common;

use common::example;

#[test]
fn self_assignment() {
    example(
        "self-assignment",
        r#"
function update(value: number, items: number[], options: { size: number }) {
  value = value; // want "`value` is assigned to itself"
  let [first, second] = items;
  [first, second] = [first, items[1]]; // want "`first` is assigned to itself"
  [first, second] = [second, first];
  options.size = options.size;
  value ||= value; // want "`value` is assigned to itself"
  value += value;
  if (first > 0) {
    value = value;
  } else value = value;
  return value + first + second;
}
"#,
    );
}
