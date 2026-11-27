mod common;

use common::example;

#[test]
fn equals_without_hashcode() {
    example(
        "equals-without-hashcode",
        r#"
class Key {
  private final int id;

  Key(int id) {
    this.id = id;
  }

  @Override
  public boolean equals(Object o) { // want "`Key` overrides `equals` but not `hashCode`"
    return o instanceof Key k && k.id == id;
  }
}

class Complete {
  @Override
  public boolean equals(Object o) {
    return o == this;
  }

  @Override
  public int hashCode() {
    return 1;
  }
}

class Derived extends Complete {
  @Override
  public boolean equals(Object o) {
    return super.equals(o);
  }
}

abstract class Base {
  @Override
  public boolean equals(Object o) {
    return false;
  }
}

class Overload {
  public boolean equals(Overload o) {
    return o == this;
  }
}
"#,
    );
}
