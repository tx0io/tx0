mod common;

use common::project_example;

#[test]
fn equals_without_hashcode_in_hierarchy() {
    project_example(
        "equals-without-hashcode-in-hierarchy",
        &[
            (
                "src/a/Entity.java",
                r"
package a;

public class Entity {
  protected long id;
}
",
            ),
            (
                "src/a/Hashed.java",
                r"
package a;

public class Hashed {
  @Override
  public int hashCode() {
    return 7;
  }
}
",
            ),
            (
                "src/b/User.java",
                r#"
package b;

import a.Entity;
import a.Hashed;

class User extends Entity {
  @Override
  public boolean equals(Object o) { // want "`User` redefines `equals`, but neither it nor a class above it defines `hashCode`"
    return o instanceof User u && u.id == id;
  }
}

class Account extends Hashed {
  @Override
  public boolean equals(Object o) {
    return o instanceof Account;
  }
}

class Delegating extends Entity {
  @Override
  public boolean equals(Object o) {
    return super.equals(o) && o instanceof Delegating;
  }
}

class Remote extends java.util.Date {
  @Override
  public boolean equals(Object o) {
    return false;
  }
}

class Overload extends Entity {
  public boolean equals(User u) {
    return false;
  }
}
"#,
            ),
        ],
    );
}
