mod common;

use common::example;

#[test]
fn hashcode_without_equals() {
    example(
        "hashcode-without-equals",
        r#"
class Key {
  int id;

  @Override
  public int hashCode() { // want "`Key` overrides `hashCode` but not `equals`"
    return id;
  }
}

class Pair {
  int a;

  @Override
  public int hashCode() {
    return a;
  }

  @Override
  public boolean equals(Object o) {
    return o instanceof Pair && ((Pair) o).a == a;
  }
}

class Child extends Pair {
  @Override
  public int hashCode() {
    return 1;
  }
}
"#,
    );
}
