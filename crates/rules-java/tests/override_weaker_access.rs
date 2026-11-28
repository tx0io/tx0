mod common;

use common::project_example;

#[test]
fn override_weaker_access() {
    project_example(
        "override-weaker-access",
        &[
            (
                "src/a/Task.java",
                r"
package a;

public interface Task {
  void run(int times);
}
",
            ),
            (
                "src/a/Base.java",
                r"
package a;

public class Base {
  protected void prepare(String name) {}

  void internal() {}
}
",
            ),
            (
                "src/b/Job.java",
                r#"
package b;

import a.Base;
import a.Task;

class Job extends Base implements Task {
  void run(int times) {} // want "`run` is package-private but overrides a public method of `Task`"

  void prepare(String name) {} // want "`prepare` is package-private but overrides a protected method of `Base`"

  void internal() {}

  void run(long times) {}
}

class Fine extends Base implements Task {
  public void run(int times) {}

  public void prepare(String name) {}
}
"#,
            ),
        ],
    );
}
