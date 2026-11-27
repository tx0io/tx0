mod common;

use common::example;

#[test]
fn discarded_new_value() {
    example(
        "discarded-new-value",
        r#"
function clean(name: string, list: number[], price: number) {
  name.toUpperCase(); // want "`toUpperCase` returns a new value, which is thrown away here"
  name.trim();
  price.toFixed(2); // want "`toFixed` returns a new value"
  list.toSorted(); // want "`toSorted` returns a new value"
  "a,b".split(","); // want "`split` returns a new value"
  list.sort();
  name = name.trim();
  return name;
}
"#,
    );
}
