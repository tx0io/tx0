mod common;

use common::example;

#[test]
fn extra_call_arguments() {
    example(
        "extra-call-arguments",
        r#"
function area(width: number, height: number) {
  return width * height;
}
const scale = (n: number) => n * 2;
function sum() {
  return Array.from(arguments).length;
}
export const values = [
  area(1, 2, 3), // want "`area` takes 2 parameters but is given 3 arguments"
  scale(1, 2), // want "`scale` takes 1 parameters but is given 2 arguments"
  area(1, 2),
  sum(),
];
"#,
    );
}
