mod common;

use common::example;

#[test]
fn misspelled_object_method() {
    example(
        "misspelled-object-method",
        r#"
class Money {
  long cents;

  public int hashcode() { // want "`hashcode` does not override `hashCode`"
    return (int) cents;
  }

  public String tostring() { // want "`tostring` does not override `toString`"
    return "" + cents;
  }

  public boolean equal(Object o) { // want "`equal` does not override `equals`"
    return o == this;
  }

  public boolean equal(Money other) {
    return other.cents == cents;
  }

  public long hashcode(int seed) {
    return seed;
  }
}
"#,
    );
}
