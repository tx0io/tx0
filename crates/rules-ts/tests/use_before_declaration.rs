mod common;

use common::example;

#[test]
fn use_before_declaration() {
    example(
        "use-before-declaration",
        r#"
export function setup() {
  console.log(total); // want "`total` is used before its declaration runs"
  const total = 1;
  const read = () => later;
  const later = 2;
  return read() + total;
}

function decorate(options: { use: unknown }) {
  return (target: unknown) => target;
}

@decorate({ use: Widget })
class Widget {}

let keyed: { [token]: number } | undefined;
const token = Symbol("token");

const scale = (n: number) => n;
export const checker = ([coord = scale(2)]: number[]) => {
  const scale = coord * 2;
  return scale;
};

export { Widget, keyed };
"#,
    );
}
