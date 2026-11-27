mod common;

use common::example;

#[test]
fn swapped_assign_operator() {
    example(
        "swapped-assign-operator",
        r#"
function f(n: number, ok: boolean) {
  n =+ 1; // want "`=+` assigns `+1`; `+=` may have been meant"
  n =- 2; // want "`=-` assigns `-2`; `-=` may have been meant"
  ok =! ok; // want "`=!` assigns `!ok`; `!=` may have been meant"
  if ((ok =! ok)) { // want "`!=` may have been meant"
  }
  n = -1;
  n = +1;
  n =-1;
  n += 1;
  ok = !ok;
  let m =- 1;
  return n + m;
}
"#,
    );
}
