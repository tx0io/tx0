mod common;

use common::example;

#[test]
fn duplicate_parameter() {
    example(
        "duplicate-parameter",
        r#"
function f(a, b, a) { // want "the parameter `a` is declared twice; the earlier one cannot be read"
  return a + b;
}

const g = (x, { y, x }) => x + y; // want "the parameter `x` is declared twice"

class C {
  m(p, [q, p]) { // want "the parameter `p` is declared twice"
    return p + q;
  }
}

function h(a, b) {
  var a;
  return a + b;
}

function k(a, b = function a(a) { return a; }) {
  return a + b(1);
}
"#,
    );
}
