mod common;

use common::example;

#[test]
fn externalizable_without_no_arg() {
    example(
        "externalizable-without-no-arg",
        r#"
import java.io.Externalizable;
import java.io.ObjectInput;
import java.io.ObjectOutput;

class Point implements Externalizable { // want "`Point` has no public constructor without parameters"
  int x;

  Point(int x) {
    this.x = x;
  }

  public void writeExternal(ObjectOutput out) {}

  public void readExternal(ObjectInput in) {}
}

class Size implements Externalizable {
  public Size() {}

  Size(int w) {}

  public void writeExternal(ObjectOutput out) {}

  public void readExternal(ObjectInput in) {}
}
"#,
    );
}
